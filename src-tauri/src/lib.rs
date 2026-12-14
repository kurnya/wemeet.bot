
mod ai;
mod folder;
mod impor;
mod pemulihan;
mod recorder;
mod ringkasan;
mod storage;
mod unduh;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use wemeet_core::models;

use recorder::{Session, StartParams};
use storage::Rapat;

#[derive(Default)]
struct AppState {
    rec: Mutex<Option<Session>>,
}

#[derive(Serialize)]
struct Perangkat {
    nama: String,
    bawaan: bool,
}

#[derive(Serialize)]
struct DaftarPerangkat {
    mikrofon: Vec<Perangkat>,
    keluaran: Vec<Perangkat>,
}

fn fit_window(app: &tauri::App) {
    use tauri::{PhysicalPosition, PhysicalSize};
    let Some(w) = app.get_webview_window("main") else { return };
    let monitor = w.current_monitor().ok().flatten().or_else(|| w.primary_monitor().ok().flatten());
    if let Some(m) = monitor {
        let area = m.work_area();
        let (ax, ay, aw, ah) = (area.position.x, area.position.y, area.size.width as f64, area.size.height as f64);
        let scale = w.scale_factor().unwrap_or_else(|_| m.scale_factor());
        let want_w = (1280.0 * scale).min(aw * 0.92);
        let want_h = (820.0 * scale).min(ah * 0.92);
        let _ = w.set_size(PhysicalSize::new(want_w.round() as u32, want_h.round() as u32));
        if let (Ok(outer), Ok(inner)) = (w.outer_size(), w.inner_size()) {
            let (ow, oh) = (outer.width as f64, outer.height as f64);
            let max_w = aw * 0.92;
            let max_h = ah * 0.92;
            if ow > max_w || oh > max_h {
                let nw = (inner.width as f64 - (ow - max_w).max(0.0)).max(1.0);
                let nh = (inner.height as f64 - (oh - max_h).max(0.0)).max(1.0);
                let _ = w.set_size(PhysicalSize::new(nw.round() as u32, nh.round() as u32));
            }
        }
        let outer = w.outer_size().unwrap_or(PhysicalSize::new(want_w as u32, want_h as u32));
        let x = ax as f64 + (aw - outer.width as f64) / 2.0;
        let y = ay as f64 + (ah - outer.height as f64) / 2.0;
        let _ = w.set_position(PhysicalPosition::new(x.round() as i32, y.round().max(ay as f64) as i32));
    } else {
        let _ = w.center();
    }
    let _ = w.show();
}

#[tauri::command]
fn perangkat_audio() -> Result<DaftarPerangkat, String> {
    let (ins, outs) = wemeet_core::audio::list_devices().map_err(|e| format!("{e:#}"))?;
    let map = |v: Vec<wemeet_core::audio::DeviceInfo>| v.into_iter().map(|d| Perangkat { nama: d.name, bawaan: d.is_default }).collect();
    Ok(DaftarPerangkat { mikrofon: map(ins), keluaran: map(outs) })
}

fn akar_data_dari(exe_dir: &Path) -> Option<PathBuf> {
    exe_dir.join("uninstall.exe").is_file().then(|| exe_dir.join("data"))
}

pub(crate) fn akar_data() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    akar_data_dari(exe.parent()?)
}

pub(crate) fn meetings_dir(app: &AppHandle) -> PathBuf {
    if let Ok(p) = std::env::var("WEMEET_RAPAT") {
        return PathBuf::from(p);
    }
    if let Some(p) = ai::load(&ringkasan::config_dir(app)).folder_rapat.filter(|p| !p.trim().is_empty()) {
        return PathBuf::from(p);
    }
    if let Some(r) = akar_data() {
        return r.join("Rapat");
    }
    app.path().document_dir().unwrap_or_else(|_| std::env::temp_dir()).join("wemeet.bot").join("Rapat")
}

pub(crate) fn models_dir(app: &AppHandle) -> PathBuf {
    let app_dir = app.path().app_local_data_dir().unwrap_or_else(|_| std::env::temp_dir().join("wemeet.bot")).join("models");
    if let Ok(p) = std::env::var("WEMEET_MODELS") {
        return PathBuf::from(p);
    }
    if let Some(p) = ai::load(&ringkasan::config_dir(app)).folder_model.filter(|p| !p.trim().is_empty()) {
        return PathBuf::from(p);
    }
    if let Some(r) = akar_data() {
        return r.join("models");
    }
    let mut cands = vec![app_dir.clone()];
    if let Ok(cwd) = std::env::current_dir() {
        cands.push(cwd.join("models"));
        cands.push(cwd.join("..").join("models"));
    }
    let has_model = |d: &PathBuf| models::MODELS.iter().any(|m| d.join(m.file).exists());
    cands.into_iter().find(has_model).unwrap_or(app_dir)
}

