
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use wemeet_core::codec;
use wemeet_core::live::LiveTranscriber;
use wemeet_core::stt::{Options, Transcriber};
use wemeet_core::{models, WHISPER_RATE};

use crate::recorder::{PROGRESS_FILE, TRANSCRIPT_FILE};
use crate::ringkasan::config_dir;
use crate::storage::{self, Rapat, Segmen};
use crate::{ai, meetings_dir, models_dir, AppState};

const AUDIO_EXT: [&str; 2] = ["wav", "opus"];

fn is_audio(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    AUDIO_EXT.iter().any(|e| l.ends_with(&format!(".{e}")))
}

fn audio_files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| is_audio(n)).collect())
        .unwrap_or_default();
    v.sort();
    v
}

fn compress_dir(dir: &Path) -> Result<(), String> {
    for name in audio_files(dir) {
        if name.to_ascii_lowercase().ends_with(".wav") {
            codec::convert(&dir.join(&name), true).map_err(|e| format!("{name}: {e:#}"))?;
        }
    }
    Ok(())
}

pub fn tidy_after_recording(app: &AppHandle, dir: &Path, r: &mut Rapat) {
    if ai::load(&config_dir(app)).opus() {
        let _ = app.emit("rekam://status", serde_json::json!({ "tahap": "mengompres", "tertinggal": 0.0, "pesan": "Mengompres audio…" }));
        if let Err(e) = compress_dir(dir) {
            let _ = app.emit("rekam://galat", format!("Audio tetap disimpan sebagai WAV: {e}"));
        }
    }
    r.berkas = audio_files(dir);
    let _ = std::fs::remove_file(dir.join(TRANSCRIPT_FILE));
    let _ = std::fs::remove_file(dir.join(PROGRESS_FILE));
    let _ = storage::save(dir, r);
}

// format

#[tauri::command]
pub fn atur_format_rekaman(app: AppHandle, st: State<crate::ringkasan::AiState>, format: String) -> Result<String, String> {
    if format != "opus" && format != "wav" {
        return Err("Format tidak dikenal.".into());
    }
    let _g = st.guard();
    let dir = config_dir(&app);
    let mut s = ai::load(&dir);
    s.format_audio = format.clone();
    ai::save(&dir, &s)?;
    Ok(format)
}

// pemulihan

fn active_dir(app: &AppHandle) -> Option<PathBuf> {
    app.state::<AppState>().rec.lock().unwrap().as_ref().map(|s| s.dir.clone())
}

#[derive(Serialize)]
pub struct Terhenti {
    rapat: Rapat,
    /// Panjang audio yang sempat tersimpan.
    durasi_ms: u64,
    /// Sampai mana transkrip sudah dibuat.
    sampai_ms: u64,
}

fn wav_ms(p: &Path) -> u64 {
    std::fs::metadata(p).map(|m| m.len().saturating_sub(44) / 32).unwrap_or(0)
}

fn read_progress(dir: &Path) -> (Vec<Segmen>, u64) {
    let segs: Vec<Segmen> = std::fs::read_to_string(dir.join(TRANSCRIPT_FILE))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    let until = std::fs::read_to_string(dir.join(PROGRESS_FILE))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v["sampai_ms"].as_u64())
        .unwrap_or_else(|| segs.iter().map(|s| s.selesai_ms).max().unwrap_or(0));
    (segs, until)
}

#[tauri::command]
pub fn rapat_terhenti(app: AppHandle) -> Vec<Terhenti> {
    let active = active_dir(&app);
    storage::list(&meetings_dir(&app))
        .into_iter()
        .filter(|r| r.status.as_deref() == Some("merekam"))
        .filter(|r| Some(PathBuf::from(&r.folder)) != active)
        .map(|r| {
            let dir = PathBuf::from(&r.folder);
            let main = if r.mode == "offline" { dir.join(crate::recorder::ROOM_FILE) } else { dir.join(crate::PLAYBACK_FILE) };
            let (_, sampai_ms) = read_progress(&dir);
            Terhenti { durasi_ms: wav_ms(&main), sampai_ms, rapat: r }
        })
        .collect()
}

