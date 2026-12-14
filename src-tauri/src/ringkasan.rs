
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use wemeet_core::summarize::{
    build_question, cited_times, pipeline, AttemptResult, Entry, Line, MeetingKind, PromptInput, Provider, Purpose, RunResult, Sections, Summary,
};

use crate::ai::{self, Pilihan, Settings, Task, Tugas};
use crate::storage::{self, Percobaan, RangkumanOleh, Rapat, TanyaJawab};

#[derive(Default)]
pub struct AiState {
    lock: Mutex<()>,
}

impl AiState {
    pub fn guard(&self) -> std::sync::MutexGuard<'_, ()> {
        self.lock.lock().unwrap()
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn config_dir(app: &AppHandle) -> PathBuf {
    if let Ok(p) = std::env::var("WEMEET_CONFIG") {
        return PathBuf::from(p);
    }
    if let Some(r) = crate::akar_data() {
        return r.join("pengaturan");
    }
    app.path().app_config_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn log_path(dir: &Path) -> PathBuf {
    dir.join("log-pengiriman.jsonl")
}

// pengaturan

#[derive(Serialize)]
pub struct Preset {
    id: &'static str,
    nama: &'static str,
    provider: Provider,
    base_url: &'static str,
    key_url: &'static str,
    catatan: &'static str,
}

const PRESETS: &[Preset] = &[
    Preset { id: "groq", nama: "Groq", provider: Provider::Groq, base_url: "", key_url: "https://console.groq.com/keys", catatan: "Gratis tanpa kartu, sangat cepat. Batas harian per model." },
    Preset { id: "gemini", nama: "Gemini (Google AI Studio)", provider: Provider::OpenAiCompat, base_url: "https://generativelanguage.googleapis.com/v1beta/openai", key_url: "https://aistudio.google.com/apikey", catatan: "Gratis dengan akun Google. Data tier gratis bisa dipakai Google untuk perbaikan produk." },
    Preset { id: "openrouter", nama: "OpenRouter", provider: Provider::OpenAiCompat, base_url: "https://openrouter.ai/api/v1", key_url: "https://openrouter.ai/keys", catatan: "Pilih model berakhiran :free. Batas harian kecil." },
    Preset { id: "cerebras", nama: "Cerebras", provider: Provider::OpenAiCompat, base_url: "https://api.cerebras.ai/v1", key_url: "https://cloud.cerebras.ai", catatan: "Sangat cepat; konteks tier gratis kecil, transkrip dibagi otomatis." },
    Preset { id: "claude", nama: "Claude (Anthropic)", provider: Provider::Claude, base_url: "", key_url: "https://console.anthropic.com/settings/keys", catatan: "Berbayar. Kualitas ringkasan sangat baik." },
    Preset { id: "ollama", nama: "Ollama di komputer ini", provider: Provider::Ollama, base_url: "http://localhost:11434/v1", key_url: "https://ollama.com/download", catatan: "Gratis dan tidak ada yang keluar dari komputer. Lebih lambat." },
];

#[derive(Serialize)]
pub struct PengaturanView {
    penyedia: Vec<Entry>,
    failover: bool,
    bagian: Sections,
    tugas: Tugas,
    rangkuman_otomatis: bool,
    format_audio: String,
    preset: &'static [Preset],
    folder: String,
}

fn view(app: &AppHandle, s: &Settings) -> PengaturanView {
    PengaturanView { penyedia: s.chain.entries.clone(), failover: s.chain.failover, bagian: s.sections, tugas: s.tugas.clone(), rangkuman_otomatis: s.rangkuman_otomatis, format_audio: s.format_audio.clone(), preset: PRESETS, folder: config_dir(app).to_string_lossy().into_owned() }
}

#[tauri::command]
pub fn pengaturan_ringkasan(app: AppHandle) -> PengaturanView {
    view(&app, &ai::load(&config_dir(&app)))
}

#[derive(Deserialize)]
pub struct PenyediaInput {
    id: Option<String>,
    name: String,
    provider: Provider,
    model: String,
    base_url: Option<String>,
    /// Key baru. Kosong: key lama dipertahankan.
    key: Option<String>,
    #[serde(default)]
    models: Option<Vec<String>>,
}

#[tauri::command]
pub fn simpan_penyedia(app: AppHandle, st: State<AiState>, penyedia: PenyediaInput) -> Result<PengaturanView, String> {
    let _g = st.lock.lock().unwrap();
    let dir = config_dir(&app);
    let mut s = ai::load(&dir);
    let p = penyedia;
    if p.model.trim().is_empty() {
        return Err("Pilih model dulu.".into());
    }
    if p.provider == Provider::OpenAiCompat && p.base_url.as_deref().unwrap_or("").trim().is_empty() {
        return Err("Isi alamat API.".into());
    }
    let id = p.id.clone().filter(|x| !x.is_empty()).unwrap_or_else(|| format!("p{}", now()));
    let key = p.key.as_deref().map(str::trim).filter(|k| !k.is_empty());
    let existing = s.chain.entries.iter().position(|e| e.id == id);
    let mut e = existing.map(|i| s.chain.entries[i].clone()).unwrap_or(Entry {
        id: id.clone(),
        name: String::new(),
        provider: p.provider,
        model: String::new(),
        base_url: None,
        key_last4: None,
        cooling_until: None,
        invalid: false,
        models: Vec::new(),
    });
    if let Some(k) = key {
        ai::key_set(&id, k)?;
        e.key_last4 = Some(k.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect());
        e.invalid = false;
        e.cooling_until = None;
    } else if p.provider.needs_key() && e.key_last4.is_none() {
        return Err("Tempel API key-nya.".into());
    }
    if e.provider != p.provider {
        e.invalid = false;
    }
    e.name = if p.name.trim().is_empty() { p.provider.label().to_string() } else { p.name.trim().to_string() };
    e.provider = p.provider;
    e.model = p.model.trim().to_string();
    if let Some(m) = p.models.filter(|m| !m.is_empty()) {
        e.models = m;
    }
    if !e.models.contains(&e.model) {
        e.models.insert(0, e.model.clone());
    }
    e.base_url = p.base_url.map(|u| u.trim().trim_end_matches('/').to_string()).filter(|u| !u.is_empty());
    if !p.provider.needs_key() {
        e.key_last4 = None;
    }
    match existing {
        Some(i) => s.chain.entries[i] = e,
        None => s.chain.entries.push(e),
    }
    ai::save(&dir, &s)?;
    Ok(view(&app, &s))
}

#[tauri::command]
pub fn hapus_penyedia(app: AppHandle, st: State<AiState>, id: String) -> Result<PengaturanView, String> {
    let _g = st.lock.lock().unwrap();
    let dir = config_dir(&app);
    let mut s = ai::load(&dir);
    s.chain.entries.retain(|e| e.id != id);
    s.forget(&id);
    ai::key_delete(&id);
    ai::save(&dir, &s)?;
    Ok(view(&app, &s))
}

#[tauri::command]
pub fn urutkan_penyedia(app: AppHandle, st: State<AiState>, urutan: Vec<String>) -> Result<PengaturanView, String> {
    let _g = st.lock.lock().unwrap();
    let dir = config_dir(&app);
    let mut s = ai::load(&dir);
    s.chain.entries.sort_by_key(|e| urutan.iter().position(|x| *x == e.id).unwrap_or(usize::MAX));
    ai::save(&dir, &s)?;
    Ok(view(&app, &s))
}

#[tauri::command]
pub fn atur_ringkasan(app: AppHandle, st: State<AiState>, failover: bool, bagian: Sections) -> Result<PengaturanView, String> {
    let _g = st.lock.lock().unwrap();
    let dir = config_dir(&app);
    let mut s = ai::load(&dir);
    s.chain.failover = failover;
    s.sections = bagian;
    ai::save(&dir, &s)?;
    Ok(view(&app, &s))
}

#[tauri::command]
pub fn atur_tugas(app: AppHandle, st: State<AiState>, tugas: Tugas, rangkuman_otomatis: bool) -> Result<PengaturanView, String> {
    let _g = st.lock.lock().unwrap();
    let dir = config_dir(&app);
    let mut s = ai::load(&dir);
    let keep = |v: Vec<Pilihan>| -> Vec<Pilihan> { v.into_iter().filter(|p| s.chain.entries.iter().any(|e| e.id == p.id)).collect() };
    let t = Tugas { ringkasan: keep(tugas.ringkasan), rangkuman: keep(tugas.rangkuman), tanya: keep(tugas.tanya) };
    s.tugas = t;
    s.rangkuman_otomatis = rangkuman_otomatis;
    ai::save(&dir, &s)?;
    Ok(view(&app, &s))
}

#[tauri::command]
pub fn pulihkan_penyedia(app: AppHandle, st: State<AiState>, id: String) -> Result<PengaturanView, String> {
    let _g = st.lock.lock().unwrap();
    let dir = config_dir(&app);
    let mut s = ai::load(&dir);
    if let Some(e) = s.chain.entries.iter_mut().find(|e| e.id == id) {
        e.invalid = false;
        e.cooling_until = None;
    }
    let prefix = format!("{id}{}", ai::SEP);
    s.istirahat.retain(|k, _| !k.starts_with(&prefix));
    ai::save(&dir, &s)?;
    Ok(view(&app, &s))
}

#[derive(Serialize)]
pub struct HasilTes {
    model: Vec<String>,
    saran: Option<String>,
}

#[tauri::command]
pub async fn tes_penyedia(provider: Provider, base_url: Option<String>, key: Option<String>, id: Option<String>) -> Result<HasilTes, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let key = key.filter(|k| !k.trim().is_empty()).map(|k| k.trim().to_string()).or_else(|| id.as_deref().and_then(ai::key_get));
        if provider.needs_key() && key.is_none() {
            return Err("Tempel API key-nya dulu.".to_string());
        }
        let model = ai::list_models(provider, base_url.as_deref(), key.as_deref())?;
        let saran = ai::suggest_model(&model);
        Ok(HasilTes { model, saran })
    })
    .await
    .map_err(|e| e.to_string())?
}

