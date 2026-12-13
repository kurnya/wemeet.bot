
use std::path::Path;

use anyhow::{anyhow, Context, Result};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState};

use crate::audio::rms_dbfs;
use crate::lang::{self, Detected};
use crate::mix::{self, Speaker};
use crate::vad;
use crate::WHISPER_RATE;

/// Satu potongan teks dengan waktunya.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    pub speaker: Option<Speaker>,
}

/// Hasil satu potongan audio.
#[derive(Debug, Clone)]
pub struct Window {
    pub start_ms: u64,
    pub end_ms: u64,
    pub lang: Option<Detected>,
    pub segments: Vec<Segment>,
    pub detected_here: bool,
    /// Lama memproses jendela ini.
    pub elapsed_ms: u64,
    pub detect_ms: u64,
}

#[derive(Debug, Clone)]
pub struct Options {
    pub candidates: Vec<String>,
    pub window_secs: u32,
    pub threads: usize,
    pub silence_dbfs: f32,
    pub detect_every: u32,
    pub vad: bool,
    pub fallback: bool,
    pub timestamps: bool,
    pub fit_encoder: bool,
    pub beam_size: u32,
    pub prompt_context: bool,
}

impl Options {
    pub fn careful(candidates: Vec<String>, threads: usize) -> Self {
        Self { candidates, threads, beam_size: 5, fallback: true, prompt_context: true, detect_every: 1, ..Default::default() }
    }
}

impl Default for Options {
    fn default() -> Self {
        Self {
            candidates: lang::DEFAULT_CANDIDATES.iter().map(|s| s.to_string()).collect(),
            window_secs: 28,
            threads: default_threads(gpu_aktif()),
            silence_dbfs: -50.0,
            detect_every: 3,
            vad: true,
            fallback: false,
            timestamps: true,
            fit_encoder: true,
            beam_size: 0,
            prompt_context: false,
        }
    }
}

pub const LANG_SWITCH_MIN: f32 = 0.75;

pub const GPU_BUILD: bool = cfg!(feature = "vulkan");

pub fn gpu_aktif() -> bool {
    static ADA: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ADA.get_or_init(|| {
        if !GPU_BUILD {
            return false;
        }
        unsafe {
            (0..whisper_rs_sys::ggml_backend_dev_count()).any(|i| {
                let t = whisper_rs_sys::ggml_backend_dev_type(whisper_rs_sys::ggml_backend_dev_get(i));
                t == whisper_rs_sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_GPU
                    || t == whisper_rs_sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_IGPU
            })
        }
    })
}

pub fn default_threads(gpu: bool) -> usize {
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let cpu = if n >= 8 { (n / 2).clamp(4, 8) } else { n.max(1) };
    if gpu { cpu.min(4) } else { cpu }
}

/// Hasil transkripsi lengkap.
pub struct Transcript {
    pub windows: Vec<Window>,
    /// Detik audio yang berisi suara (setelah VAD).
    pub speech_secs: f32,
    pub total_secs: f32,
}

pub struct Transcriber {
    ctx: WhisperContext,
}

impl Transcriber {
    pub fn load(model: &Path, gpu: bool) -> Result<Self> {
        Self::load_with(model, gpu, true)
    }

    pub fn load_with(model: &Path, gpu: bool, flash_attn: bool) -> Result<Self> {
        whisper_rs::install_logging_hooks();
        let mut p = WhisperContextParameters::default();
        p.use_gpu(gpu);
        p.flash_attn(flash_attn);
        let path = model.to_str().ok_or_else(|| anyhow!("path model tidak valid"))?;
        let ctx = WhisperContext::new_with_params(path, p).with_context(|| format!("tidak bisa memuat model {}", model.display()))?;
        Ok(Self { ctx })
    }

