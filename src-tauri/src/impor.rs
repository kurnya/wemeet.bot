
use std::path::{Path, PathBuf};

use tauri::{AppHandle, Emitter};
use tauri_plugin_dialog::DialogExt;
use wemeet_core::live::LiveTranscriber;
use wemeet_core::stt::{Options, Transcriber};
use wemeet_core::{audio, codec, models, WHISPER_RATE};

use crate::storage::{self, Rapat, Segmen};
use crate::{meetings_dir, models_dir, pemulihan};

const EXT: [&str; 11] = ["wav", "mp3", "m4a", "aac", "flac", "ogg", "opus", "mp4", "mkv", "webm", "mov"];

#[tauri::command]
pub async fn pilih_audio(app: AppHandle) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("Pilih rekaman audio atau video")
            .add_filter("Audio dan video", &EXT)
            .blocking_pick_file()
            .and_then(|f| f.into_path().ok())
            .map(|p| p.to_string_lossy().into_owned())
    })
    .await
    .ok()
    .flatten()
}

fn supported(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| EXT.contains(&e.to_ascii_lowercase().as_str()))
}

fn stem(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "Rekaman impor".into())
}

#[tauri::command]
pub async fn impor_audio(app: AppHandle, path: String, judul: Option<String>, tujuan: Option<String>, model: Option<String>) -> Result<Rapat, String> {
    let src = PathBuf::from(&path);
    if !src.is_file() {
        return Err("Berkas tidak ditemukan.".into());
    }
    if !supported(&src) {
        return Err("Jenis berkas ini belum didukung. Pakai WAV, MP3, M4A, AAC, FLAC, OGG, MP4, MKV, atau WebM.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let say = |sisa: f64, pesan: &str| {
            let _ = app.emit("impor://status", serde_json::json!({ "sisa_detik": sisa, "pesan": pesan }));
        };
        say(0.0, "Membaca berkas…");
        let mix = codec::decode_file(&src).map_err(|e| format!("{e:#}"))?;
        let rate = WHISPER_RATE as usize;
        if mix.len() < rate {
            return Err("Suara di berkas ini terlalu pendek.".into());
        }

        let gpu = wemeet_core::stt::gpu_aktif();
        let md = models_dir(&app);
        let info = model.as_deref().and_then(models::by_id)
            .filter(|m| md.join(m.file).exists())
            .or_else(|| Some(models::default_for(gpu)).filter(|m| md.join(m.file).exists()))
            .or_else(|| models::MODELS.iter().find(|m| md.join(m.file).exists()))
            .ok_or_else(|| {
                let m = models::default_for(gpu);
                format!("Belum ada model Whisper di {}. Unduh {} ({} MB) dari {} ke folder itu.", md.display(), m.file, m.size_mb, m.url())
            })?;

        let now = chrono::Local::now();
        let purpose = tujuan.as_deref().map(storage::clean_purpose).unwrap_or_else(|| "umum".into());
        let title = judul.map(|j| j.trim().to_string()).filter(|j| !j.is_empty()).unwrap_or_else(|| stem(&src));
        let langs = vec!["id".to_string(), "en".to_string()];
        let dir = storage::new_meeting_dir(&meetings_dir(&app), &now.format("%Y-%m-%d %H%M").to_string(), &title).map_err(|e| format!("Tidak bisa membuat folder rapat: {e}"))?;
        let cleanup = |e: String| {
            let _ = std::fs::remove_dir_all(&dir);
            e
        };
        let mut r = Rapat {
            id: dir.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
            judul: title,
            mode: "offline".into(),
            mulai: now.to_rfc3339(),
            model: info.id.to_string(),
            gpu,
            bahasa_kandidat: langs.clone(),
            folder: dir.to_string_lossy().into_owned(),
            tujuan: purpose,
            catatan: format!("Diimpor dari {}", src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
            ..Default::default()
        };
        audio::write_wav(&dir.join(crate::recorder::ROOM_FILE), &mix).map_err(|e| cleanup(format!("Tidak bisa menyimpan audio: {e:#}")))?;

        say(mix.len() as f64 / rate as f64, "Memuat model…");
        let tr = Transcriber::load(&md.join(info.file), gpu).map_err(|e| cleanup(format!("{e:#}")))?;
        let session = tr.session(Options::careful(langs, wemeet_core::stt::default_threads(gpu))).map_err(|e| cleanup(format!("{e:#}")))?;
        let mut live = LiveTranscriber::careful(session, false);
        let none: Vec<f32> = Vec::new();
        let mut segs: Vec<Segmen> = Vec::new();
        while let Some(job) = live.pick(&mix, &mix, &none, 0, true) {
            say((mix.len() - job.range.start) as f64 / rate as f64, "Mentranskripsi…");
            let w = live.run(job).map_err(|e| cleanup(format!("{e:#}")))?;
            segs.extend(w.segments.into_iter().map(|s| Segmen { mulai_ms: s.start_ms, selesai_ms: s.end_ms, pembicara: None, teks: s.text, bahasa: w.lang.as_ref().map(|d| d.code.clone()) }));
        }
        segs.sort_by_key(|s| s.mulai_ms);
        r.segmen = segs;
        r.durasi_ms = (mix.len() * 1000 / rate) as u64;
        say(0.0, "Menyimpan…");
        storage::save(&dir, &r).map_err(|e| cleanup(format!("Tidak bisa menyimpan rapat: {e}")))?;
        pemulihan::tidy_after_recording(&app, &dir, &mut r);
        Ok(r)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_supported_files_and_titles() {
        assert!(supported(Path::new("C:/a/Kuliah 1.MP3")) && supported(Path::new("x.mp4")));
        assert!(!supported(Path::new("catatan.txt")) && !supported(Path::new("tanpa-ekstensi")));
        assert_eq!(stem(Path::new("D:/v/Kuliah Kotkin.m4a")), "Kuliah Kotkin");
    }
}
