
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use wemeet_core::audio::{self, Capture, Source, StreamResampler};
use wemeet_core::live::LiveTranscriber;
use wemeet_core::stt::{Options, Transcriber};
use wemeet_core::WHISPER_RATE;

use crate::storage::Segmen;

pub struct StartParams {
    pub dir: PathBuf,
    pub online: bool,
    pub model_path: PathBuf,
    pub gpu: bool,
    pub mic: Option<String>,
    pub output: Option<String>,
    pub languages: Vec<String>,
    pub careful: bool,
    pub mic_off: bool,
}

#[derive(Default)]
struct Buffers {
    base: usize,
    me: Vec<f32>,
    them: Vec<f32>,
    mix: Vec<f32>,
    written: [usize; 3],
}

struct Tracks {
    me: hound::WavWriter<std::io::BufWriter<std::fs::File>>,
    them: Option<hound::WavWriter<std::io::BufWriter<std::fs::File>>>,
    mix: Option<hound::WavWriter<std::io::BufWriter<std::fs::File>>>,
    last_flush: Instant,
}

pub const ME_FILE_ONLINE: &str = "saya.wav";
pub const THEM_FILE: &str = "mereka.wav";
pub const ROOM_FILE: &str = "ruangan.wav";

impl Tracks {
    fn create(dir: &Path, online: bool) -> Result<Self, String> {
        let spec = hound::WavSpec { channels: 1, sample_rate: WHISPER_RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let open = |name: &str| hound::WavWriter::create(dir.join(name), spec).map_err(|e| format!("Tidak bisa menulis {name}: {e}"));
        Ok(if online {
            Self { me: open(ME_FILE_ONLINE)?, them: Some(open(THEM_FILE)?), mix: Some(open(crate::PLAYBACK_FILE)?), last_flush: Instant::now() }
        } else {
            Self { me: open(ROOM_FILE)?, them: None, mix: None, last_flush: Instant::now() }
        })
    }

    fn write(w: &mut hound::WavWriter<std::io::BufWriter<std::fs::File>>, x: &[f32]) -> Result<(), String> {
        for &s in x {
            w.write_sample((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).map_err(|e| format!("Gagal menulis audio: {e}"))?;
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<(), String> {
        let f = |w: &mut hound::WavWriter<_>| w.flush().map_err(|e| format!("Gagal menulis audio: {e}"));
        f(&mut self.me)?;
        if let Some(w) = &mut self.them {
            f(w)?;
        }
        if let Some(w) = &mut self.mix {
            f(w)?;
        }
        self.last_flush = Instant::now();
        Ok(())
    }

    fn finish(self) -> Result<Vec<String>, String> {
        let fin = |w: hound::WavWriter<_>| w.finalize().map_err(|e| format!("Gagal menutup berkas audio: {e}"));
        let online = self.them.is_some();
        fin(self.me)?;
        if let Some(w) = self.them {
            fin(w)?;
        }
        if let Some(w) = self.mix {
            fin(w)?;
        }
        Ok(if online { vec![ME_FILE_ONLINE.into(), THEM_FILE.into(), crate::PLAYBACK_FILE.into()] } else { vec![ROOM_FILE.into()] })
    }
}

struct Ctrl {
    paused: AtomicBool,
    stop: AtomicBool,
    audio_done: AtomicBool,
    /// Durasi rekaman aktif (tanpa jeda), ms.
    active_ms: AtomicU64,
    mic_off: AtomicBool,
    mic_gaps: Mutex<Vec<[u64; 2]>>,
}

pub type Finished = (Vec<Segmen>, u64, Vec<String>, Vec<[u64; 2]>);

pub struct Session {
    pub dir: PathBuf,
    online: bool,
    ctrl: Arc<Ctrl>,
    audio: Option<JoinHandle<Result<Tracks, String>>>,
    asr: Option<JoinHandle<Result<Vec<Segmen>, String>>>,
}

#[derive(Clone, Serialize)]
struct Level {
    saya: f32,
    mereka: f32,
    detik: f64,
    dijeda: bool,
}

#[derive(Clone, Serialize)]
struct Status {
    tahap: &'static str,
    tertinggal: f64,
    pesan: String,
}

fn emit_error(app: &AppHandle, msg: impl Into<String>) {
    let _ = app.emit("rekam://galat", msg.into());
}

impl Session {
    pub fn start(app: AppHandle, p: StartParams) -> Result<Self, String> {
        let online = p.online;
        let ctrl = Arc::new(Ctrl {
            paused: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            audio_done: AtomicBool::new(false),
            active_ms: AtomicU64::new(0),
            mic_off: AtomicBool::new(online && p.mic_off),
            mic_gaps: Mutex::new(if online && p.mic_off { vec![[0, 0]] } else { Vec::new() }),
        });
        let bufs = Arc::new(Mutex::new(Buffers::default()));

        let tracks = Tracks::create(&p.dir, p.online)?;
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
        let audio = {
            let (app, ctrl, bufs) = (app.clone(), ctrl.clone(), bufs.clone());
            let (online, mic, out) = (p.online, p.mic.clone(), p.output.clone());
            std::thread::spawn(move || audio_loop(app, ctrl, bufs, online, mic, out, tracks, ready_tx))
        };
        match ready_rx.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                let _ = audio.join();
                return Err(e);
            }
            Err(_) => return Err("perangkat audio tidak merespons".into()),
        }

        let asr = {
            let (app, ctrl, bufs) = (app.clone(), ctrl.clone(), bufs.clone());
            let (online, model, gpu, langs, careful, dir) = (p.online, p.model_path.clone(), p.gpu, p.languages.clone(), p.careful, p.dir.clone());
            std::thread::spawn(move || {
                let r = asr_loop(&app, &ctrl, &bufs, online, &model, gpu, langs, careful, &dir);
                if let Err(e) = &r {
                    emit_error(&app, format!("Transkripsi berhenti: {e}"));
                }
                r
            })
        };

        Ok(Self { dir: p.dir, online, ctrl, audio: Some(audio), asr: Some(asr) })
    }

    pub fn online(&self) -> bool {
        self.online
    }

    pub fn set_paused(&self, paused: bool) {
        self.ctrl.paused.store(paused, Ordering::Relaxed);
    }

    pub fn set_mic_off(&self, off: bool, online: bool) -> bool {
        if !online {
            return false;
        }
        if self.ctrl.mic_off.swap(off, Ordering::Relaxed) != off {
            let now = self.ctrl.active_ms.load(Ordering::Relaxed);
            let mut gaps = self.ctrl.mic_gaps.lock().unwrap();
            if off {
                gaps.push([now, 0]);
            } else if let Some(g) = gaps.last_mut() {
                g[1] = now.max(g[0]);
            }
        }
        true
    }

    pub fn finish(mut self) -> Result<Finished, String> {
        self.ctrl.stop.store(true, Ordering::Relaxed);
        let tracks = match self.audio.take() {
            Some(h) => Some(h.join().map_err(|_| "thread audio gagal".to_string())??),
            None => None,
        };
        let files = match tracks {
            Some(t) => t.finish()?,
            None => Vec::new(),
        };
        self.ctrl.audio_done.store(true, Ordering::Relaxed);
        let segs = match self.asr.take() {
            Some(h) => h.join().map_err(|_| "thread transkripsi gagal".to_string())?.unwrap_or_default(),
            None => Vec::new(),
        };
        let dur = self.ctrl.active_ms.load(Ordering::Relaxed);
        let mut gaps = self.ctrl.mic_gaps.lock().unwrap().clone();
        if let Some(g) = gaps.last_mut() {
            if g[1] == 0 {
                g[1] = dur;
            }
        }
        Ok((segs, dur, files, gaps))
    }
}

#[allow(clippy::too_many_arguments)]
fn audio_loop(
    app: AppHandle,
    ctrl: Arc<Ctrl>,
    bufs: Arc<Mutex<Buffers>>,
    online: bool,
    mic_name: Option<String>,
    out_name: Option<String>,
    mut tracks: Tracks,
    ready: std::sync::mpsc::Sender<Result<(), String>>,
) -> Result<Tracks, String> {
    let mic = match Capture::start_with(Source::Microphone, mic_name.as_deref(), false) {
        Ok(c) => c,
        Err(e) => {
            let _ = ready.send(Err(format!("Mikrofon: {e:#}")));
            return Ok(tracks);
        }
    };
    let sys = if online {
        match Capture::start_with(Source::System, out_name.as_deref(), false) {
            Ok(c) => Some(c),
            Err(e) => {
                let _ = ready.send(Err(format!("Audio sistem: {e:#}")));
                return Ok(tracks);
            }
        }
    } else {
        None
    };
    let _ = ready.send(Ok(()));

    let mut r_me = StreamResampler::new(mic.rate, WHISPER_RATE);
    let mut r_them = sys.as_ref().map(|s| StreamResampler::new(s.rate, WHISPER_RATE));
    let mut last = Instant::now();
    let mut active = 0.0_f64;

    while !ctrl.stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(100));
        let now = Instant::now();
        let dt = (now - last).as_secs_f64();
        last = now;
        let raw_me = mic.drain();
        let raw_them = sys.as_ref().map(|s| s.drain());
        let paused = ctrl.paused.load(Ordering::Relaxed);
        if paused {
            let _ = app.emit("rekam://level", Level { saya: 0.0, mereka: 0.0, detik: active, dijeda: true });
            continue;
        }
        active += dt;
        ctrl.active_ms.store((active * 1000.0) as u64, Ordering::Relaxed);

        let mut me = r_me.process(&audio::to_mono(&raw_me, mic.channels as usize));
        let mic_off = online && ctrl.mic_off.load(Ordering::Relaxed);
        if mic_off {
            me.iter_mut().for_each(|x| *x = 0.0);
        }
        let them = match (&sys, raw_them, r_them.as_mut()) {
            (Some(s), Some(raw), Some(r)) => r.process(&audio::to_mono(&raw, s.channels as usize)),
            _ => Vec::new(),
        };
        {
            let mut guard = bufs.lock().unwrap();
            let b = &mut *guard;
            b.me.extend_from_slice(&me);
            b.them.extend_from_slice(&them);
            let expected = (active * WHISPER_RATE as f64) as usize;
            let slack = WHISPER_RATE as usize * 3 / 10;
            let target = expected.saturating_sub(WHISPER_RATE as usize / 10).saturating_sub(b.base);
            if b.base + b.me.len() + slack < expected {
                b.me.resize(target.max(b.me.len()), 0.0);
            }
            if online && b.base + b.them.len() + slack < expected {
                b.them.resize(target.max(b.them.len()), 0.0);
            }
            let ready_len = if online { b.me.len().min(b.them.len()) } else { b.me.len() };
            let have = b.mix.len();
            if ready_len > have {
                let add: Vec<f32> = if online {
                    (have..ready_len).map(|i| (b.me[i] + b.them[i]).clamp(-1.0, 1.0)).collect()
                } else {
                    b.me[have..ready_len].to_vec()
                };
                b.mix.extend(add);
            }
            let upto = b.base + b.mix.len();
            let base = b.base;
            if online {
                for (k, src) in [(0usize, &b.me), (1, &b.them), (2, &b.mix)] {
                    let from = b.written[k].max(base) - base;
                    let to = upto - base;
                    if to > from {
                        let w = match k { 0 => &mut tracks.me, 1 => tracks.them.as_mut().unwrap(), _ => tracks.mix.as_mut().unwrap() };
                        Tracks::write(w, &src[from..to.min(src.len())])?;
                    }
                }
                b.written = [upto; 3];
            } else {
                let from = b.written[0].max(base) - base;
                if upto - base > from {
                    Tracks::write(&mut tracks.me, &b.mix[from..])?;
                }
                b.written[0] = upto;
            }
        }
        if tracks.last_flush.elapsed() >= Duration::from_secs(2) {
            tracks.flush()?;
        }
        let them_level = sys.as_ref().map_or(0.0, |s| s.level());
        let _ = app.emit("rekam://level", Level { saya: if mic_off { 0.0 } else { mic.level() }, mereka: them_level, detik: active, dijeda: false });
    }
    tracks.flush()?;
    Ok(tracks)
}

