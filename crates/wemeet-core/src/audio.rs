
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use anyhow::{anyhow, bail, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

use crate::WHISPER_RATE;

#[derive(Debug, Clone)]
pub struct DeviceInfo {
    pub name: String,
    pub is_default: bool,
}

fn device_name(d: &cpal::Device) -> String {
    d.description().map(|x| x.name().to_string()).unwrap_or_else(|_| "(tanpa nama)".into())
}

pub fn list_devices() -> Result<(Vec<DeviceInfo>, Vec<DeviceInfo>)> {
    let host = cpal::default_host();
    let def_in = host.default_input_device().map(|d| device_name(&d));
    let def_out = host.default_output_device().map(|d| device_name(&d));
    let ins = host
        .input_devices()
        .context("tidak bisa membaca daftar mikrofon")?
        .map(|d| {
            let name = device_name(&d);
            DeviceInfo { is_default: def_in.as_deref() == Some(name.as_str()), name }
        })
        .collect();
    let outs = host
        .output_devices()
        .context("tidak bisa membaca daftar perangkat keluaran")?
        .map(|d| {
            let name = device_name(&d);
            DeviceInfo { is_default: def_out.as_deref() == Some(name.as_str()), name }
        })
        .collect();
    Ok((ins, outs))
}

fn find(devices: impl Iterator<Item = cpal::Device>, wanted: &str) -> Option<cpal::Device> {
    let w = wanted.to_lowercase();
    devices.into_iter().find(|d| device_name(d).to_lowercase().contains(&w))
}

/// Jalur yang direkam.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Microphone,
    System,
}

struct Raw {
    pending: Vec<f32>,
    written: usize,
}

struct Shared {
    buf: Mutex<Raw>,
    peak: AtomicU32,
}

pub struct Capture {
    pub source: Source,
    pub device: String,
    pub rate: u32,
    pub channels: u16,
    shared: Arc<Shared>,
    stream: cpal::Stream,
}

impl Capture {
    pub fn start(source: Source, device: Option<&str>) -> Result<Self> {
        Self::start_with(source, device, true)
    }

    pub fn start_with(source: Source, device: Option<&str>, fill_gaps: bool) -> Result<Self> {
        let host = cpal::default_host();
        let dev = match (source, device) {
            (Source::Microphone, None) => host.default_input_device(),
            (Source::System, None) => host.default_output_device(),
            (Source::Microphone, Some(n)) => find(host.input_devices()?, n),
            (Source::System, Some(n)) => find(host.output_devices()?, n),
        }
        .ok_or_else(|| match source {
            Source::Microphone => anyhow!("mikrofon tidak ditemukan"),
            Source::System => anyhow!("perangkat keluaran untuk audio sistem tidak ditemukan"),
        })?;

        let config = match source {
            Source::Microphone => dev.default_input_config(),
            Source::System => dev.default_output_config(),
        }
        .with_context(|| format!("tidak bisa membaca format audio {}", device_name(&dev)))?;

        let rate = config.sample_rate();
        let channels = config.channels();
        let shared = Arc::new(Shared { buf: Mutex::new(Raw { pending: Vec::with_capacity(rate as usize * 60), written: 0 }), peak: AtomicU32::new(0) });
        let started = Instant::now();

        let stream = match config.sample_format() {
            SampleFormat::F32 => build::<f32>(&dev, config.into(), shared.clone(), started, fill_gaps),
            SampleFormat::I16 => build::<i16>(&dev, config.into(), shared.clone(), started, fill_gaps),
            SampleFormat::I32 => build::<i32>(&dev, config.into(), shared.clone(), started, fill_gaps),
            SampleFormat::U16 => build::<u16>(&dev, config.into(), shared.clone(), started, fill_gaps),
            SampleFormat::F64 => build::<f64>(&dev, config.into(), shared.clone(), started, fill_gaps),
            f => bail!("format sampel {f} belum didukung"),
        }
        .with_context(|| format!("tidak bisa membuka {}", device_name(&dev)))?;
        stream.play().context("tidak bisa memulai perekaman")?;

        Ok(Self { source, device: device_name(&dev), rate, channels, shared, stream })
    }

