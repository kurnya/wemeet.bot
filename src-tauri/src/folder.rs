
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::ringkasan::{config_dir, AiState};
use crate::{ai, meetings_dir, AppState};

fn plain(p: &Path) -> PathBuf {
    PathBuf::from(p.to_string_lossy().trim_start_matches(r"\\?\").to_string())
}

#[tauri::command]
pub async fn pilih_folder(app: AppHandle) -> Option<String> {
    let start = meetings_dir(&app);
    tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("Pilih folder untuk menyimpan rapat")
            .set_directory(start.parent().unwrap_or(&start))
            .blocking_pick_folder()
            .and_then(|f| f.into_path().ok())
            .map(|p| p.to_string_lossy().into_owned())
    })
    .await
    .ok()
    .flatten()
}

pub fn target_for(chosen: &Path) -> PathBuf {
    let Ok(rd) = std::fs::read_dir(chosen) else { return chosen.to_path_buf() };
    let entries: Vec<_> = rd.filter_map(|e| e.ok()).collect();
    if entries.is_empty() || entries.iter().any(|e| e.path().join("rapat.json").exists()) {
        chosen.to_path_buf()
    } else {
        chosen.join("wemeet.bot Rapat")
    }
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let p = e.path();
        if e.file_type()?.is_dir() {
            copy_dir(&p, &to.join(e.file_name()))?;
        } else {
            std::fs::copy(&p, to.join(e.file_name()))?;
        }
    }
    Ok(())
}

fn free_name(dir: &Path, name: &std::ffi::OsStr) -> PathBuf {
    let mut p = dir.join(name);
    let mut n = 2;
    while p.exists() {
        p = dir.join(format!("{} ({n})", name.to_string_lossy()));
        n += 1;
    }
    p
}

pub fn move_all(from: &Path, to: &Path) -> Result<usize, String> {
    std::fs::create_dir_all(to).map_err(|e| format!("Tidak bisa membuat folder tujuan: {e}"))?;
    let items: Vec<PathBuf> = match std::fs::read_dir(from) {
        Ok(rd) => rd.filter_map(|e| e.ok()).map(|e| e.path()).collect(),
        Err(_) => Vec::new(),
    };
    // (sumber, tujuan, disalin?)
    let mut done: Vec<(PathBuf, PathBuf, bool)> = Vec::new();
    let mut failure = None;
    for src in &items {
        let dst = free_name(to, src.file_name().unwrap_or_default());
        if std::fs::rename(src, &dst).is_ok() {
            done.push((src.clone(), dst, false));
            continue;
        }
        // Antar-drive (atau rename ditolak): salin.
        let r = if src.is_dir() { copy_dir(src, &dst) } else { std::fs::copy(src, &dst).map(|_| ()) };
        match r {
            Ok(()) => done.push((src.clone(), dst, true)),
            Err(e) => {
                let _ = if dst.is_dir() { std::fs::remove_dir_all(&dst) } else { std::fs::remove_file(&dst) };
                failure = Some(format!("Gagal memindahkan {}: {e}", src.file_name().unwrap_or_default().to_string_lossy()));
                break;
            }
        }
    }
    if let Some(msg) = failure {
        for (src, dst, copied) in done.into_iter().rev() {
            if copied {
                let _ = if dst.is_dir() { std::fs::remove_dir_all(&dst) } else { std::fs::remove_file(&dst) };
            } else {
                let _ = std::fs::rename(&dst, &src);
            }
        }
        return Err(format!("{msg}. Semua rapat dikembalikan ke folder lama; tidak ada yang hilang."));
    }
    for (src, _, copied) in &done {
        if *copied {
            let _ = if src.is_dir() { std::fs::remove_dir_all(src) } else { std::fs::remove_file(src) };
        }
    }
    let _ = std::fs::remove_dir(from);
    Ok(done.len())
}

#[derive(Serialize)]
pub struct HasilPindah {
    folder: String,
    dipindah: usize,
}