// rapat

pub(crate) fn check_folder(app: &AppHandle, folder: &str) -> Result<PathBuf, String> {
    let root = crate::meetings_dir(app).canonicalize().map_err(|e| format!("Folder rapat tidak ditemukan: {e}"))?;
    let dir = PathBuf::from(folder).canonicalize().map_err(|e| format!("Folder rapat tidak ditemukan: {e}"))?;
    if !dir.starts_with(&root) {
        return Err("Folder di luar folder rapat.".into());
    }
    Ok(dir)
}

fn lines_of(r: &Rapat) -> Vec<Line> {
    r.segmen.iter().filter(|s| !s.teks.trim().is_empty()).map(|s| Line { start_ms: s.mulai_ms, speaker: s.pembicara.clone(), text: s.teks.clone(), lang: s.bahasa.clone() }).collect()
}

fn kind_of(r: &Rapat) -> MeetingKind {
    if r.mode == "online" {
        MeetingKind::Online
    } else {
        MeetingKind::InPerson
    }
}

#[derive(Serialize, Deserialize)]
pub struct LogItem {
    waktu: String,
    #[serde(default)]
    rapat_id: String,
    rapat: String,
    jenis: String,
    penyedia: String,
    model: String,
    hasil: String,
    berhasil: bool,
    keluar_komputer: bool,
    karakter: usize,
}

