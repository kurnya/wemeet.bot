
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use wemeet_core::audio::{self, Capture, Source, Track};
use wemeet_core::lang::{display_name, parse_candidates};
use wemeet_core::models;
use wemeet_core::stt::{Options, Transcriber, Window};
use wemeet_core::summarize::{build_prompt, Line, MeetingKind, PromptInput, Sections};

#[derive(Parser)]
#[command(name = "wemeet-probe", version, about = "Uji kelayakan wemeet.bot: rekam rapat dan ukur Whisper di komputer ini")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Clone, Copy, ValueEnum, PartialEq)]
enum Mode {
    Online,
    /// Rapat di satu ruangan: satu mikrofon.
    TatapMuka,
}

#[derive(clap::Args)]
struct RecordArgs {
    /// Lama merekam, dalam detik.
    #[arg(long, default_value_t = 60)]
    detik: u64,
    #[arg(long, value_enum, default_value_t = Mode::Online)]
    mode: Mode,
    #[arg(long)]
    mikrofon: Option<String>,
    #[arg(long)]
    keluaran: Option<String>,
    /// Folder hasil rekaman.
    #[arg(long, default_value = "rekaman")]
    folder: PathBuf,
}

#[derive(clap::Args)]
struct SttArgs {
    #[arg(long)]
    model: Option<String>,
    #[arg(long)]
    tanpa_vad: bool,
    #[arg(long)]
    fallback: bool,
    #[arg(long)]
    tanpa_timestamp: bool,
    #[arg(long)]
    terpisah: bool,
    #[arg(long, default_value = "id,en")]
    bahasa: String,
    /// Jumlah thread CPU. Kosong: otomatis.
    #[arg(long)]
    thread: Option<usize>,
    #[arg(long, default_value_t = 28)]
    jendela: u32,
    #[arg(long, default_value_t = 3)]
    deteksi_tiap: u32,
    #[arg(long, hide = true)]
    gpu: bool,
    #[arg(long)]
    encoder_penuh: bool,
    #[arg(long)]
    teliti: bool,
    #[arg(long)]
    cpu: bool,
}

impl SttArgs {
    fn model_choice(&self) -> String {
        self.model.clone().unwrap_or_else(|| models::default_for(self.use_gpu()).id.to_string())
    }
    fn use_gpu(&self) -> bool {
        wemeet_core::stt::GPU_BUILD && !self.cpu
    }
    fn options(&self) -> Options {
        let mut o = Options {
            candidates: parse_candidates(&self.bahasa),
            window_secs: self.jendela,
            detect_every: self.deteksi_tiap,
            vad: !self.tanpa_vad,
            fallback: self.fallback,
            timestamps: !self.tanpa_timestamp,
            fit_encoder: !self.encoder_penuh,
            threads: wemeet_core::stt::default_threads(self.use_gpu()),
            ..Default::default()
        };
        if self.teliti {
            o = Options { vad: o.vad, timestamps: o.timestamps, fit_encoder: o.fit_encoder, window_secs: o.window_secs, ..Options::careful(o.candidates, o.threads) };
        }
        if let Some(t) = self.thread {
            o.threads = t.max(1);
        }
        o
    }
}

#[derive(Subcommand)]
enum Cmd {
    Perangkat,
    Model,
    Rekam(RecordArgs),
    /// Transkripsi berkas WAV dan ukur kecepatannya.
    Transkrip {
        #[command(flatten)]
        stt: SttArgs,
        #[arg(required = true)]
        audio: Vec<PathBuf>,
    },
    Bandingkan {
        #[command(flatten)]
        stt: SttArgs,
        audio: PathBuf,
    },
    Langsung {
        #[command(flatten)]
        stt: SttArgs,
        #[arg(required = true)]
        audio: Vec<PathBuf>,
        #[arg(long, default_value_t = 1.0)]
        kecepatan: f32,
    },
    Uji {
        #[command(flatten)]
        rec: RecordArgs,
        #[command(flatten)]
        stt: SttArgs,
    },
}