#[tauri::command]
pub async fn pindah_folder_rapat(app: AppHandle, rec: State<'_, AppState>, tujuan: String) -> Result<HasilPindah, String> {
    if std::env::var("WEMEET_RAPAT").is_ok() {
        return Err("Folder rapat sedang diatur lewat variabel WEMEET_RAPAT. Hapus variabel itu dulu.".into());
    }
    if rec.rec.lock().unwrap().is_some() {
        return Err("Akhiri rekaman yang sedang berjalan dulu.".into());
    }
    let chosen = PathBuf::from(tujuan.trim());
    if !chosen.is_absolute() {
        return Err("Pilih folder lengkap, misalnya D:\\Rapat.".into());
    }
    let old = meetings_dir(&app);
    let target = target_for(&chosen);
    std::fs::create_dir_all(&target).map_err(|e| format!("Tidak bisa membuat folder {}: {e}", target.display()))?;
    let (old_c, new_c) = (old.canonicalize().unwrap_or(old.clone()), target.canonicalize().map_err(|e| e.to_string())?);
    if old_c == new_c {
        return Err("Itu folder yang sedang dipakai.".into());
    }
    if new_c.starts_with(&old_c) {
        return Err("Folder baru tidak boleh berada di dalam folder rapat yang sekarang.".into());
    }
    let app2 = app.clone();
    let (target, moved) = tauri::async_runtime::spawn_blocking(move || -> Result<(PathBuf, usize), String> {
        let moved = if old.exists() { move_all(&old, &plain(&new_c))? } else { 0 };
        let st = app2.state::<AiState>();
        let _g = st.guard();
        let dir = config_dir(&app2);
        let mut s = ai::load(&dir);
        s.folder_rapat = Some(plain(&new_c).to_string_lossy().into_owned());
        ai::save(&dir, &s)?;
        Ok((plain(&new_c), moved))
    })
    .await
    .map_err(|e| e.to_string())??;
    let _ = app.asset_protocol_scope().allow_directory(&target, true);
    Ok(HasilPindah { folder: target.to_string_lossy().into_owned(), dipindah: moved })
}

#[tauri::command]
pub async fn simpan_pdf(app: AppHandle, nama: String, data: Vec<u8>) -> Result<Option<String>, String> {
    if data.len() < 8 || &data[..5] != b"%PDF-" {
        return Err("Isi PDF tidak valid.".into());
    }
    let name: String = nama.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) || c.is_control() { ' ' } else { c }).collect();
    let name = if name.to_lowercase().ends_with(".pdf") { name } else { format!("{name}.pdf") };
    let start = app.path().download_dir().or_else(|_| app.path().document_dir()).ok();
    tauri::async_runtime::spawn_blocking(move || {
        let mut d = app.dialog().file().set_title("Simpan PDF").set_file_name(&name).add_filter("PDF", &["pdf"]);
        if let Some(s) = start {
            d = d.set_directory(s);
        }
        let Some(path) = d.blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
        let path = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) { path } else { path.with_extension("pdf") };
        std::fs::write(&path, &data).map_err(|e| format!("Tidak bisa menyimpan {}: {e}", path.display()))?;
        Ok(Some(path.to_string_lossy().into_owned()))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
pub struct Ukuran {
    audio_mb: f64,
    teks_mb: f64,
}

fn walk(dir: &Path, audio: &mut u64, text: &mut u64) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.filter_map(|e| e.ok()) {
        let p = e.path();
        let Ok(md) = e.metadata() else { continue };
        if md.is_dir() {
            walk(&p, audio, text);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("wav") || x.eq_ignore_ascii_case("opus")) {
            *audio += md.len();
        } else {
            *text += md.len();
        }
    }
}

/// Pemakaian disk folder rapat.
#[tauri::command]
pub async fn ukuran_penyimpanan(app: AppHandle) -> Ukuran {
    let dir = meetings_dir(&app);
    tauri::async_runtime::spawn_blocking(move || {
        let (mut a, mut t) = (0, 0);
        walk(&dir, &mut a, &mut t);
        Ukuran { audio_mb: a as f64 / 1_048_576.0, teks_mb: t as f64 / 1_048_576.0 }
    })
    .await
    .unwrap_or(Ukuran { audio_mb: 0.0, teks_mb: 0.0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("wemeet-folder-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn moves_meetings_and_renames_clashes() {
        let (a, b) = (tmp("a"), tmp("b"));
        for n in ["R1", "R2"] {
            std::fs::create_dir_all(a.join(n)).unwrap();
            std::fs::write(a.join(n).join("rapat.json"), "{}").unwrap();
        }
        std::fs::create_dir_all(b.join("R1")).unwrap();
        std::fs::write(b.join("R1").join("rapat.json"), "lama").unwrap();
        assert_eq!(target_for(&b), b);
        assert_eq!(move_all(&a, &b).unwrap(), 2);
        assert!(!a.exists());
        assert_eq!(std::fs::read_to_string(b.join("R1").join("rapat.json")).unwrap(), "lama");
        assert!(b.join("R1 (2)").join("rapat.json").exists() && b.join("R2").exists());
        let _ = std::fs::remove_dir_all(b);
    }

    #[test]
    fn busy_folder_gets_subfolder() {
        let c = tmp("c");
        std::fs::create_dir_all(&c).unwrap();
        std::fs::write(c.join("lain.txt"), "x").unwrap();
        assert_eq!(target_for(&c), c.join("wemeet.bot Rapat"));
        let _ = std::fs::remove_dir_all(c);
    }
}