fn append_log(dir: &Path, r: &Rapat, jenis: &str, chars: usize, res: &RunResult) {
    let _ = std::fs::create_dir_all(dir);
    let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log_path(dir)) else { return };
    let waktu = chrono::Local::now().to_rfc3339();
    for a in &res.attempts {
        let (hasil, berhasil) = match &a.result {
            AttemptResult::Ok => ("berhasil".to_string(), true),
            AttemptResult::Failed(f) => (f.short(), false),
        };
        let item = LogItem {
            waktu: waktu.clone(),
            rapat_id: r.id.clone(),
            rapat: r.judul.clone(),
            jenis: jenis.to_string(),
            penyedia: a.name.clone(),
            model: a.model.clone(),
            hasil,
            berhasil,
            keluar_komputer: a.sent_off_device(),
            karakter: chars,
        };
        if let Ok(line) = serde_json::to_string(&item) {
            let _ = writeln!(f, "{line}");
        }
    }
}

fn run_chain(app: &AppHandle, st: &AiState, task: Task, mut call: impl FnMut(&Entry, Option<&str>) -> Result<String, wemeet_core::summarize::Failure>) -> Result<(RunResult, Vec<Entry>), String> {
    let dir = config_dir(app);
    let t = now();
    let mut chain = ai::load(&dir).chain_for(task, t);
    if chain.entries.is_empty() {
        return Err("Belum ada penyedia ringkasan. Tambahkan API key di Pengaturan > Ringkasan AI.".into());
    }
    if chain.primary(t).is_none() {
        let soonest = chain.entries.iter().filter(|e| !e.invalid).filter_map(|e| e.cooling_until).min();
        return Err(match soonest {
            Some(u) => format!("Semua penyedia sedang istirahat karena batas pemakaian. Coba lagi dalam {} detik.", u.saturating_sub(t)),
            None => "Semua key ditolak penyedia. Periksa key di Pengaturan > Ringkasan AI.".into(),
        });
    }
    let res = chain.run(t, |e| {
        let key = if e.provider.needs_key() { ai::key_get(ai::real_id(&e.id)) } else { None };
        if e.provider.needs_key() && key.is_none() {
            return Err(wemeet_core::summarize::Failure::Unauthorized(401));
        }
        call(e, key.as_deref())
    });
    let _g = st.lock.lock().unwrap();
    let mut s = ai::load(&dir);
    s.absorb(&chain, now());
    let _ = ai::save(&dir, &s);
    Ok((res, chain.entries))
}

