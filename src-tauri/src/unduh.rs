use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_dialog::DialogExt;
use wemeet_core::models;

use crate::ringkasan::{config_dir, AiState};
use crate::{ai, models_dir};

#[derive(Default)]
pub struct Unduhan {
    aktif: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl Unduhan {
    pub fn ids(&self) -> Vec<String> {
        self.aktif.lock().unwrap().keys().cloned().collect()
    }
}

#[derive(Serialize, Clone)]
struct Kabar {
    id: String,
    status: &'static str,
    selesai: u64,
    total: u64,
    pesan: Option<String>,
}

#[derive(Debug, PartialEq)]
pub enum Hasil {
    Selesai,
    Dibatalkan,
}

fn part_path(dest: &Path) -> PathBuf {
    let mut name = dest.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    dest.with_file_name(name)
}

pub fn download(
    url: &str,
    dest: &Path,
    min_bytes: u64,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64, u64),
) -> Result<Hasil, String> {
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Tidak bisa membuat folder model: {e}"))?;
    }
    let part = part_path(dest);
    let have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(7200))
        .user_agent("wemeet.bot/0.1")
        .build()
        .map_err(|e| e.to_string())?;
    let mut req = client.get(url);
    if have > 0 {
        req = req.header("Range", format!("bytes={have}-"));
    }
    let mut resp = req.send().map_err(|e| format!("Tidak bisa terhubung: {e}"))?;
    let status = resp.status();
    let (mut done, mut file) = if status.as_u16() == 206 {
        let f = OpenOptions::new().append(true).open(&part).map_err(|e| e.to_string())?;
        (have, f)
    } else if status.is_success() {
        (0, File::create(&part).map_err(|e| e.to_string())?)
    } else if status.as_u16() == 416 {
        let _ = std::fs::remove_file(&part);
        return Err("Unduhan sebelumnya tidak cocok. Coba unduh lagi.".into());
    } else {
        return Err(format!("Server menjawab {status}."));
    };
    let total = resp.content_length().map(|n| n + done).unwrap_or(0);
    let mut buf = vec![0u8; 64 * 1024];
    let mut last = Instant::now();
    progress(done, total);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Ok(Hasil::Dibatalkan);
        }
        let n = resp.read(&mut buf).map_err(|e| format!("Unduhan terputus: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| format!("Tidak bisa menulis berkas: {e}"))?;
        done += n as u64;
        if last.elapsed() >= Duration::from_millis(250) {
            progress(done, total);
            last = Instant::now();
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);
    if total > 0 && done != total {
        return Err("Unduhan terputus sebelum selesai. Coba lagi untuk melanjutkan.".into());
    }
    if done < min_bytes {
        let _ = std::fs::remove_file(&part);
        return Err("Berkas yang diterima terlalu kecil, bukan model yang benar.".into());
    }
    std::fs::rename(&part, dest).map_err(|e| format!("Tidak bisa menyimpan model: {e}"))?;
    progress(done, done);
    Ok(Hasil::Selesai)
}

#[tauri::command]
pub fn unduh_model(app: AppHandle, state: State<Unduhan>, id: String) -> Result<(), String> {
    let info = models::by_id(&id).ok_or("Model tidak dikenal.")?;
    let dest = models_dir(&app).join(info.file);
    if dest.exists() {
        let _ = app.emit("model://unduh", Kabar { id, status: "selesai", selesai: 0, total: 0, pesan: None });
        return Ok(());
    }
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut aktif = state.aktif.lock().unwrap();
        if aktif.contains_key(&id) {
            return Err("Model ini sedang diunduh.".into());
        }
        aktif.insert(id.clone(), cancel.clone());
    }
    let min = info.size_mb as u64 * 1_000_000 * 8 / 10;
    let url = info.url();
    std::thread::spawn(move || {
        let kabar = |status: &'static str, selesai: u64, total: u64, pesan: Option<String>| {
            let _ = app.emit("model://unduh", Kabar { id: id.clone(), status, selesai, total, pesan });
        };
        let hasil = download(&url, &dest, min, &cancel, |d, t| kabar("jalan", d, t, None));
        let st = tauri::Manager::state::<Unduhan>(&app);
        st.aktif.lock().unwrap().remove(&id);
        match hasil {
            Ok(Hasil::Selesai) => kabar("selesai", 0, 0, None),
            Ok(Hasil::Dibatalkan) => kabar("batal", 0, 0, None),
            Err(e) => kabar("galat", 0, 0, Some(e)),
        }
    });
    Ok(())
}

#[tauri::command]
pub fn batal_unduh(state: State<Unduhan>, id: String) {
    if let Some(flag) = state.aktif.lock().unwrap().get(&id) {
        flag.store(true, Ordering::Relaxed);
    }
}