fn main() {
    if let Err(e) = run() {
        eprintln!("\nGagal: {e:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    match Cli::parse().cmd {
        Cmd::Perangkat => devices(),
        Cmd::Model => list_models(),
        Cmd::Rekam(a) => record(&a).map(|_| ()),
        Cmd::Transkrip { stt, audio } => {
            let mode = if audio.len() >= 2 { Mode::Online } else { Mode::TatapMuka };
            transcribe(&stt, &audio, mode)
        }
        Cmd::Bandingkan { stt, audio } => compare(&stt, &audio),
        Cmd::Langsung { stt, audio, kecepatan } => simulate_live(&stt, &audio, kecepatan),
        Cmd::Uji { rec, stt } => {
            check_model(&stt.model_choice())?;
            let files = record(&rec)?;
            println!();
            transcribe(&stt, &files, rec.mode)
        }
    }
}

fn devices() -> Result<()> {
    let (ins, outs) = audio::list_devices()?;
    println!("Mikrofon:");
    for d in ins {
        println!("  {} {}", if d.is_default { "*" } else { " " }, d.name);
    }
    println!("\nPerangkat keluaran (sumber audio sistem):");
    for d in outs {
        println!("  {} {}", if d.is_default { "*" } else { " " }, d.name);
    }
    println!("\n* = bawaan Windows. Pakai --mikrofon atau --keluaran dengan sebagian namanya untuk memilih yang lain.");
    Ok(())
}

fn meter(v: f32) -> String {
    let db = audio::to_dbfs(v).max(-60.0);
    let n = ((db + 60.0) / 60.0 * 20.0).round() as usize;
    format!("{:<20} {:>4.0} dB", "#".repeat(n), db)
}

fn record(a: &RecordArgs) -> Result<Vec<PathBuf>> {
    std::fs::create_dir_all(&a.folder).with_context(|| format!("tidak bisa membuat folder {}", a.folder.display()))?;
    let mic = Capture::start(Source::Microphone, a.mikrofon.as_deref())?;
    let sys = if a.mode == Mode::Online { Some(Capture::start(Source::System, a.keluaran.as_deref())?) } else { None };

    println!("Mikrofon     : {} ({} Hz, {} kanal)", mic.device, mic.rate, mic.channels);
    if let Some(s) = &sys {
        println!("Audio sistem : {} ({} Hz, {} kanal, loopback)", s.device, s.rate, s.channels);
    }
    println!(
        "\nMerekam {} detik. {}",
        a.detik,
        if sys.is_some() { "Bicaralah, dan putar audio rapat (atau video apa saja) di komputer ini." } else { "Bicaralah seperti di rapat biasa." }
    );

    let start = Instant::now();
    let end = start + Duration::from_secs(a.detik);
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(250));
        let t = start.elapsed().as_secs();
        let line = match &sys {
            Some(s) => format!("\r{t:>4} dtk  Saya {}  Mereka {}", meter(mic.level()), meter(s.level())),
            None => format!("\r{t:>4} dtk  Ruangan {}", meter(mic.level())),
        };
        print!("{line}");
        let _ = std::io::stdout().flush();
    }
    println!();

    let mut files = Vec::new();
    let mut save = |t: Track, name: &str| -> Result<()> {
        let p = a.folder.join(name);
        audio::write_wav(&p, &t.samples)?;
        let warn = if t.peak_dbfs() < -45.0 { "  <- hampir hening, periksa perangkatnya" } else { "" };
        println!("Tersimpan {}: {:.1} dtk, puncak {:.0} dB, rata-rata {:.0} dB{warn}", p.display(), t.seconds(), t.peak_dbfs(), t.rms_dbfs());
        files.push(p);
        Ok(())
    };
    save(mic.finish()?, if a.mode == Mode::Online { "saya.wav" } else { "ruangan.wav" })?;
    if let Some(s) = sys {
        save(s.finish()?, "mereka.wav")?;
    }
    Ok(files)
}

const MODEL_DIR: &str = "models";

fn list_models() -> Result<()> {
    println!("Pilihan model Whisper (semua multibahasa). Pakai dengan --model <nama>.\n");
    for m in models::MODELS {
        let have = Path::new(MODEL_DIR).join(m.file).exists();
        println!(
            "  {:<10} {:<26} {:>5} MB  {}{}{}",
            m.id,
            m.label,
            m.size_mb,
            m.note,
            if m.recommended { "  [disarankan]" } else { "" },
            if have { "  [sudah diunduh]" } else { "" }
        );
    }
    println!("\nVarian \"ringkas\" (q5) lebih kecil, hemat RAM, dan biasanya lebih cepat di CPU.");
    println!("Unduh, misalnya:\n  curl.exe -L --fail -o {MODEL_DIR}\\{} {}", models::MODELS[2].file, models::MODELS[2].url());
    Ok(())
}