    /// Puncak level terbaru, 0..1.
    pub fn level(&self) -> f32 {
        f32::from_bits(self.shared.peak.swap(0, Ordering::Relaxed))
    }

    pub fn drain(&self) -> Vec<f32> {
        std::mem::take(&mut self.shared.buf.lock().unwrap().pending)
    }

    pub fn finish(self) -> Result<Track> {
        drop(self.stream);
        let raw = std::mem::take(&mut self.shared.buf.lock().unwrap().pending);
        let mono = to_mono(&raw, self.channels as usize);
        let samples = resample(&mono, self.rate, WHISPER_RATE)?;
        Ok(Track { source: self.source, device: self.device, source_rate: self.rate, channels: self.channels, samples })
    }
}

fn build<T>(dev: &cpal::Device, config: cpal::StreamConfig, shared: Arc<Shared>, started: Instant, fill_gaps: bool) -> Result<cpal::Stream>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let ch = config.channels as usize;
    let rate = config.sample_rate as f64;
    let stream = dev.build_input_stream(
        config,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            let mut buf = shared.buf.lock().unwrap();
            if fill_gaps {
                let expected = (started.elapsed().as_secs_f64() * rate) as usize * ch;
                let have = buf.written + data.len();
                if expected > have + (rate as usize / 10) * ch {
                    let gap = (expected - have) / ch * ch;
                    let len = buf.pending.len();
                    buf.pending.resize(len + gap, 0.0);
                    buf.written += gap;
                }
            }
            buf.written += data.len();
            let mut peak = 0.0_f32;
            buf.pending.extend(data.iter().map(|&s| {
                let v: f32 = <f32 as FromSample<T>>::from_sample_(s);
                peak = peak.max(v.abs());
                v
            }));
            let prev = f32::from_bits(shared.peak.load(Ordering::Relaxed));
            if peak > prev {
                shared.peak.store(peak.to_bits(), Ordering::Relaxed);
            }
        },
        |e| eprintln!("galat audio: {e}"),
        None,
    )?;
    Ok(stream)
}

/// Hasil rekaman satu jalur: mono 16 kHz.
#[derive(Debug, Clone)]
pub struct Track {
    pub source: Source,
    pub device: String,
    pub source_rate: u32,
    pub channels: u16,
    pub samples: Vec<f32>,
}

impl Track {
    pub fn seconds(&self) -> f32 {
        self.samples.len() as f32 / WHISPER_RATE as f32
    }
    pub fn peak_dbfs(&self) -> f32 {
        to_dbfs(self.samples.iter().fold(0.0_f32, |m, s| m.max(s.abs())))
    }
    pub fn rms_dbfs(&self) -> f32 {
        rms_dbfs(&self.samples)
    }
}

pub fn to_dbfs(v: f32) -> f32 {
    if v <= 1e-6 {
        -120.0
    } else {
        20.0 * v.log10()
    }
}

pub fn rms_dbfs(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return -120.0;
    }
    let ms = samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32;
    to_dbfs(ms.sqrt())
}

pub fn to_mono(interleaved: &[f32], channels: usize) -> Vec<f32> {
    if channels <= 1 {
        return interleaved.to_vec();
    }
    interleaved.chunks_exact(channels).map(|f| f.iter().sum::<f32>() / channels as f32).collect()
}

/// Ubah laju sampel audio mono.
pub fn resample(mono: &[f32], from: u32, to: u32) -> Result<Vec<f32>> {
    if from == to || mono.is_empty() {
        return Ok(mono.to_vec());
    }
    use rubato::audioadapter_buffers::direct::InterleavedSlice;
    use rubato::{Fft, FixedSync, Resampler};
    let mut r = Fft::<f32>::new(from as usize, to as usize, 1024, 1, FixedSync::Both)
        .map_err(|e| anyhow!("resampler: {e}"))?;
    let input = InterleavedSlice::new(mono, 1, mono.len()).map_err(|e| anyhow!("resampler: {e}"))?;
    let out = r.process_all(&input, mono.len(), None).map_err(|e| anyhow!("resampler: {e}"))?;
    Ok(out.take_data())
}

pub struct StreamResampler {
    step: f64,
    pos: f64,
    carry: Vec<f32>,
}