    pub fn system_info() -> &'static str {
        whisper_rs::print_system_info()
    }

    fn detect(state: &mut WhisperState, samples: &[f32], opt: &Options) -> Result<Option<Detected>> {
        state.pcm_to_mel(samples, opt.threads).map_err(|e| anyhow!("mel: {e:?}"))?;
        let (_, probs) = state.lang_detect(0, opt.threads).map_err(|e| anyhow!("deteksi bahasa: {e:?}"))?;
        let cands: Vec<&str> = opt.candidates.iter().map(String::as_str).collect();
        let pairs = probs
            .iter()
            .enumerate()
            .filter_map(|(i, &p)| whisper_rs::get_lang_str(i as i32).map(|code| (code, p)));
        Ok(lang::pick(pairs, &cands))
    }

    pub fn transcribe(&self, samples: &[f32], opt: &Options, mut progress: impl FnMut(&Window, usize, usize)) -> Result<Transcript> {
        let total_secs = samples.len() as f32 / WHISPER_RATE as f32;
        let max_len = (opt.window_secs.clamp(5, 29) * WHISPER_RATE) as usize;
        let speech = opt.vad.then(|| vad::compact(samples, WHISPER_RATE, &vad::VadParams::default()));
        let audio: &[f32] = speech.as_ref().map_or(samples, |s| &s.audio);
        let to_orig = |ms: u64| speech.as_ref().map_or(ms, |s| s.to_original_ms(ms));
        let ranges: Vec<std::ops::Range<usize>> = match &speech {
            Some(s) => s.chunks(max_len as f32 / WHISPER_RATE as f32),
            None => (0..audio.len()).step_by(max_len).map(|i| i..(i + max_len).min(audio.len())).collect(),
        };

        let total = ranges.len().max(1);
        let mut session = self.session(opt.clone())?;
        let mut out = Vec::with_capacity(total);
        for (n, r) in ranges.into_iter().enumerate() {
            let mut w = session.push(&audio[r.clone()], r.start as u64 * 1000 / WHISPER_RATE as u64)?;
            w.start_ms = to_orig(w.start_ms);
            w.end_ms = to_orig(w.end_ms);
            for s in &mut w.segments {
                s.start_ms = to_orig(s.start_ms);
                s.end_ms = to_orig(s.end_ms);
            }
            progress(&w, n + 1, total);
            out.push(w);
        }
        let speech_secs = speech.as_ref().map_or(total_secs, |s| s.speech_secs());
        Ok(Transcript { windows: out, speech_secs, total_secs })
    }

    pub fn session(&self, opt: Options) -> Result<Session<'_>> {
        let state = self.ctx.create_state().map_err(|e| anyhow!("state: {e:?}"))?;
        Ok(Session { state, opt, last: None, since_detect: u32::MAX, prev: None, last_norm: String::new(), _ctx: std::marker::PhantomData })
    }

    pub fn transcribe_tracks(&self, me: &[f32], them: &[f32], opt: &Options, progress: impl FnMut(&Window, usize, usize)) -> Result<Transcript> {
        let mixed = mix::mix(me, them);
        let mut t = self.transcribe(&mixed, opt, progress)?;
        let labeler = mix::Labeler::new(me, them, WHISPER_RATE);
        for w in &mut t.windows {
            for s in &mut w.segments {
                s.speaker = Some(labeler.speaker(s.start_ms, s.end_ms.max(s.start_ms + 300)));
            }
        }
        Ok(t)
    }
}

fn norm_words(text: &str) -> Vec<String> {
    text.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()).collect()
}

pub fn collapse_repeats(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let norm = norm_words(text);
    let mut out: Vec<&str> = Vec::with_capacity(words.len());
    let mut i = 0;
    while i < words.len() {
        let mut collapsed = false;
        for n in 1..=((words.len() - i) / 2).min(80) {
            if norm[i..i + n] != norm[i + n..i + 2 * n] {
                continue;
            }
            let mut k = 2;
            while i + (k + 1) * n <= words.len() && norm[i..i + n] == norm[i + k * n..i + (k + 1) * n] {
                k += 1;
            }
            let keep = if n >= 8 { 1 } else { 2 };
            if k > keep {
                out.extend_from_slice(&words[i..i + keep * n]);
                i += k * n;
                collapsed = true;
                break;
            }
        }
        if !collapsed {
            out.push(words[i]);
            i += 1;
        }
    }
    out.join(" ")
}

fn repeats_previous(prev: &str, cur: &str) -> bool {
    let n = cur.split_whitespace().count();
    !cur.is_empty() && (prev == cur || (n >= 4 && prev.ends_with(cur)))
}

pub fn looks_repetitive(t: &str) -> bool {
    let words: Vec<String> = t.split_whitespace().map(|w| w.to_lowercase()).collect();
    if words.len() < 8 {
        return false;
    }
    let uniq: std::collections::HashSet<&String> = words.iter().collect();
    (uniq.len() as f32) < words.len() as f32 * 0.35
}

/// Lihat `Transcriber::session`.
pub struct Session<'a> {
    state: WhisperState,
    opt: Options,
    last: Option<Detected>,
    since_detect: u32,
    prev: Option<(String, String)>,
    last_norm: String,
    #[allow(dead_code)]
    _ctx: std::marker::PhantomData<&'a WhisperContext>,
}