#[tauri::command]
pub async fn pilih_folder_model(app: AppHandle) -> Option<String> {
    let start = models_dir(&app);
    tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("Pilih folder untuk model Whisper")
            .set_directory(&start)
            .blocking_pick_folder()
            .and_then(|f| f.into_path().ok())
            .map(|p| p.to_string_lossy().into_owned())
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command]
pub fn atur_folder_model(app: AppHandle, ai_state: State<AiState>, unduh: State<Unduhan>, folder: String) -> Result<String, String> {
    if std::env::var("WEMEET_MODELS").is_ok() {
        return Err("Folder model sedang diatur lewat variabel WEMEET_MODELS. Hapus variabel itu dulu.".into());
    }
    if !unduh.ids().is_empty() {
        return Err("Tunggu unduhan selesai atau batalkan dulu.".into());
    }
    let path = PathBuf::from(folder.trim());
    if path.as_os_str().is_empty() {
        return Err("Folder belum dipilih.".into());
    }
    std::fs::create_dir_all(&path).map_err(|e| format!("Tidak bisa membuat folder: {e}"))?;
    let probe = path.join(".tulis-uji");
    std::fs::write(&probe, b"").map_err(|e| format!("Folder tidak bisa ditulis: {e}"))?;
    let _ = std::fs::remove_file(&probe);
    let _g = ai_state.guard();
    let dir = config_dir(&app);
    let mut s = ai::load(&dir);
    s.folder_model = Some(path.to_string_lossy().into_owned());
    ai::save(&dir, &s)?;
    Ok(path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    fn serve(body: Vec<u8>, requests: usize) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/model.bin", l.local_addr().unwrap());
        let h = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for _ in 0..requests {
                let (mut s, _) = l.accept().unwrap();
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut range = None;
                let mut line = String::new();
                loop {
                    line.clear();
                    r.read_line(&mut line).unwrap();
                    if line.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = line.to_lowercase().strip_prefix("range: bytes=") {
                        range = v.trim().trim_end_matches('-').parse::<usize>().ok();
                    }
                }
                seen.push(range.map(|n| format!("range {n}")).unwrap_or_else(|| "penuh".into()));
                let (code, slice) = match range {
                    Some(n) => ("206 Partial Content", &body[n..]),
                    None => ("200 OK", &body[..]),
                };
                let head = format!("HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", slice.len());
                s.write_all(head.as_bytes()).unwrap();
                s.write_all(slice).unwrap();
            }
            seen
        });
        (url, h)
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wemeet-unduh-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn downloads_and_renames() {
        let body: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let (url, h) = serve(body.clone(), 1);
        let dir = tmp("penuh");
        let dest = dir.join("m.bin");
        let mut last = (0, 0);
        let r = download(&url, &dest, 1000, &AtomicBool::new(false), |d, t| last = (d, t)).unwrap();
        assert_eq!(r, Hasil::Selesai);
        assert_eq!(std::fs::read(&dest).unwrap(), body);
        assert!(!part_path(&dest).exists());
        assert_eq!(last, (300_000, 300_000));
        assert_eq!(h.join().unwrap(), vec!["penuh"]);
    }

    #[test]
    fn resumes_from_partial_file() {
        let body: Vec<u8> = (0..200_000u32).map(|i| (i % 253) as u8).collect();
        let (url, h) = serve(body.clone(), 1);
        let dir = tmp("lanjut");
        let dest = dir.join("m.bin");
        std::fs::write(part_path(&dest), &body[..120_000]).unwrap();
        let r = download(&url, &dest, 1000, &AtomicBool::new(false), |_, _| {}).unwrap();
        assert_eq!(r, Hasil::Selesai);
        assert_eq!(std::fs::read(&dest).unwrap(), body);
        assert_eq!(h.join().unwrap(), vec!["range 120000"]);
    }

    #[test]
    fn cancel_keeps_the_partial_file() {
        let body = vec![7u8; 500_000];
        let (url, h) = serve(body, 1);
        let dir = tmp("batal");
        let dest = dir.join("m.bin");
        let r = download(&url, &dest, 1000, &AtomicBool::new(true), |_, _| {}).unwrap();
        assert_eq!(r, Hasil::Dibatalkan);
        assert!(!dest.exists());
        let _ = h.join();
    }

    #[test]
    fn rejects_a_file_that_is_too_small() {
        let (url, h) = serve(vec![1u8; 100], 1);
        let dir = tmp("kecil");
        let dest = dir.join("m.bin");
        let e = download(&url, &dest, 10_000, &AtomicBool::new(false), |_, _| {}).unwrap_err();
        assert!(e.contains("terlalu kecil"));
        assert!(!dest.exists() && !part_path(&dest).exists());
        h.join().unwrap();
    }
}