fn attempts_of(res: &RunResult, entries: &[Entry]) -> Vec<Percobaan> {
    res.attempts
        .iter()
        .map(|a| {
            let base = entries.iter().find(|e| e.id == a.entry_id || e.id == ai::real_id(&a.entry_id)).and_then(|e| e.base_url.clone());
            let jenis = ai::preset_of(a.provider, base.as_deref()).to_string();
            let (hasil, berhasil) = match &a.result {
                AttemptResult::Ok => ("berhasil".to_string(), true),
                AttemptResult::Failed(f) => (f.short(), false),
            };
            Percobaan { jenis, penyedia: a.name.clone(), model: a.model.clone(), hasil, berhasil }
        })
        .collect()
}

fn title_with_date(r: &Rapat) -> String {
    const HARI: [&str; 7] = ["Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu"];
    match chrono::DateTime::parse_from_rfc3339(&r.mulai) {
        Ok(d) => {
            use chrono::Datelike;
            format!("{} (rapat {}, {})", r.judul, HARI[d.weekday().num_days_from_monday() as usize], d.format("%Y-%m-%d"))
        }
        Err(_) => r.judul.clone(),
    }
}

fn reason(res: &RunResult) -> String {
    if let Some(f) = &res.stopped_by {
        return match f {
            wemeet_core::summarize::Failure::BadRequest(_, body) => format!("Permintaan ditolak penyedia: {body}"),
            other => other.short(),
        };
    }
    let limited = !res.attempts.is_empty()
        && res.attempts.iter().all(|a| matches!(&a.result, AttemptResult::Failed(wemeet_core::summarize::Failure::RateLimited { .. })));
    if limited {
        let names: Vec<&str> = res.attempts.iter().map(|a| a.name.as_str()).collect();
        return format!(
            "Semua penyedia kena batas pemakaian ({}). Bagian yang sudah selesai disimpan, jadi Coba lagi nanti akan melanjutkan, bukan mengulang. \
Beberapa key dari akun yang sama berbagi satu batas; tambahkan penyedia lain (misalnya Gemini) sebagai cadangan.",
            names.join(", ")
        );
    }
    match res.attempts.last() {
        Some(a) => match &a.result {
            AttemptResult::Failed(f) => {
                let all: Vec<String> = res.attempts.iter().map(|a| format!("{}: {}", a.name, match &a.result { AttemptResult::Failed(f) => f.short(), _ => "berhasil".into() })).collect();
                let detail = match f {
                    wemeet_core::summarize::Failure::Network(m) | wemeet_core::summarize::Failure::Invalid(m) => format!(" ({m})"),
                    _ => String::new(),
                };
                format!("Semua penyedia gagal. {}{detail}", all.join(", "))
            }
            _ => String::new(),
        },
        None => "Tidak ada penyedia yang siap.".into(),
    }
}

