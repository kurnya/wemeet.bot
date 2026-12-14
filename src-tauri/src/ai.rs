
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use wemeet_core::summarize::{Chain, Entry, Failure, Provider, Sections};

const SERVICE: &str = "wemeet.bot";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pilihan {
    pub id: String,
    #[serde(default)]
    pub model: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Tugas {
    #[serde(default)]
    pub ringkasan: Vec<Pilihan>,
    #[serde(default)]
    pub rangkuman: Vec<Pilihan>,
    #[serde(default)]
    pub tanya: Vec<Pilihan>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Task {
    Ringkasan,
    Rangkuman,
    Tanya,
}

pub const SEP: char = '|';

pub fn real_id(chain_id: &str) -> &str {
    chain_id.split(SEP).next().unwrap_or(chain_id)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub chain: Chain,
    #[serde(default)]
    pub sections: Sections,
    #[serde(default)]
    pub folder_rapat: Option<String>,
    #[serde(default)]
    pub folder_model: Option<String>,
    #[serde(default)]
    pub nama: Option<String>,
    #[serde(default)]
    pub tugas: Tugas,
    #[serde(default)]
    pub rangkuman_otomatis: bool,
    #[serde(default = "default_format")]
    pub format_audio: String,
    #[serde(default)]
    pub istirahat: std::collections::BTreeMap<String, u64>,
}

fn default_format() -> String {
    "opus".into()
}

impl Settings {
    pub fn opus(&self) -> bool {
        self.format_audio != "wav"
    }

    pub fn picks(&self, task: Task) -> Vec<Pilihan> {
        let list = match task {
            Task::Ringkasan => &self.tugas.ringkasan,
            Task::Rangkuman => &self.tugas.rangkuman,
            Task::Tanya => &self.tugas.tanya,
        };
        let valid: Vec<Pilihan> = list.iter().filter(|p| self.chain.entries.iter().any(|e| e.id == p.id)).cloned().collect();
        if valid.is_empty() {
            self.chain.entries.iter().map(|e| Pilihan { id: e.id.clone(), model: None }).collect()
        } else {
            valid
        }
    }

    pub fn chain_for(&self, task: Task, now: u64) -> Chain {
        let mut entries = Vec::new();
        for p in self.picks(task) {
            let Some(e) = self.chain.entries.iter().find(|e| e.id == p.id) else { continue };
            let model = p.model.clone().filter(|m| !m.trim().is_empty()).unwrap_or_else(|| e.model.clone());
            let id = format!("{}{SEP}{model}", e.id);
            if entries.iter().any(|x: &Entry| x.id == id) {
                continue;
            }
            let mut c = e.clone();
            c.cooling_until = self.istirahat.get(&id).copied().filter(|&t| t > now);
            c.model = model;
            c.id = id;
            entries.push(c);
        }
        let mut chain = Chain::new(entries);
        chain.failover = self.chain.failover;
        chain
    }

    pub fn absorb(&mut self, ran: &Chain, now: u64) {
        for c in &ran.entries {
            match c.cooling_until {
                Some(t) if t > now => {
                    self.istirahat.insert(c.id.clone(), t);
                }
                _ => {
                    self.istirahat.remove(&c.id);
                }
            }
        }
        self.istirahat.retain(|_, t| *t > now);
        for e in &mut self.chain.entries {
            if ran.entries.iter().any(|c| real_id(&c.id) == e.id && c.invalid) {
                e.invalid = true;
            }
            let prefix = format!("{}{SEP}", e.id);
            e.cooling_until = self.istirahat.iter().filter(|(k, _)| k.starts_with(&prefix)).map(|(_, t)| *t).max();
        }
    }

    pub fn forget(&mut self, id: &str) {
        let prefix = format!("{id}{SEP}");
        self.istirahat.retain(|k, _| !k.starts_with(&prefix));
        for list in [&mut self.tugas.ringkasan, &mut self.tugas.rangkuman, &mut self.tugas.tanya] {
            list.retain(|p| p.id != id);
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self { chain: Chain::new(Vec::new()), sections: Sections::default(), folder_rapat: None, folder_model: None, nama: None, tugas: Tugas::default(), rangkuman_otomatis: false, format_audio: default_format(), istirahat: Default::default() }
    }
}

pub fn settings_path(config_dir: &Path) -> PathBuf {
    config_dir.join("pengaturan.json")
}

pub fn load(config_dir: &Path) -> Settings {
    std::fs::read_to_string(settings_path(config_dir)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn save(config_dir: &Path, s: &Settings) -> Result<(), String> {
    std::fs::create_dir_all(config_dir).map_err(|e| e.to_string())?;
    let t = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    std::fs::write(settings_path(config_dir), t).map_err(|e| e.to_string())
}

// key

fn entry(id: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, id).map_err(|e| format!("Credential Manager: {e}"))
}

pub fn key_get(id: &str) -> Option<String> {
    entry(id).ok()?.get_password().ok()
}

pub fn key_set(id: &str, key: &str) -> Result<(), String> {
    entry(id)?.set_password(key).map_err(|e| format!("Tidak bisa menyimpan key di Credential Manager: {e}"))
}

pub fn key_delete(id: &str) {
    if let Ok(e) = entry(id) {
        let _ = e.delete_credential();
    }
}

// alamat dan batas

pub fn base_url(provider: Provider, custom: Option<&str>) -> String {
    let custom = custom.map(|s| s.trim().trim_end_matches('/').to_string()).filter(|s| !s.is_empty());
    match provider {
        Provider::Groq => "https://api.groq.com/openai/v1".into(),
        Provider::Claude => "https://api.anthropic.com/v1".into(),
        Provider::Ollama => custom.unwrap_or_else(|| "http://localhost:11434/v1".into()),
        Provider::OpenAiCompat => custom.unwrap_or_default(),
    }
}

pub fn preset_of(provider: Provider, base: Option<&str>) -> &'static str {
    match provider {
        Provider::Groq => "groq",
        Provider::Claude => "claude",
        Provider::Ollama => "ollama",
        Provider::OpenAiCompat => {
            let u = base.unwrap_or_default();
            if u.contains("generativelanguage.googleapis.com") {
                "gemini"
            } else if u.contains("openrouter.ai") {
                "openrouter"
            } else if u.contains("cerebras.ai") {
                "cerebras"
            } else {
                "compat"
            }
        }
    }
}

pub fn max_chars(e: &Entry) -> usize {
    let url = base_url(e.provider, e.base_url.as_deref());
    if url.contains("generativelanguage.googleapis.com") {
        400_000
    } else if e.provider == Provider::Groq || url.contains("cerebras") {
        16_000
    } else {
        60_000
    }
}

// HTTP

fn client(timeout_secs: u64) -> Result<reqwest::blocking::Client, Failure> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .connect_timeout(Duration::from_secs(10))
        .user_agent("wemeet.bot/0.1")
        .build()
        .map_err(|e| Failure::Network(e.to_string()))
}

fn net_err(e: reqwest::Error) -> Failure {
    if e.is_timeout() {
        Failure::Timeout
    } else {
        Failure::Network(e.to_string())
    }
}

fn request(rb: reqwest::blocking::RequestBuilder) -> Result<Value, Failure> {
    let resp = rb.send().map_err(net_err)?;
    let status = resp.status().as_u16();
    let retry_after = resp.headers().get("retry-after").and_then(|v| v.to_str().ok()).map(str::to_string);
    let body = resp.text().map_err(net_err)?;
    if !(200..300).contains(&status) {
        return Err(Failure::from_http(status, retry_after.as_deref(), &body));
    }
    serde_json::from_str(&body).map_err(|_| Failure::Invalid(format!("jawaban bukan JSON: {}", body.chars().take(200).collect::<String>())))
}

pub fn chat_patient(e: &Entry, key: Option<&str>, system: &str, user: &str, max_tokens: u32, on_wait: &mut dyn FnMut(u64)) -> Result<String, Failure> {
    let mut waits = 0;
    loop {
        match chat_once(e, key, system, user, max_tokens) {
            Err(Failure::RateLimited { retry_after }) if waits < 6 => {
                let s = match retry_after {
                    Some(s) if s <= 90 => s,
                    None => 20,
                    Some(_) => return Err(Failure::RateLimited { retry_after }),
                };
                waits += 1;
                on_wait(s.max(1));
                std::thread::sleep(Duration::from_secs(s.max(1) + 1));
            }
            r => return r,
        }
    }
}

pub fn chat(e: &Entry, key: Option<&str>, system: &str, user: &str, max_tokens: u32) -> Result<String, Failure> {
    match chat_once(e, key, system, user, max_tokens) {
        Err(Failure::RateLimited { retry_after: Some(s) }) if s <= 20 => {
            std::thread::sleep(Duration::from_secs(s.max(1)));
            chat_once(e, key, system, user, max_tokens)
        }
        r => r,
    }
}

fn gemini_native(url: &str) -> Option<String> {
    if !url.contains("generativelanguage.googleapis.com") {
        return None;
    }
    let u = url.trim_end_matches('/');
    let u = u.strip_suffix("/openai").unwrap_or(u);
    Some(if u.ends_with("/v1beta") || u.ends_with("/v1") { u.to_string() } else { "https://generativelanguage.googleapis.com/v1beta".to_string() })
}

/// Teks dari jawaban generateContent Gemini.
fn gemini_text(v: &Value) -> Result<String, Failure> {
    let cand = &v["candidates"][0];
    let text: String = cand["content"]["parts"].as_array().map(|a| a.iter().filter(|p| p["thought"].as_bool() != Some(true)).filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("")).unwrap_or_default();
    if !text.trim().is_empty() {
        return Ok(text);
    }
    let why = cand["finishReason"].as_str().or_else(|| v["promptFeedback"]["blockReason"].as_str()).unwrap_or("kosong");
    Err(Failure::Invalid(format!("Gemini tidak memberi jawaban ({why})")))
}

fn chat_once(e: &Entry, key: Option<&str>, system: &str, user: &str, max_tokens: u32) -> Result<String, Failure> {
    let c = client(180)?;
    let base = base_url(e.provider, e.base_url.as_deref());
    if let Some(native) = gemini_native(&base) {
        let v = request(
            c.post(format!("{native}/models/{}:generateContent", e.model.trim_start_matches("models/")))
                .header("x-goog-api-key", key.unwrap_or_default())
                .json(&json!({
                    "systemInstruction": { "parts": [{ "text": system }] },
                    "contents": [{ "role": "user", "parts": [{ "text": user }] }],
                    "generationConfig": { "temperature": 0.2, "maxOutputTokens": (max_tokens * 4).max(8_192) },
                })),
        )?;
        return gemini_text(&v);
    }
    if e.provider == Provider::Claude {
        let v = request(
            c.post(format!("{base}/messages"))
                .header("x-api-key", key.unwrap_or_default())
                .header("anthropic-version", "2023-06-01")
                .json(&json!({ "model": e.model, "max_tokens": max_tokens, "system": system, "messages": [{ "role": "user", "content": user }] })),
        )?;
        let text: String = v["content"].as_array().map(|a| a.iter().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("")).unwrap_or_default();
        return if text.is_empty() { Err(Failure::Invalid("jawaban kosong".into())) } else { Ok(text) };
    }
    let mut rb = c.post(format!("{base}/chat/completions")).json(&json!({
        "model": e.model,
        "temperature": 0.2,
        "max_tokens": max_tokens,
        "messages": [{ "role": "system", "content": system }, { "role": "user", "content": user }],
    }));
    if let Some(k) = key.filter(|k| !k.is_empty()) {
        rb = rb.bearer_auth(k);
    }
    let v = request(rb)?;
    let text = v["choices"][0]["message"]["content"].as_str().unwrap_or_default().to_string();
    if text.is_empty() {
        Err(Failure::Invalid("jawaban kosong".into()))
    } else {
        Ok(text)
    }
}

pub fn list_models(provider: Provider, base: Option<&str>, key: Option<&str>) -> Result<Vec<String>, String> {
    let url = base_url(provider, base);
    if url.is_empty() {
        return Err("Isi alamat API dulu.".into());
    }
    let c = client(20).map_err(|e| e.short())?;
    let native = gemini_native(&url);
    let mut rb = match &native {
        Some(n) => c.get(format!("{n}/models?pageSize=1000")).header("x-goog-api-key", key.unwrap_or_default()),
        None => c.get(format!("{url}/models")),
    };
    if native.is_some() {
    } else if provider == Provider::Claude {
        rb = rb.header("x-api-key", key.unwrap_or_default()).header("anthropic-version", "2023-06-01");
    } else if let Some(k) = key.filter(|k| !k.is_empty()) {
        rb = rb.bearer_auth(k);
    }
    let v = request(rb).map_err(|f| match f {
        Failure::Unauthorized(_) => "Key ditolak penyedia. Periksa lagi key-nya.".to_string(),
        Failure::Network(m) => format!("Tidak bisa terhubung ke {url}: {m}"),
        Failure::Timeout => format!("{url} tidak menjawab."),
        other => format!("Gagal: {}", other.short()),
    })?;
    let mut ids: Vec<String> = v["data"].as_array().or_else(|| v["models"].as_array()).map(|a| {
        a.iter()
            // Gemini: hanya model yang bisa membuat teks.
            .filter(|m| m["supportedGenerationMethods"].as_array().is_none_or(|g| g.iter().any(|x| x == "generateContent")))
            .filter_map(|m| m["id"].as_str().or_else(|| m["name"].as_str()).map(|s| s.trim_start_matches("models/").to_string()))
            .collect()
    }).unwrap_or_default();
    ids.retain(|m| {
        let l = m.to_lowercase();
        !["whisper", "tts", "embed", "guard", "moderation", "image", "vision-preview", "audio", "orpheus"].iter().any(|x| l.contains(x))
    });
    ids.sort();
    ids.dedup();
    if ids.is_empty() {
        return Err("Terhubung, tetapi penyedia tidak mengembalikan daftar model. Tulis nama model sendiri.".into());
    }
    Ok(ids)
}

pub fn suggest_model(ids: &[String]) -> Option<String> {
    let mut flash: Vec<&String> = ids.iter().filter(|m| m.starts_with("gemini-") && m.contains("flash") && !["lite", "preview", "exp", "latest", "live", "tts", "image"].iter().any(|x| m.contains(x))).collect();
    if !flash.is_empty() {
        let ver = |m: &str| m.trim_start_matches("gemini-").split('-').next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        flash.sort_by(|a, b| ver(b).partial_cmp(&ver(a)).unwrap_or(std::cmp::Ordering::Equal));
        return Some(flash[0].clone());
    }
    let prefs = ["gpt-oss-120b", "llama-3.3-70b", "claude-haiku", "gemini-", "qwen", "llama", "gpt-oss"];
    for p in prefs {
        if let Some(m) = ids.iter().find(|m| m.contains(p) && !m.contains("preview")) {
            return Some(m.clone());
        }
    }
    ids.first().cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;

    fn fake(replies: Vec<(u16, &'static str, String)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", l.local_addr().unwrap());
        let h = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for (status, extra, body) in replies {
                let (mut s, _) = l.accept().unwrap();
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut first = String::new();
                r.read_line(&mut first).unwrap();
                let mut len = 0;
                let mut auth = String::new();
                loop {
                    let mut h = String::new();
                    r.read_line(&mut h).unwrap();
                    if h == "\r\n" {
                        break;
                    }
                    let lower = h.to_lowercase();
                    if let Some(v) = lower.strip_prefix("content-length:") {
                        len = v.trim().parse().unwrap();
                    }
                    if lower.starts_with("authorization:") {
                        auth = h.trim().to_string();
                    }
                }
                let mut b = vec![0; len];
                r.read_exact(&mut b).unwrap();
                seen.push(format!("{} {} {}", first.trim(), auth, String::from_utf8_lossy(&b)));
                let resp = format!("HTTP/1.1 {status} X\r\nContent-Type: application/json\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                s.write_all(resp.as_bytes()).unwrap();
            }
            seen
        });
        (url, h)
    }

    fn entry(url: &str) -> Entry {
        Entry { id: "t".into(), name: "Uji".into(), provider: Provider::OpenAiCompat, model: "m1".into(), base_url: Some(url.into()), key_last4: Some("abcd".into()), cooling_until: None, invalid: false, models: Vec::new() }
    }

    #[test]
    fn lists_models_and_chats() {
        let (url, h) = fake(vec![
            (200, "", r#"{"data":[{"id":"llama-3.3-70b-versatile"},{"id":"whisper-large-v3"},{"id":"openai/gpt-oss-120b"}]}"#.into()),
            (200, "", r#"{"choices":[{"message":{"content":"halo"}}]}"#.into()),
        ]);
        let m = list_models(Provider::OpenAiCompat, Some(&url), Some("sk-1")).unwrap();
        assert_eq!(m, vec!["llama-3.3-70b-versatile", "openai/gpt-oss-120b"]);
        assert_eq!(suggest_model(&m).as_deref(), Some("openai/gpt-oss-120b"));
        assert_eq!(chat(&entry(&url), Some("sk-1"), "sis", "isi", 100).unwrap(), "halo");
        let seen = h.join().unwrap();
        assert!(seen[0].starts_with("GET /v1/models"));
        assert!(seen[1].contains("Bearer sk-1") && seen[1].contains("\"model\":\"m1\""));
    }

    #[test]
    fn short_retry_after_is_waited_once() {
        let (url, h) = fake(vec![
            (429, "Retry-After: 1\r\n", "{}".into()),
            (200, "", r#"{"choices":[{"message":{"content":"ok"}}]}"#.into()),
        ]);
        assert_eq!(chat(&entry(&url), Some("k"), "s", "u", 10).unwrap(), "ok");
        assert_eq!(h.join().unwrap().len(), 2);
    }

    #[test]
    fn patient_chat_waits_minute_limits_but_not_daily_ones() {
        let (url, h) = fake(vec![
            (429, "Retry-After: 1\r\n", "{}".into()),
            (429, "Retry-After: 2\r\n", "{}".into()),
            (200, "", r#"{"choices":[{"message":{"content":"ok"}}]}"#.into()),
            (429, "Retry-After: 3600\r\n", "{}".into()),
        ]);
        let mut waited = Vec::new();
        assert_eq!(chat_patient(&entry(&url), Some("k"), "s", "u", 10, &mut |s| waited.push(s)).unwrap(), "ok");
        assert_eq!(waited, vec![1, 2]);
        assert_eq!(chat_patient(&entry(&url), Some("k"), "s", "u", 10, &mut |_| panic!("tidak boleh menunggu")), Err(Failure::RateLimited { retry_after: Some(3600) }));
        assert_eq!(h.join().unwrap().len(), 4);
    }

    #[test]
    fn gemini_native_route_and_answer() {
        assert_eq!(gemini_native("https://generativelanguage.googleapis.com/v1beta/openai").as_deref(), Some("https://generativelanguage.googleapis.com/v1beta"));
        assert_eq!(gemini_native("https://api.groq.com/openai/v1"), None);
        let v = serde_json::json!({"candidates":[{"content":{"parts":[{"text":"mikir","thought":true},{"text":"{\"ringkasan\":\"x\"}"}]},"finishReason":"STOP"}]});
        assert_eq!(gemini_text(&v).unwrap(), "{\"ringkasan\":\"x\"}");
        let empty = serde_json::json!({"candidates":[{"content":{"parts":[]},"finishReason":"MAX_TOKENS"}]});
        assert!(matches!(gemini_text(&empty), Err(Failure::Invalid(m)) if m.contains("MAX_TOKENS")));
        let ids: Vec<String> = ["gemini-2.0-flash", "gemini-3.5-flash", "gemini-3.5-flash-lite", "gemini-3.6-flash-preview", "gemini-3.5-pro"].iter().map(|s| s.to_string()).collect();
        assert_eq!(suggest_model(&ids).as_deref(), Some("gemini-3.5-flash"));
    }

    #[test]
    fn errors_are_classified() {
        let (url, _h) = fake(vec![
            (401, "", "{}".into()),
            (429, "Retry-After: 120\r\n", "{}".into()),
            (404, "", r#"{"error":"model"}"#.into()),
        ]);
        let e = entry(&url);
        assert_eq!(chat(&e, Some("k"), "s", "u", 10), Err(Failure::Unauthorized(401)));
        assert_eq!(chat(&e, Some("k"), "s", "u", 10), Err(Failure::RateLimited { retry_after: Some(120) }));
        assert!(matches!(chat(&e, Some("k"), "s", "u", 10), Err(Failure::NotSupported(404, _))));
    }

    #[test]
    fn tasks_pick_their_own_key_and_model_and_cool_separately() {
        let mut s = Settings::default();
        let mut g = entry("https://api.groq.com/openai/v1");
        g.id = "groq".into();
        g.model = "gpt-oss-120b".into();
        let mut m = entry("https://generativelanguage.googleapis.com/v1beta/openai");
        m.id = "gem".into();
        m.model = "gemini-flash".into();
        s.chain.entries = vec![g, m];
        // Bawaan: semua key sesuai urutan daftar.
        assert_eq!(s.chain_for(Task::Tanya, 0).entries.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), vec!["groq|gpt-oss-120b", "gem|gemini-flash"]);
        s.tugas.rangkuman = vec![Pilihan { id: "gem".into(), model: Some("gemini-pro".into()) }, Pilihan { id: "gem".into(), model: None }];
        let mut c = s.chain_for(Task::Rangkuman, 100);
        assert_eq!(c.entries.iter().map(|e| (e.id.as_str(), e.model.as_str())).collect::<Vec<_>>(), vec![("gem|gemini-pro", "gemini-pro"), ("gem|gemini-flash", "gemini-flash")]);
        c.entries[0].cooling_until = Some(500);
        s.absorb(&c, 100);
        let c2 = s.chain_for(Task::Rangkuman, 200);
        assert_eq!(c2.primary(200).map(|e| e.id.as_str()), Some("gem|gemini-flash"));
        assert_eq!(s.chain.entries[1].cooling_until, Some(500));
        s.forget("gem");
        assert!(s.tugas.rangkuman.is_empty() && s.istirahat.is_empty());
    }

    #[test]
    fn settings_never_contain_keys() {
        let dir = std::env::temp_dir().join(format!("wemeet-ai-{}", std::process::id()));
        let mut s = Settings::default();
        s.chain.entries.push(entry("https://x"));
        save(&dir, &s).unwrap();
        let text = std::fs::read_to_string(settings_path(&dir)).unwrap();
        assert!(!text.contains("sk-"));
        assert_eq!(load(&dir).chain.entries[0].model, "m1");
        let _ = std::fs::remove_dir_all(dir);
    }
}
