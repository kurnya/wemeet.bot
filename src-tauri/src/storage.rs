
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use wemeet_core::summarize::Summary;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Segmen {
    pub mulai_ms: u64,
    pub selesai_ms: u64,
    pub pembicara: Option<String>,
    pub teks: String,
    pub bahasa: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Rapat {
    /// Nama folder rapat.
    pub id: String,
    pub judul: String,
    /// "online" atau "offline".
    pub mode: String,
    pub mulai: String,
    pub durasi_ms: u64,
    pub model: String,
    pub gpu: bool,
    pub bahasa_kandidat: Vec<String>,
    pub segmen: Vec<Segmen>,
    pub catatan: String,
    pub berkas: Vec<String>,
    #[serde(default)]
    pub tujuan: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mic_mati: Vec<[u64; 2]>,
    #[serde(default)]
    pub folder: String,
    #[serde(default)]
    pub ringkasan: Option<Summary>,
    #[serde(default)]
    pub ringkasan_oleh: Option<String>,
    #[serde(default)]
    pub ringkasan_waktu: Option<String>,
    /// Alasan ringkasan terakhir gagal.
    #[serde(default)]
    pub ringkasan_galat: Option<String>,
    #[serde(default)]
    pub percobaan: Vec<Percobaan>,
    /// Riwayat "Tanya rapat ini".
    #[serde(default)]
    pub tanya: Vec<TanyaJawab>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default)]
    pub rangkuman: Option<String>,
    #[serde(default)]
    pub rangkuman_oleh: Option<RangkumanOleh>,
    #[serde(default)]
    pub rangkuman_waktu: Option<String>,
    #[serde(default)]
    pub rangkuman_galat: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RangkumanOleh {
    pub jenis: String,
    pub penyedia: String,
    pub model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Percobaan {
    #[serde(default)]
    pub jenis: String,
    pub penyedia: String,
    pub model: String,
    pub hasil: String,
    pub berhasil: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TanyaJawab {
    pub tanya: String,
    pub jawab: String,
    /// Waktu (detik) yang dirujuk jawaban.
    #[serde(default)]
    pub waktu: Vec<u64>,
    pub oleh: String,
    #[serde(default)]
    pub jenis: String,
}

pub fn safe_name(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() { ' ' } else { c })
        .collect();
    let t = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let t: String = t.chars().take(60).collect();
    t.trim_end_matches('.').trim().to_string()
}

pub fn new_meeting_dir(root: &Path, prefix: &str, title: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(root)?;
    let base = {
        let t = safe_name(title);
        if t.is_empty() { prefix.to_string() } else { format!("{prefix} {t}") }
    };
    let mut dir = root.join(&base);
    let mut n = 2;
    while dir.exists() {
        dir = root.join(format!("{base} ({n})"));
        n += 1;
    }
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn save(dir: &Path, r: &Rapat) -> std::io::Result<()> {
    let json = serde_json::to_string_pretty(r).map_err(std::io::Error::other)?;
    std::fs::write(dir.join("rapat.json"), json)
}

/// Baca satu rapat dari foldernya.
pub fn load(dir: &Path) -> Result<Rapat, String> {
    let text = std::fs::read_to_string(dir.join("rapat.json")).map_err(|e| format!("Rapat tidak bisa dibaca: {e}"))?;
    let mut r: Rapat = serde_json::from_str(&text).map_err(|e| format!("rapat.json rusak: {e}"))?;
    r.id = dir.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    r.folder = dir.to_string_lossy().trim_start_matches(r"\\?\").to_string();
    Ok(r)
}

pub fn list(root: &Path) -> Vec<Rapat> {
    let Ok(rd) = std::fs::read_dir(root) else { return Vec::new() };
    let mut out: Vec<Rapat> = rd
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .filter_map(|e| {
            let p = e.path();
            let text = std::fs::read_to_string(p.join("rapat.json")).ok()?;
            let mut r: Rapat = serde_json::from_str(&text).ok()?;
            r.id = e.file_name().to_string_lossy().into_owned();
            r.folder = p.to_string_lossy().into_owned();
            Some(r)
        })
        .collect();
    out.sort_by(|a, b| b.mulai.cmp(&a.mulai));
    out
}

pub fn clean_purpose(s: &str) -> String {
    match s.trim() {
        t @ ("rapat" | "belajar" | "seminar" | "wawancara" | "umum") => t.to_string(),
        _ => "umum".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_safe_and_unique() {
        assert_eq!(safe_name("Rapat: Q1/Q2 *penting*?"), "Rapat Q1 Q2 penting");
        let root = std::env::temp_dir().join(format!("wemeet-test-{}", std::process::id()));
        let a = new_meeting_dir(&root, "2026-12-12 2150", "Sinkron").unwrap();
        let b = new_meeting_dir(&root, "2026-12-12 2150", "Sinkron").unwrap();
        assert_ne!(a, b);
        assert!(b.file_name().unwrap().to_string_lossy().ends_with("(2)"));
        let r = Rapat {
            id: String::new(),
            judul: "Sinkron".into(),
            mode: "online".into(),
            mulai: "2026-12-12T21:50:00+07:00".into(),
            durasi_ms: 1000,
            model: "turbo-q5".into(),
            gpu: true,
            bahasa_kandidat: vec!["id".into()],
            segmen: vec![Segmen { mulai_ms: 0, selesai_ms: 900, pembicara: Some("Saya".into()), teks: "Halo".into(), bahasa: Some("id".into()) }],
            catatan: String::new(),
            berkas: vec!["saya.wav".into()],
            folder: String::new(),
            ..Default::default()
        };
        save(&a, &r).unwrap();
        let l = list(&root);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].segmen[0].teks, "Halo");
        std::fs::remove_dir_all(&root).ok();
    }
}