#[derive(Serialize)]
struct ModelStatus {
    id: &'static str,
    label: &'static str,
    ukuran_mb: u32,
    ada: bool,
    url: String,
}

#[derive(Serialize)]
struct Info {
    folder_rapat: String,
    folder_model: String,
    gpu: bool,
    model_bawaan: &'static str,
    model: Vec<ModelStatus>,
    merekam: bool,
    mengunduh: Vec<String>,
    pengguna: String,
    nama_khusus: Option<String>,
    sistem: String,
    ram_gb: u64,
}

fn profil_komputer() -> (String, String, u64) {
    let nama = std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_default();
    let sistem = sysinfo::System::long_os_version().unwrap_or_default();
    let ram = sysinfo::System::new().map(|mut s| {
        s.refresh_memory();
        (s.total_memory() as f64 / 1_073_741_824.0).round() as u64
    });
    (nama, sistem, ram.unwrap_or(0))
}

#[tauri::command]
fn atur_nama(app: AppHandle, st: State<ringkasan::AiState>, nama: String) -> Result<Option<String>, String> {
    let nama: String = nama.trim().chars().take(40).collect();
    let nilai = (!nama.is_empty()).then_some(nama);
    let _g = st.guard();
    let dir = ringkasan::config_dir(&app);
    let mut s = ai::load(&dir);
    s.nama = nilai.clone();
    ai::save(&dir, &s)?;
    Ok(nilai)
}