impl StreamResampler {
    pub fn new(from: u32, to: u32) -> Self {
        Self { step: from as f64 / to as f64, pos: 0.0, carry: Vec::new() }
    }

    pub fn process(&mut self, mono: &[f32]) -> Vec<f32> {
        if (self.step - 1.0).abs() < 1e-9 {
            return mono.to_vec();
        }
        self.carry.extend_from_slice(mono);
        let mut out = Vec::with_capacity((self.carry.len() as f64 / self.step) as usize + 1);
        loop {
            let a = self.pos;
            let b = a + self.step;
            if b.ceil() as usize > self.carry.len() {
                break;
            }
            let (i0, i1) = (a.floor() as usize, (b.ceil() as usize).max(a.floor() as usize + 1));
            let sum: f32 = self.carry[i0..i1].iter().sum();
            out.push(sum / (i1 - i0) as f32);
            self.pos = b;
        }
        let used = self.pos.floor() as usize;
        self.carry.drain(..used);
        self.pos -= used as f64;
        out
    }
}

/// Simpan audio mono 16 kHz sebagai WAV 16-bit.
pub fn write_wav(path: &Path, samples: &[f32]) -> Result<()> {
    let spec = hound::WavSpec { channels: 1, sample_rate: WHISPER_RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).with_context(|| format!("tidak bisa menulis {}", path.display()))?;
    for &s in samples {
        w.write_sample((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)?;
    }
    w.finalize()?;
    Ok(())
}

/// Baca WAV apa pun dan ubah ke mono 16 kHz.
pub fn read_wav(path: &Path) -> Result<Vec<f32>> {
    let mut r = hound::WavReader::open(path).with_context(|| format!("tidak bisa membuka {}", path.display()))?;
    let spec = r.spec();
    let raw: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().collect::<Result<_, _>>()?,
        hound::SampleFormat::Int => {
            let max = (1_i64 << (spec.bits_per_sample - 1)) as f32;
            r.samples::<i32>().map(|s| s.map(|v| v as f32 / max)).collect::<Result<_, _>>()?
        }
    };
    let mono = to_mono(&raw, spec.channels as usize);
    resample(&mono, spec.sample_rate, WHISPER_RATE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downmixes_stereo() {
        assert_eq!(to_mono(&[1.0, 0.0, 0.5, 0.5], 2), vec![0.5, 0.5]);
    }

    #[test]
    fn resamples_48k_to_16k_keeping_length_and_tone() {
        let tone: Vec<f32> = (0..48_000).map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin() * 0.5).collect();
        let out = resample(&tone, 48_000, 16_000).unwrap();
        assert!((out.len() as i64 - 16_000).abs() < 50, "panjang {}", out.len());
        let db = rms_dbfs(&out[1000..15_000]);
        assert!((db - rms_dbfs(&tone)).abs() < 0.5, "rms {db}");
    }

    #[test]
    fn stream_resampler_matches_length_and_level_across_blocks() {
        let tone: Vec<f32> = (0..48_000).map(|i| (i as f32 * 300.0 * std::f32::consts::TAU / 48_000.0).sin() * 0.5).collect();
        let mut r = StreamResampler::new(48_000, 16_000);
        let mut out = Vec::new();
        for block in tone.chunks(4_801) {
            out.extend(r.process(block));
        }
        assert!((out.len() as i64 - 16_000).abs() <= 2, "panjang {}", out.len());
        assert!((rms_dbfs(&out[100..15_900]) - rms_dbfs(&tone)).abs() < 0.5);
        let mut r = StreamResampler::new(44_100, 16_000);
        let n: usize = (0..10).map(|_| r.process(&vec![0.1; 4_410]).len()).sum();
        assert!((n as i64 - 16_000).abs() <= 2, "panjang {n}");
    }

    #[test]
    fn wav_roundtrip() {
        let p = std::env::temp_dir().join("wemeet-test.wav");
        let s: Vec<f32> = (0..1600).map(|i| (i as f32 / 100.0).sin() * 0.3).collect();
        write_wav(&p, &s).unwrap();
        let back = read_wav(&p).unwrap();
        assert_eq!(back.len(), s.len());
        assert!((back[123] - s[123]).abs() < 1e-3);
    }
}