fn check_model(choice: &str) -> Result<PathBuf> {
    let (path, info) = models::resolve(choice, Path::new(MODEL_DIR));
    if !path.exists() {
        let how = match info {
            Some(m) => format!("Unduh dengan:\n  curl.exe -L --fail -o {} {}", path.display(), m.url()),
            None => "Lihat pilihan dengan: wemeet-probe model".to_string(),
        };
        bail!("model {} tidak ditemukan.\n{how}", path.display());
    }
    Ok(path)
}

fn compare(a: &SttArgs, file: &Path) -> Result<()> {
    let model = check_model(&a.model_choice())?;
    let samples = audio::read_wav(file)?;
    let secs = samples.len() as f32 / wemeet_core::WHISPER_RATE as f32;
    let base = a.options();
    let gpu = a.use_gpu();
    println!(
        "Model {} · {} · {} thread · {:.0} dtk audio\nwhisper.cpp: {}\n",
        model.display(),
        if gpu { "GPU" } else { "CPU" },
        base.threads,
        secs,
        Transcriber::system_info().trim()
    );
    let variants: Vec<(&str, Options)> = vec![
        ("1  bawaan: per ucapan, encoder pas", Options { vad: true, timestamps: true, fit_encoder: true, ..base.clone() }),
        ("2  seperti 1, deteksi bahasa setiap potongan", Options { vad: true, timestamps: true, fit_encoder: true, detect_every: 1, ..base.clone() }),
        ("3  seperti 1, encoder penuh 30 dtk", Options { vad: true, timestamps: true, fit_encoder: false, ..base.clone() }),
        ("4  lama: jendela rata, deteksi tiap jendela", Options { vad: false, timestamps: true, fit_encoder: false, detect_every: 1, window_secs: 30, ..base.clone() }),
    ];
    let tr = Transcriber::load(&model, gpu)?;
    let mut rows = Vec::new();
    for (name, opt) in variants {
        print!("{name} ... ");
        let _ = std::io::stdout().flush();
        let t = Instant::now();
        let r = tr.transcribe(&samples, &opt, |_, _, _| {})?;
        let took = t.elapsed();
        let detect: u64 = r.windows.iter().map(|w| w.detect_ms).sum();
        let text: String = r.windows.iter().flat_map(|w| w.segments.iter().map(|s| s.text.as_str())).collect::<Vec<_>>().join(" ");
        println!("{:.1} dtk ({} potongan, deteksi bahasa {:.1} dtk)", took.as_secs_f32(), r.windows.len(), detect as f32 / 1000.0);
        println!("   {}\n", text.chars().take(260).collect::<String>());
        rows.push((name, took.as_secs_f32()));
    }
    println!("Ringkasan untuk {secs:.0} dtk audio (faktor = waktu proses / durasi rekaman):");
    for (name, t) in rows {
        println!("  {:<46} {:>6.1} dtk  faktor {:.2}", name, t, t / secs.max(0.1));
    }
    Ok(())
}