struct PartCache {
    path: PathBuf,
    map: std::collections::HashMap<String, String>,
    app: AppHandle,
    folder: String,
    jenis: &'static str,
    who: String,
}

const CACHE_FILE: &str = ".ringkasan-bagian.json";
const DOC_CACHE_FILE: &str = ".rangkuman-bagian.json";

impl PartCache {
    fn open(app: &AppHandle, dir: &Path, folder: &str, jenis: &'static str) -> Self {
        let path = dir.join(if jenis == "rangkuman" { DOC_CACHE_FILE } else { CACHE_FILE });
        let map = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Self { path, map, app: app.clone(), folder: folder.to_string(), jenis, who: String::new() }
    }
    fn say(&self, teks: String) {
        let _ = self.app.emit("ringkas://progres", serde_json::json!({ "folder": self.folder, "jenis": self.jenis, "teks": teks }));
    }
}

impl pipeline::Hooks for PartCache {
    fn cached(&mut self, key: u64) -> Option<String> {
        self.map.get(&key.to_string()).cloned()
    }
    fn store(&mut self, key: u64, s: &str) {
        self.map.insert(key.to_string(), s.to_string());
        if let Ok(t) = serde_json::to_string(&self.map) {
            let _ = std::fs::write(&self.path, t);
        }
    }
    fn progress(&mut self, done: usize, total: usize) {
        let verb = if self.jenis == "rangkuman" { "Menulis rangkuman" } else { "Meringkas" };
        let what = if self.jenis == "rangkuman" { "Mencatat" } else { "Meringkas" };
        self.say(if total <= 1 {
            format!("{verb} lewat {}…", self.who)
        } else if done < total {
            format!("{what} bagian {} dari {} lewat {}…", done + 1, total, self.who)
        } else {
            format!("Menyusun {total} bagian jadi satu lewat {}…", self.who)
        });
    }
}

struct PartHooks<'a>(&'a std::cell::RefCell<PartCache>);

impl pipeline::Hooks for PartHooks<'_> {
    fn cached(&mut self, key: u64) -> Option<String> {
        self.0.borrow_mut().cached(key)
    }
    fn store(&mut self, key: u64, s: &str) {
        self.0.borrow_mut().store(key, s)
    }
    fn progress(&mut self, done: usize, total: usize) {
        self.0.borrow_mut().progress(done, total)
    }
}