#[tauri::command]
pub async fn pulihkan_rapat(app: AppHandle, folder: String) -> Result<Rapat, String> {
    let dir = crate::ringkasan::check_folder(&app, &folder)?;
    if active_dir(&app).is_some_and(|a| a.canonicalize().ok() == Some(dir.clone())) {
        return Err("Rapat ini sedang direkam.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let mut r = storage::load(&dir)?;
        if r.status.as_deref() != Some("merekam") {
            return Err("Rapat ini tidak terhenti.".into());
        }
        let online = r.mode != "offline";
        let say = |sisa: f64, pesan: &str| {
            let _ = app.emit("pulih://status", serde_json::json!({ "folder": folder, "sisa_detik": sisa, "pesan": pesan }));
        };
        say(0.0, "Membaca rekaman…");
        let read = |name: &str| codec::read_any(&dir.join(name)).map_err(|e| format!("{e:#}"));
        let (me, them) = if online {
            (read(crate::recorder::ME_FILE_ONLINE)?, read(crate::recorder::THEM_FILE)?)
        } else {
            (read(crate::recorder::ROOM_FILE)?, Vec::new())
        };
        let n = if online { me.len().min(them.len()) } else { me.len() };
        let (me, them) = (me[..n].to_vec(), if online { them[..n].to_vec() } else { Vec::new() });
        let mix = if online { wemeet_core::mix::mix(&me, &them) } else { me.clone() };
        let (mut segs, until_ms) = read_progress(&dir);
        let rate = WHISPER_RATE as usize;
        let from = (until_ms as usize * rate / 1000).min(mix.len());

        if mix.len().saturating_sub(from) > rate {
            say((mix.len() - from) as f64 / rate as f64, "Memuat model…");
            let gpu = wemeet_core::stt::gpu_aktif();
            let md = models_dir(&app);
            let info = models::by_id(&r.model)
                .filter(|m| md.join(m.file).exists())
                .or_else(|| Some(models::default_for(gpu)).filter(|m| md.join(m.file).exists()))
                .or_else(|| models::MODELS.iter().find(|m| md.join(m.file).exists()))
                .ok_or_else(|| format!("Belum ada model Whisper di {}.", md.display()))?;
            let tr = Transcriber::load(&md.join(info.file), gpu).map_err(|e| format!("{e:#}"))?;
            let langs = if r.bahasa_kandidat.is_empty() { vec!["id".to_string(), "en".to_string()] } else { r.bahasa_kandidat.clone() };
            let session = tr.session(Options::careful(langs, wemeet_core::stt::default_threads(gpu))).map_err(|e| format!("{e:#}"))?;
            let mut live = LiveTranscriber::careful(session, online);
            live.skip_to(from);
            while let Some(job) = live.pick(&mix, &me, &them, 0, true) {
                say((mix.len() - job.range.start) as f64 / rate as f64, "Melanjutkan transkrip…");
                let end = job.range.end;
                let w = live.run(job).map_err(|e| format!("{e:#}"))?;
                let new: Vec<Segmen> = w
                    .segments
                    .into_iter()
                    .map(|s| Segmen { mulai_ms: s.start_ms, selesai_ms: s.end_ms, pembicara: s.speaker.map(|p| p.label().to_string()), teks: s.text, bahasa: w.lang.as_ref().map(|d| d.code.clone()) })
                    .collect();
                crate::recorder::append_progress(&dir, &new, (end * 1000 / rate) as u64);
                segs.extend(new);
            }
        }
        segs.sort_by_key(|s| s.mulai_ms);
        r.segmen = segs;
        r.durasi_ms = (mix.len() * 1000 / rate) as u64;
        r.status = None;
        say(0.0, "Menyimpan rapat…");
        storage::save(&dir, &r).map_err(|e| e.to_string())?;
        tidy_after_recording(&app, &dir, &mut r);
        Ok(r)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_falls_back_to_last_segment() {
        let dir = std::env::temp_dir().join(format!("wemeet-pulih-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let seg = |a, b| Segmen { mulai_ms: a, selesai_ms: b, pembicara: None, teks: "x".into(), bahasa: None };
        crate::recorder::append_progress(&dir, &[seg(0, 4_000), seg(4_000, 9_000)], 12_000);
        let (s, u) = read_progress(&dir);
        assert_eq!((s.len(), u), (2, 12_000));
        std::fs::remove_file(dir.join(PROGRESS_FILE)).unwrap();
        assert_eq!(read_progress(&dir).1, 9_000);
        assert!(is_audio("rekaman.OPUS") && !is_audio("rapat.json"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