fn simulate_live(a: &SttArgs, files: &[PathBuf], speed: f32) -> Result<()> {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    let model = check_model(&a.model_choice())?;
    let me = audio::read_wav(&files[0])?;
    let online = files.len() >= 2;
    let them = if online { audio::read_wav(&files[1])? } else { Vec::new() };
    let n = if online { me.len().max(them.len()) } else { me.len() };
    let rate = wemeet_core::WHISPER_RATE as usize;
    let opt = a.options();
    let gpu = a.use_gpu();
    print!("Memuat model {} ... ", model.display());
    let _ = std::io::stdout().flush();
    let tr = Transcriber::load(&model, gpu)?;
    println!("siap. {} · {} thread · {}.", if gpu { "GPU" } else { "CPU" }, opt.threads, if online { "rapat online, jalur digabung" } else { "satu jalur" });
    println!("Memutar {:.0} dtk audio dengan kecepatan {speed}x. Tiap kalimat ditampilkan saat selesai ditranskripsi.\n", n as f32 / rate as f32);

    let bufs = Arc::new(Mutex::new((Vec::<f32>::new(), Vec::<f32>::new(), Vec::<f32>::new())));
    let fed = Arc::new(AtomicUsize::new(0));
    let done = Arc::new(AtomicBool::new(false));
    let feeder = {
        let (bufs, fed, done) = (bufs.clone(), fed.clone(), done.clone());
        let (me, them) = (me.clone(), them.clone());
        std::thread::spawn(move || {
            let step = rate / 10;
            let mut i = 0;
            while i < n {
                std::thread::sleep(Duration::from_secs_f32(0.1 / speed.max(0.1)));
                let j = (i + step).min(n);
                let mut b = bufs.lock().unwrap();
                for k in i..j {
                    let x = me.get(k).copied().unwrap_or(0.0);
                    let y = them.get(k).copied().unwrap_or(0.0);
                    b.0.push((x + y).clamp(-1.0, 1.0));
                    b.1.push(x);
                    b.2.push(y);
                }
                i = j;
                fed.store(i, Ordering::Relaxed);
            }
            done.store(true, Ordering::Relaxed);
        })
    };

    let session = tr.session(opt)?;
    let mut live = if a.teliti { wemeet_core::live::LiveTranscriber::careful(session, online) } else { wemeet_core::live::LiveTranscriber::new(session, online) };
    let mut lags: Vec<f32> = Vec::new();
    let started = Instant::now();
    loop {
        let flush = done.load(Ordering::Relaxed);
        let job = {
            let b = bufs.lock().unwrap();
            live.pick(&b.0, &b.1, &b.2, 0, flush)
        };
        let Some(job) = job else {
            if flush {
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
            continue;
        };
        let w = live.run(job)?;
        let now_audio_ms = (fed.load(Ordering::Relaxed) * 1000 / rate) as u64;
        for s in &w.segments {
            let lag = now_audio_ms.saturating_sub(s.end_ms) as f32 / 1000.0;
            lags.push(lag);
            let who = s.speaker.map(|p| format!("{}: ", p.label())).unwrap_or_default();
            let lang = w.lang.as_ref().map(|d| display_name(&d.code)).unwrap_or("?");
            println!("[{}] {who}{}   ({lang}, muncul {:.1} dtk setelah diucapkan)", clock(s.start_ms), s.text, lag);
        }
    }
    let _ = feeder.join();
    let total = started.elapsed().as_secs_f32();
    let audio_secs = n as f32 / rate as f32;
    println!();
    if lags.is_empty() {
        println!("Tidak ada kalimat yang terdeteksi.");
    } else {
        let avg = lags.iter().sum::<f32>() / lags.len() as f32;
        let max = lags.iter().cloned().fold(0.0_f32, f32::max);
        println!("Kalimat muncul rata-rata {avg:.1} dtk setelah diucapkan (paling lama {max:.1} dtk).");
    }
    println!("Selesai {:.1} dtk setelah rekaman berakhir; seluruh simulasi {total:.0} dtk untuk {audio_secs:.0} dtk audio.", (total - audio_secs / speed).max(0.0));
    Ok(())
}

fn ram_mb() -> String {
    memory_stats::memory_stats().map(|m| format!("{:.0} MB", m.physical_mem as f64 / 1_048_576.0)).unwrap_or_else(|| "?".into())
}

fn clock(ms: u64) -> String {
    format!("{:02}:{:02}", ms / 60_000, ms / 1000 % 60)
}

fn transcribe(a: &SttArgs, files: &[PathBuf], mode: Mode) -> Result<()> {
    let model = check_model(&a.model_choice())?;
    let opt = a.options();

    print!("Memuat model {} ... ", model.display());
    let _ = std::io::stdout().flush();
    let t0 = Instant::now();
    let tr = Transcriber::load(&model, a.use_gpu())?;
    println!("{:.1} dtk, RAM proses {}", t0.elapsed().as_secs_f32(), ram_mb());
    let cand: Vec<&str> = opt.candidates.iter().map(|c| display_name(c)).collect();
    println!("Bahasa kandidat: {}. {} · {} thread. Deteksi bahasa tiap {} potongan.", cand.join(", "), if a.use_gpu() { "GPU" } else { "CPU" }, opt.threads, opt.detect_every.max(1));
    println!("whisper.cpp: {}\n", Transcriber::system_info().trim());

    let mut lines: Vec<Line> = Vec::new();
    let mut audio_secs = 0.0_f32;
    let mut work = Duration::ZERO;

    let show = |w: &Window, n: usize, total: usize| {
        let lang = match &w.lang {
            Some(d) if w.detected_here => format!("{} {:.0}%", display_name(&d.code), d.confidence * 100.0),
            Some(d) => format!("{} (dari potongan sebelumnya)", display_name(&d.code)),
            None => "hening, dilewati".into(),
        };
        let secs = (w.end_ms - w.start_ms) as f32 / 1000.0;
        let took = w.elapsed_ms as f32 / 1000.0;
        let det = if w.detect_ms > 0 { format!(" (deteksi bahasa {:.1} dtk)", w.detect_ms as f32 / 1000.0) } else { String::new() };
        println!("  [{}-{}] potongan {n}/{total}: {lang} · diproses {took:.1} dtk untuk {secs:.0} dtk audio{det}", clock(w.start_ms), clock(w.end_ms));
        for s in &w.segments {
            let who = s.speaker.map(|sp| format!("{}: ", sp.label())).unwrap_or_default();
            println!("     {}  {who}{}", clock(s.start_ms), s.text);
        }
    };
    let mut push = |result: wemeet_core::stt::Transcript, fixed: Option<&str>| {
        if !a.tanpa_vad {
            println!("  Bagian bersuara: {:.0} dari {:.0} dtk; sisanya hening dan dilewati.", result.speech_secs, result.total_secs);
        }
        for w in result.windows {
            for s in w.segments {
                let speaker = s.speaker.map(|sp| sp.label().to_string()).or_else(|| fixed.map(str::to_string));
                lines.push(Line { start_ms: s.start_ms, speaker, text: s.text, lang: w.lang.as_ref().map(|d| d.code.clone()) });
            }
        }
        println!();
    };

    if mode == Mode::Online && files.len() >= 2 && !a.terpisah {
        let me = audio::read_wav(&files[0])?;
        let them = audio::read_wav(&files[1])?;
        audio_secs = me.len().max(them.len()) as f32 / wemeet_core::WHISPER_RATE as f32;
        println!("== {} + {} ({:.0} dtk), digabung", files[0].display(), files[1].display(), audio_secs);
        let t = Instant::now();
        let result = tr.transcribe_tracks(&me, &them, &opt, show)?;
        work += t.elapsed();
        push(result, None);
    } else {
        for (i, f) in files.iter().enumerate() {
            let samples = audio::read_wav(f)?;
            let secs = samples.len() as f32 / wemeet_core::WHISPER_RATE as f32;
            audio_secs = audio_secs.max(secs);
            let speaker = match (mode, i) {
                (Mode::Online, 0) => Some("Saya"),
                (Mode::Online, _) => Some("Mereka"),
                (Mode::TatapMuka, _) => None,
            };
            println!("== {} ({:.0} dtk){}", f.display(), secs, speaker.map(|s| format!(", jalur {s}")).unwrap_or_default());
            let t = Instant::now();
            let result = tr.transcribe(&samples, &opt, show)?;
            work += t.elapsed();
            push(result, speaker);
        }
    }

    lines.sort_by_key(|l| l.start_ms);
    let out_dir = files[0].parent().unwrap_or(Path::new("."));
    let txt = out_dir.join("transkrip.txt");
    let body: String = lines
        .iter()
        .map(|l| format!("[{}]{} {}\n", clock(l.start_ms), l.speaker.as_ref().map(|s| format!(" {s}:")).unwrap_or_default(), l.text))
        .collect();
    std::fs::write(&txt, &body)?;

    let kind = if mode == Mode::Online { MeetingKind::Online } else { MeetingKind::InPerson };
    let p = build_prompt(&PromptInput { title: "Uji kelayakan wemeet.bot", purpose: wemeet_core::summarize::Purpose::Rapat, kind, lines: &lines, notes: None, sections: Sections::default() });
    let prompt_path = out_dir.join("perintah-ringkasan.txt");
    std::fs::write(&prompt_path, format!("=== SISTEM ===\n{}\n\n=== PESAN ===\n{}", p.system, p.user))?;

    let rtf = work.as_secs_f32() / audio_secs.max(0.1);
    println!("Hasil");
    println!("  Durasi rapat   : {:.0} dtk ({} jalur)", audio_secs, files.len());
    println!("  Waktu proses   : {:.1} dtk", work.as_secs_f32());
    println!("  Faktor waktu   : {rtf:.2} (waktu proses semua jalur / durasi rapat)");
    println!("  RAM proses     : {}", ram_mb());
    println!("  Transkrip      : {}", txt.display());
    println!("  Perintah AI    : {}", prompt_path.display());
    println!();
    let verdict = if rtf < 0.5 {
        "Cukup cepat untuk transkrip langsung saat rapat berjalan."
    } else if rtf < 1.0 {
        "Bisa untuk transkrip langsung, tetapi akan tertinggal beberapa detik. Pertimbangkan model satu tingkat lebih kecil."
    } else {
        "Lebih lambat dari waktu nyata. Pakai model lebih kecil (small), aktifkan GPU (--features vulkan), atau Groq Whisper."
    };
    println!("Kesimpulan: {verdict}");
    Ok(())
}