#[tauri::command]
fn info_aplikasi(app: AppHandle, state: State<AppState>, unduh: State<unduh::Unduhan>) -> Info {
    let md = models_dir(&app);
    let gpu = wemeet_core::stt::gpu_aktif();
    let (pengguna, sistem, ram_gb) = profil_komputer();
    Info {
        folder_rapat: meetings_dir(&app).to_string_lossy().into_owned(),
        folder_model: md.to_string_lossy().into_owned(),
        gpu,
        model_bawaan: models::default_for(gpu).id,
        model: models::MODELS.iter().map(|m| ModelStatus { id: m.id, label: m.label, ukuran_mb: m.size_mb, ada: md.join(m.file).exists(), url: m.url() }).collect(),
        merekam: state.rec.lock().unwrap().is_some(),
        mengunduh: unduh.ids(),
        pengguna,
        nama_khusus: ai::load(&ringkasan::config_dir(&app)).nama,
        sistem,
        ram_gb,
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn mulai_rekam(
    app: AppHandle,
    state: State<AppState>,
    mode: String,
    model: Option<String>,
    mikrofon: Option<String>,
    keluaran: Option<String>,
    bahasa: Option<Vec<String>>,
    teliti: Option<bool>,
    judul: Option<String>,
    tujuan: Option<String>,
    mic_mati: Option<bool>,
) -> Result<(), String> {
    let mut rec = state.rec.lock().unwrap();
    if rec.is_some() {
        return Err("Masih ada rekaman yang berjalan.".into());
    }
    let gpu = wemeet_core::stt::gpu_aktif();
    let md = models_dir(&app);
    let wanted = model.as_deref().and_then(models::by_id).filter(|m| md.join(m.file).exists());
    let info = wanted
        .or_else(|| Some(models::default_for(gpu)).filter(|m| md.join(m.file).exists()))
        .or_else(|| models::MODELS.iter().find(|m| md.join(m.file).exists()))
        .ok_or_else(|| {
            let m = models::default_for(gpu);
            format!("Belum ada model Whisper. Buka Pengaturan > Transkripsi, lalu unduh {} ({} MB).", m.label, m.size_mb)
        })?;
    let langs = bahasa.filter(|b| !b.is_empty()).unwrap_or_else(|| vec!["id".into(), "en".into()]);
    let start = chrono::Local::now();
    let purpose = tujuan.as_deref().map(storage::clean_purpose).unwrap_or_else(|| "rapat".into());
    let noun = match purpose.as_str() {
        "belajar" => "Belajar",
        "seminar" => "Seminar",
        "wawancara" => "Wawancara",
        "umum" => "Rekaman",
        _ => "Rapat",
    };
    let title = judul.map(|j| j.trim().to_string()).filter(|j| !j.is_empty()).unwrap_or_else(|| format!("{noun} {}", start.format("%d-%m-%Y %H.%M")));
    let online = mode != "offline";
    let dir = storage::new_meeting_dir(&meetings_dir(&app), &start.format("%Y-%m-%d %H%M").to_string(), &title).map_err(|e| format!("Tidak bisa membuat folder rapat: {e}"))?;
    let draft = Rapat {
        id: dir.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
        judul: title,
        mode: if online { "online" } else { "offline" }.into(),
        mulai: start.to_rfc3339(),
        model: info.id.to_string(),
        gpu,
        bahasa_kandidat: langs.clone(),
        folder: dir.to_string_lossy().into_owned(),
        tujuan: purpose,
        status: Some("merekam".into()),
        ..Default::default()
    };
    storage::save(&dir, &draft).map_err(|e| format!("Tidak bisa menyimpan rapat: {e}"))?;
    let session = Session::start(
        app,
        StartParams {
            dir: dir.clone(),
            online,
            model_path: md.join(info.file),
            gpu,
            mic: mikrofon.filter(|s| !s.is_empty()),
            output: keluaran.filter(|s| !s.is_empty()),
            languages: langs,
            careful: teliti.unwrap_or(true),
            mic_off: mic_mati.unwrap_or(false),
        },
    )
    .inspect_err(|_| {
        let _ = std::fs::remove_dir_all(&dir);
    })?;
    *rec = Some(session);
    Ok(())
}

#[tauri::command]
fn jeda_rekam(state: State<AppState>, jeda: bool) -> Result<(), String> {
    match state.rec.lock().unwrap().as_ref() {
        Some(s) => {
            s.set_paused(jeda);
            Ok(())
        }
        None => Err("Tidak ada rekaman yang berjalan.".into()),
    }
}

#[tauri::command]
fn mic_rekam(state: State<AppState>, aktif: bool) -> Result<bool, String> {
    match state.rec.lock().unwrap().as_ref() {
        Some(s) => Ok(s.set_mic_off(!aktif, s.online())),
        None => Err("Tidak ada rekaman yang berjalan.".into()),
    }
}

#[tauri::command]
async fn akhiri_rekam(app: AppHandle, state: State<'_, AppState>, judul: String, catatan: String) -> Result<Rapat, String> {
    let session = state.rec.lock().unwrap().take().ok_or("Tidak ada rekaman yang berjalan.")?;
    tauri::async_runtime::spawn_blocking(move || {
        let dir = session.dir.clone();
        let mut r = storage::load(&dir)?;
        let (segmen, durasi_ms, berkas, mic_mati) = session.finish()?;
        if !judul.trim().is_empty() {
            r.judul = judul.trim().to_string();
        }
        r.durasi_ms = durasi_ms;
        r.segmen = segmen;
        r.catatan = catatan;
        r.berkas = berkas;
        r.mic_mati = mic_mati;
        r.status = None;
        storage::save(&dir, &r).map_err(|e| format!("Tidak bisa menyimpan rapat: {e}"))?;
        pemulihan::tidy_after_recording(&app, &dir, &mut r);
        Ok(r)
    })
    .await
    .map_err(|e| format!("{e}"))?
}

pub const PLAYBACK_FILE: &str = "rekaman.wav";

#[tauri::command]
async fn berkas_putar(app: AppHandle, folder: String) -> Result<String, String> {
    let root = meetings_dir(&app).canonicalize().map_err(|e| format!("Folder rapat tidak ditemukan: {e}"))?;
    let dir = PathBuf::from(&folder).canonicalize().map_err(|e| format!("Folder rapat tidak ditemukan: {e}"))?;
    if !dir.starts_with(&root) {
        return Err("Folder di luar folder rapat.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        for name in ["rekaman.opus", PLAYBACK_FILE, "ruangan.opus", "ruangan.wav"] {
            let p = dir.join(name);
            if p.exists() {
                return Ok(p);
            }
        }
        let play = dir.join(PLAYBACK_FILE);
        let pick = |stem: &str| ["opus", "wav"].iter().map(|e| dir.join(format!("{stem}.{e}"))).find(|p| p.exists());
        if let (Some(me), Some(them)) = (pick("saya"), pick("mereka")) {
            let a = wemeet_core::codec::read_any(&me).map_err(|e| format!("{e:#}"))?;
            let b = wemeet_core::codec::read_any(&them).map_err(|e| format!("{e:#}"))?;
            wemeet_core::audio::write_wav(&play, &wemeet_core::mix::mix(&a, &b)).map_err(|e| format!("{e:#}"))?;
            return Ok(play);
        }
        Err("Berkas audio rapat ini tidak ditemukan.".to_string())
    })
    .await
    .map_err(|e| format!("{e}"))?
    .map(|p| p.to_string_lossy().trim_start_matches(r"\\?\").to_string())
}

#[tauri::command]
async fn hapus_rapat(app: AppHandle, folder: String) -> Result<(), String> {
    let dir = ringkasan::check_folder(&app, &folder)?;
    let root = meetings_dir(&app).canonicalize().map_err(|e| e.to_string())?;
    if dir == root {
        return Err("Folder rapat utama tidak boleh dihapus.".into());
    }
    if !dir.join("rapat.json").exists() {
        return Err("Folder ini bukan folder rapat.".into());
    }
    let dir = PathBuf::from(dir.to_string_lossy().trim_start_matches(r"\\?\").to_string());
    tauri::async_runtime::spawn_blocking(move || {
        let mut last = String::new();
        for _ in 0..5 {
            match trash::delete(&dir) {
                Ok(()) => return Ok(()),
                Err(e) => last = e.to_string(),
            }
            std::thread::sleep(std::time::Duration::from_millis(400));
        }
        Err(format!("Rapat tidak bisa dipindahkan ke Recycle Bin: {last}. Tutup program lain yang membuka berkas rapat ini, lalu coba lagi."))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn daftar_rapat(app: AppHandle) -> Vec<Rapat> {
    storage::list(&meetings_dir(&app)).into_iter().filter(|r| r.status.as_deref() != Some("merekam")).collect()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .manage(ringkasan::AiState::default())
        .manage(unduh::Unduhan::default())
        .setup(|app| {
            let dir = meetings_dir(app.handle());
            let _ = std::fs::create_dir_all(&dir);
            if let Err(e) = app.asset_protocol_scope().allow_directory(&dir, true) {
                eprintln!("tidak bisa mengizinkan folder rapat untuk diputar: {e}");
            }
            fit_window(app);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            perangkat_audio,
            info_aplikasi,
            mulai_rekam,
            jeda_rekam,
            mic_rekam,
            akhiri_rekam,
            daftar_rapat,
            berkas_putar,
            hapus_rapat,
            folder::pilih_folder,
            impor::pilih_audio,
            impor::impor_audio,
            folder::pindah_folder_rapat,
            atur_nama,
            unduh::unduh_model,
            unduh::batal_unduh,
            unduh::pilih_folder_model,
            unduh::atur_folder_model,
            folder::ukuran_penyimpanan,
            folder::simpan_pdf,
            pemulihan::rapat_terhenti,
            pemulihan::pulihkan_rapat,
            pemulihan::atur_format_rekaman,
            ringkasan::pengaturan_ringkasan,
            ringkasan::simpan_penyedia,
            ringkasan::hapus_penyedia,
            ringkasan::urutkan_penyedia,
            ringkasan::atur_ringkasan,
            ringkasan::pulihkan_penyedia,
            ringkasan::tes_penyedia,
            ringkasan::ringkas_rapat,
            ringkasan::tanya_rapat,
            ringkasan::log_pengiriman,
            ringkasan::hapus_log,
            ringkasan::simpan_catatan,
            ringkasan::ganti_judul,
            ringkasan::ganti_tujuan,
            ringkasan::rangkum_rapat,
            ringkasan::atur_tugas,
        ])
        .run(tauri::generate_context!())
        .expect("gagal menjalankan wemeet.bot");
}

#[cfg(test)]
mod tests_data {
    use super::*;

    #[test]
    fn data_root_follows_the_installer_marker() {
        let d = std::env::temp_dir().join(format!("wemeet-akar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(akar_data_dari(&d), None);
        std::fs::write(d.join("uninstall.exe"), b"").unwrap();
        assert_eq!(akar_data_dari(&d), Some(d.join("data")));
    }
}