impl Session<'_> {
    pub fn push(&mut self, chunk: &[f32], offset_ms: u64) -> Result<Window> {
        let opt = &self.opt;
        let t0 = std::time::Instant::now();
        let end_ms = offset_ms + chunk.len() as u64 * 1000 / WHISPER_RATE as u64;
        let mut w = Window { start_ms: offset_ms, end_ms, lang: None, segments: Vec::new(), detected_here: false, elapsed_ms: 0, detect_ms: 0 };

        if chunk.len() >= WHISPER_RATE as usize && rms_dbfs(chunk) > opt.silence_dbfs {
            let lang = if self.last.is_none() || self.since_detect >= opt.detect_every.max(1) {
                self.since_detect = 0;
                w.detected_here = true;
                let td = std::time::Instant::now();
                let mut d = Transcriber::detect(&mut self.state, chunk, opt)?;
                if let (Some(new), Some(old)) = (&d, &self.last) {
                    if new.code != old.code && new.confidence < LANG_SWITCH_MIN {
                        d = Some(old.clone());
                    }
                }
                w.detect_ms = td.elapsed().as_millis() as u64;
                self.last = d.clone();
                d
            } else {
                self.last.clone()
            };
            self.since_detect = self.since_detect.saturating_add(1);
            let code = lang.as_ref().map(|d| d.code.clone());

            let strategy = if opt.beam_size > 1 {
                SamplingStrategy::BeamSearch { beam_size: opt.beam_size as i32, patience: -1.0 }
            } else {
                SamplingStrategy::Greedy { best_of: 1 }
            };
            let mut p = FullParams::new(strategy);
            p.set_n_threads(opt.threads as i32);
            p.set_language(Some(code.as_deref().unwrap_or("auto")));
            p.set_no_context(true);
            let prompt = match (&self.prev, &code) {
                (Some((text, l)), Some(c)) if opt.prompt_context && l == c => Some(text.clone()),
                _ => None,
            };
            if let Some(t) = &prompt {
                p.set_initial_prompt(t);
            }
            if opt.fit_encoder {
                let ctx = (chunk.len().div_ceil(320) + 64).clamp(384, 1500);
                p.set_audio_ctx(ctx as i32);
            }
            if !opt.fallback {
                p.set_temperature_inc(0.0);
            }
            if !opt.timestamps {
                p.set_no_timestamps(true);
                p.set_single_segment(true);
            }
            p.set_suppress_blank(true);
            p.set_print_special(false);
            p.set_print_progress(false);
            p.set_print_realtime(false);
            p.set_print_timestamps(false);

            self.state.full(p, chunk).map_err(|e| anyhow!("transkripsi: {e:?}"))?;
            for seg in self.state.as_iter() {
                let text = seg.to_str_lossy().map(|t| collapse_repeats(t.trim())).unwrap_or_default();
                if text.is_empty() || seg.no_speech_probability() > 0.8 {
                    continue;
                }
                let key = norm_words(&text).join(" ");
                if repeats_previous(&self.last_norm, &key) {
                    continue;
                }
                self.last_norm = key;
                w.segments.push(Segment {
                    start_ms: offset_ms + seg.start_timestamp().max(0) as u64 * 10,
                    end_ms: (offset_ms + seg.end_timestamp().max(0) as u64 * 10).min(end_ms),
                    text,
                    speaker: None,
                });
            }
            if opt.prompt_context {
                let all: String = w.segments.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ");
                let tail: String = all.chars().rev().take(200).collect::<Vec<_>>().into_iter().rev().collect();
                let tail = tail.split_once(' ').map(|(_, r)| r.to_string()).filter(|_| all.chars().count() > 200).unwrap_or(tail);
                self.prev = match &code {
                    Some(c) if !tail.trim().is_empty() && !looks_repetitive(&tail) => Some((tail.trim().to_string(), c.clone())),
                    _ => None,
                };
            }
            w.lang = lang;
        }
        w.elapsed_ms = t0.elapsed().as_millis() as u64;
        Ok(w)
    }
}

#[cfg(test)]
mod clean_tests {
    use super::*;

    #[test]
    fn long_loops_are_trimmed() {
        let t = "They do it in Malaysia where I just came from. ".repeat(9);
        assert_eq!(collapse_repeats(t.trim()), "They do it in Malaysia where I just came from.");
        let t = "Yes. And so sure, American politics can be nasty and disappointing. ".repeat(4);
        assert_eq!(collapse_repeats(t.trim()), "Yes. And so sure, American politics can be nasty and disappointing.");
    }

    #[test]
    fn short_emphasis_keeps_two_copies() {
        assert_eq!(collapse_repeats("From 30 to 17. 17. 17. 17."), "From 30 to 17. 17.");
        assert_eq!(collapse_repeats("You decide. You decide. You decide. You decide."), "You decide. You decide.");
        assert_eq!(collapse_repeats("Yeah, yeah, it is fine."), "Yeah, yeah, it is fine.");
        assert_eq!(collapse_repeats("Bagaimana kabar Anda hari ini"), "Bagaimana kabar Anda hari ini");
    }

    #[test]
    fn duplicate_sentences_across_segments_are_detected() {
        let a = norm_words("It remains to be determined whether this rebalancing will be successful.").join(" ");
        assert!(repeats_previous(&a, &a));
        assert!(repeats_previous(&a, "whether this rebalancing will be successful"));
        assert!(!repeats_previous(&a, "we don't know"));
        assert!(!repeats_previous("", ""));
    }
}