pub fn append_progress(dir: &Path, segs: &[Segmen], until_ms: u64) {
    use std::io::Write;
    if !segs.is_empty() {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(TRANSCRIPT_FILE)) {
            for s in segs {
                if let Ok(line) = serde_json::to_string(s) {
                    let _ = writeln!(f, "{line}");
                }
            }
        }
    }
    let _ = std::fs::write(dir.join(PROGRESS_FILE), serde_json::json!({ "sampai_ms": until_ms }).to_string());
}

pub const TRANSCRIPT_FILE: &str = "transkrip.jsonl";
pub const PROGRESS_FILE: &str = "progres.json";

#[allow(clippy::too_many_arguments)]
fn asr_loop(app: &AppHandle, ctrl: &Ctrl, bufs: &Mutex<Buffers>, online: bool, model: &Path, gpu: bool, langs: Vec<String>, careful: bool, dir: &Path) -> Result<Vec<Segmen>, String> {
    let status = |tahap, tertinggal, pesan: String| {
        let _ = app.emit("rekam://status", Status { tahap, tertinggal, pesan });
    };
    status("memuat-model", 0.0, format!("Memuat {}", model.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default()));
    let tr = Transcriber::load(model, gpu).map_err(|e| format!("{e:#}"))?;
    let threads = wemeet_core::stt::default_threads(gpu);
    let opt = if careful { Options::careful(langs, threads) } else { Options { candidates: langs, threads, ..Default::default() } };
    let session = tr.session(opt).map_err(|e| format!("{e:#}"))?;
    status("siap", 0.0, String::new());

    let mut live = if careful { LiveTranscriber::careful(session, online) } else { LiveTranscriber::new(session, online) };
    let mut out = Vec::new();
    let rate = WHISPER_RATE as usize;
    loop {
        let flush = ctrl.audio_done.load(Ordering::Relaxed);
        let picked = {
            let mut b = bufs.lock().unwrap();
            let p = live.pick(&b.mix, &b.me, &b.them, b.base, flush).map(|j| (j, b.base + b.mix.len()));
            let keep_from = live.cursor().saturating_sub(150 * rate).min(b.written.iter().copied().min().unwrap_or(0));
            if keep_from > b.base + 30 * rate {
                let n = keep_from - b.base;
                let cut = |v: &mut Vec<f32>| {
                    let k = n.min(v.len());
                    v.drain(..k);
                };
                cut(&mut b.me);
                cut(&mut b.them);
                cut(&mut b.mix);
                b.base = keep_from;
            }
            p
        };
        let Some((job, total)) = picked else {
            if flush {
                break;
            }
            std::thread::sleep(Duration::from_millis(300));
            continue;
        };
        let end = job.range.end;
        let tahap = if ctrl.audio_done.load(Ordering::Relaxed) { "menyelesaikan" } else { "memproses" };
        status(tahap, (total - job.range.start) as f64 / rate as f64, String::new());
        let w = live.run(job).map_err(|e| format!("{e:#}"))?;
        let mut new = Vec::new();
        for s in w.segments {
            let item = Segmen { mulai_ms: s.start_ms, selesai_ms: s.end_ms, pembicara: s.speaker.map(|p| p.label().to_string()), teks: s.text, bahasa: w.lang.as_ref().map(|d| d.code.clone()) };
            let _ = app.emit("rekam://segmen", item.clone());
            new.push(item);
        }
        append_progress(dir, &new, end as u64 * 1000 / rate as u64);
        out.extend(new);
        let lag = { let b = bufs.lock().unwrap(); (b.base + b.mix.len()).saturating_sub(end) as f64 / rate as f64 };
        status("siap", lag, String::new());
    }
    status("selesai", 0.0, String::new());
    Ok(out)
}