#[tauri::command]
pub async fn ringkas_rapat(app: AppHandle, folder: String) -> Result<Rapat, String> {
    let dir = check_folder(&app, &folder)?;
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.state::<AiState>();
        let mut r = storage::load(&dir)?;
        let lines = lines_of(&r);
        if lines.is_empty() {
            return Err("Transkrip rapat ini kosong, tidak ada yang bisa diringkas.".to_string());
        }
        let settings = ai::load(&config_dir(&app));
        let sections = settings.sections;
        let notes = r.catatan.trim().to_string();
        let title = title_with_date(&r);
        let input = PromptInput { title: &title, purpose: Purpose::parse(&r.tujuan), kind: kind_of(&r), lines: &lines, notes: (!notes.is_empty()).then_some(notes.as_str()), sections };
        let chars: usize = lines.iter().map(|l| l.text.len()).sum();
        let folder_s = folder.clone();
        let cache = std::cell::RefCell::new(PartCache::open(&app, &dir, &folder_s, "ringkasan"));
        let outcome = run_chain(&app, &st, Task::Ringkasan, |e, key| {
            cache.borrow_mut().who = e.name.clone();
            let mut caller = |sys: &str, user: &str, max_tokens: u32| {
                let name = e.name.clone();
                ai::chat_patient(e, key, sys, user, max_tokens, &mut |s| cache.borrow().say(format!("Menunggu batas per menit {name}, {s} detik…")))
            };
            let mut hooks = PartHooks(&cache);
            let (s, _n) = pipeline::summarize_with(&input, ai::max_chars(e), &mut caller, &mut hooks)?;
            serde_json::to_string(&s).map_err(|x| wemeet_core::summarize::Failure::Invalid(x.to_string()))
        });
        let (res, ran) = match outcome {
            Ok(res) => res,
            Err(msg) => {
                r.ringkasan_galat = Some(msg.clone());
                storage::save(&dir, &r).map_err(|e| e.to_string())?;
                return Err(msg);
            }
        };
        append_log(&config_dir(&app), &r, "ringkasan", chars, &res);
        r.percobaan = attempts_of(&res, &ran);
        match (&res.output, &res.used) {
            (Some(text), Some(used)) => {
                let s: Summary = serde_json::from_str(text).map_err(|e| e.to_string())?;
                let a = res.attempts.iter().find(|a| &a.entry_id == used);
                r.ringkasan = Some(s);
                r.ringkasan_oleh = a.map(|a| format!("{} · {}", a.name, a.model));
                r.ringkasan_waktu = Some(chrono::Local::now().to_rfc3339());
                r.ringkasan_galat = None;
                let _ = std::fs::remove_file(dir.join(CACHE_FILE));
            }
            _ => r.ringkasan_galat = Some(reason(&res)),
        }
        storage::save(&dir, &r).map_err(|e| format!("Tidak bisa menyimpan ringkasan: {e}"))?;
        Ok(r)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn rangkum_rapat(app: AppHandle, folder: String) -> Result<Rapat, String> {
    let dir = check_folder(&app, &folder)?;
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.state::<AiState>();
        let mut r = storage::load(&dir)?;
        let lines = lines_of(&r);
        if lines.is_empty() {
            return Err("Transkrip rapat ini kosong, tidak ada yang bisa dirangkum.".to_string());
        }
        let notes = r.catatan.trim().to_string();
        let title = title_with_date(&r);
        let input = PromptInput { title: &title, purpose: Purpose::parse(&r.tujuan), kind: kind_of(&r), lines: &lines, notes: (!notes.is_empty()).then_some(notes.as_str()), sections: Sections::default() };
        let chars: usize = lines.iter().map(|l| l.text.len()).sum();
        let cache = std::cell::RefCell::new(PartCache::open(&app, &dir, &folder, "rangkuman"));
        let outcome = run_chain(&app, &st, Task::Rangkuman, |e, key| {
            cache.borrow_mut().who = e.name.clone();
            let mut caller = |sys: &str, user: &str, max_tokens: u32| {
                let name = e.name.clone();
                ai::chat_patient(e, key, sys, user, max_tokens, &mut |s| cache.borrow().say(format!("Menunggu batas per menit {name}, {s} detik…")))
            };
            let mut hooks = PartHooks(&cache);
            let (doc, _n) = pipeline::document_with(&input, ai::max_chars(e), &mut caller, &mut hooks)?;
            Ok(doc)
        });
        let (res, ran) = match outcome {
            Ok(x) => x,
            Err(msg) => {
                r.rangkuman_galat = Some(msg.clone());
                storage::save(&dir, &r).map_err(|e| e.to_string())?;
                return Err(msg);
            }
        };
        append_log(&config_dir(&app), &r, "rangkuman", chars, &res);
        match (&res.output, &res.used) {
            (Some(doc), Some(_)) => {
                let won = attempts_of(&res, &ran).into_iter().find(|p| p.berhasil);
                r.rangkuman = Some(doc.clone());
                r.rangkuman_oleh = won.map(|p| RangkumanOleh { jenis: p.jenis, penyedia: p.penyedia, model: p.model });
                r.rangkuman_waktu = Some(chrono::Local::now().to_rfc3339());
                r.rangkuman_galat = None;
                let _ = std::fs::remove_file(dir.join(DOC_CACHE_FILE));
            }
            _ => r.rangkuman_galat = Some(reason(&res)),
        }
        storage::save(&dir, &r).map_err(|e| format!("Tidak bisa menyimpan rangkuman: {e}"))?;
        Ok(r)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn tanya_rapat(app: AppHandle, folder: String, pertanyaan: String) -> Result<TanyaJawab, String> {
    let dir = check_folder(&app, &folder)?;
    if pertanyaan.trim().is_empty() {
        return Err("Tulis pertanyaannya dulu.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.state::<AiState>();
        let mut r = storage::load(&dir)?;
        let lines = lines_of(&r);
        if lines.is_empty() {
            return Err("Transkrip rapat ini kosong.".to_string());
        }
        let title = title_with_date(&r);
        let input = PromptInput { title: &title, purpose: Purpose::parse(&r.tujuan), kind: kind_of(&r), lines: &lines, notes: None, sections: Sections::default() };
        let mut sent = 0;
        let (res, ran) = run_chain(&app, &st, Task::Tanya, |e, key| {
            let p = build_question(&input, r.ringkasan.as_ref(), r.rangkuman.as_deref(), &pertanyaan, ai::max_chars(e));
            sent = p.user.len();
            ai::chat(e, key, &p.system, &p.user, 900)
        })?;
        append_log(&config_dir(&app), &r, "tanya", sent, &res);
        let Some(text) = res.output.clone() else { return Err(reason(&res)) };
        let won = res.attempts.iter().find(|a| Some(&a.entry_id) == res.used.as_ref());
        let oleh = won.map(|a| format!("{} · {}", a.name, a.model)).unwrap_or_default();
        let jenis = attempts_of(&res, &ran).into_iter().find(|p| p.berhasil).map(|p| p.jenis).unwrap_or_default();
        let qa = TanyaJawab { tanya: pertanyaan.trim().to_string(), waktu: cited_times(&text), jawab: text.trim().to_string(), oleh, jenis };
        r.tanya.push(qa.clone());
        storage::save(&dir, &r).map_err(|e| e.to_string())?;
        Ok(qa)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn simpan_catatan(app: AppHandle, folder: String, catatan: String) -> Result<(), String> {
    let dir = check_folder(&app, &folder)?;
    let mut r = storage::load(&dir)?;
    r.catatan = catatan;
    storage::save(&dir, &r).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn ganti_judul(app: AppHandle, folder: String, judul: String) -> Result<String, String> {
    let judul = judul.split_whitespace().collect::<Vec<_>>().join(" ");
    if judul.is_empty() {
        return Err("Judul tidak boleh kosong.".into());
    }
    let judul: String = judul.chars().take(120).collect();
    let dir = check_folder(&app, &folder)?;
    let mut r = storage::load(&dir)?;
    r.judul = judul.clone();
    storage::save(&dir, &r).map_err(|e| e.to_string())?;
    Ok(judul)
}

#[tauri::command]
pub fn ganti_tujuan(app: AppHandle, folder: String, tujuan: String) -> Result<Rapat, String> {
    let dir = check_folder(&app, &folder)?;
    let mut r = storage::load(&dir)?;
    r.tujuan = storage::clean_purpose(&tujuan);
    storage::save(&dir, &r).map_err(|e| e.to_string())?;
    Ok(r)
}

#[tauri::command]
pub fn log_pengiriman(app: AppHandle) -> Vec<LogItem> {
    let text = std::fs::read_to_string(log_path(&config_dir(&app))).unwrap_or_default();
    let mut v: Vec<LogItem> = text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    v.reverse();
    v.truncate(500);
    v
}

#[tauri::command]
pub fn hapus_log(app: AppHandle) -> Result<(), String> {
    let p = log_path(&config_dir(&app));
    if p.exists() {
        std::fs::remove_file(p).map_err(|e| e.to_string())?;
    }
    Ok(())
}
