
use std::fs::File;
use std::io::{BufReader, BufWriter, Write};
use std::path::Path;

use anyhow::{anyhow, bail, Context, Result};
use ogg::{PacketReader, PacketWriteEndInfo, PacketWriter};
use opus::{Application, Bitrate, Channels, Decoder, Encoder};

use crate::audio;
use crate::WHISPER_RATE;

pub const BITRATE: i32 = 32_000;
const FRAME: usize = (WHISPER_RATE / 50) as usize;
const SERIAL: u32 = 0x7765_6d74;
const VENDOR: &str = "wemeet.bot";

/// Kodekan audio mono 16 kHz ke berkas Ogg Opus.
pub fn write_opus(path: &Path, samples: &[f32], bitrate: i32) -> Result<()> {
    let file = File::create(path).with_context(|| format!("tidak bisa menulis {}", path.display()))?;
    let mut w = PacketWriter::new(BufWriter::new(file));
    let mut enc = Encoder::new(WHISPER_RATE, Channels::Mono, Application::Voip).map_err(|e| anyhow!("opus: {e}"))?;
    enc.set_bitrate(Bitrate::Bits(bitrate)).map_err(|e| anyhow!("opus: {e}"))?;
    let lookahead = enc.get_lookahead().map_err(|e| anyhow!("opus: {e}"))?.max(0) as u64;
    let pre_skip = lookahead * 3;

    let mut head = Vec::with_capacity(19);
    head.extend_from_slice(b"OpusHead");
    head.push(1);
    head.push(1);
    head.extend_from_slice(&(pre_skip as u16).to_le_bytes());
    head.extend_from_slice(&WHISPER_RATE.to_le_bytes());
    head.extend_from_slice(&0i16.to_le_bytes());
    head.push(0);
    w.write_packet(head, SERIAL, PacketWriteEndInfo::EndPage, 0)?;

    let mut tags = Vec::new();
    tags.extend_from_slice(b"OpusTags");
    tags.extend_from_slice(&(VENDOR.len() as u32).to_le_bytes());
    tags.extend_from_slice(VENDOR.as_bytes());
    tags.extend_from_slice(&0u32.to_le_bytes());
    w.write_packet(tags, SERIAL, PacketWriteEndInfo::EndPage, 0)?;

    let total = samples.len() as u64;
    let mut padded = samples.to_vec();
    padded.resize(samples.len() + lookahead as usize + FRAME, 0.0);
    let frames = padded.len() / FRAME;
    let end_granule = pre_skip + total * 3;
    let mut buf = vec![0u8; 4000];
    for i in 0..frames {
        let n = enc.encode_float(&padded[i * FRAME..(i + 1) * FRAME], &mut buf).map_err(|e| anyhow!("opus: {e}"))?;
        let last = i + 1 == frames;
        let granule = if last { end_granule } else { ((i as u64 + 1) * FRAME as u64 * 3).min(end_granule) };
        // Satu halaman kira-kira tiap detik (50 paket).
        let info = if last { PacketWriteEndInfo::EndStream } else if (i + 1) % 50 == 0 { PacketWriteEndInfo::EndPage } else { PacketWriteEndInfo::NormalPacket };
        w.write_packet(buf[..n].to_vec(), SERIAL, info, granule)?;
    }
    w.inner_mut().flush()?;
    Ok(())
}

pub fn read_opus(path: &Path) -> Result<Vec<f32>> {
    let file = File::open(path).with_context(|| format!("tidak bisa membuka {}", path.display()))?;
    let mut r = PacketReader::new(BufReader::new(file));
    let head = r.read_packet()?.ok_or_else(|| anyhow!("{} kosong", path.display()))?;
    if head.data.len() < 19 || &head.data[..8] != b"OpusHead" {
        bail!("{} bukan berkas Opus", path.display());
    }
    let channels = head.data[9] as usize;
    let pre_skip = u16::from_le_bytes([head.data[10], head.data[11]]) as usize;
    let _tags = r.read_packet()?;
    let ch = if channels >= 2 { Channels::Stereo } else { Channels::Mono };
    let mut dec = Decoder::new(WHISPER_RATE, ch).map_err(|e| anyhow!("opus: {e}"))?;
    let mut out: Vec<f32> = Vec::new();
    let mut frame = vec![0f32; 5760 * channels.max(1)];
    let mut last_granule = 0u64;
    while let Some(p) = r.read_packet()? {
        let n = dec.decode_float(&p.data, &mut frame, false).map_err(|e| anyhow!("opus: {e}"))?;
        if channels >= 2 {
            out.extend(frame[..n * 2].chunks(2).map(|c| (c[0] + c[1]) * 0.5));
        } else {
            out.extend_from_slice(&frame[..n]);
        }
        last_granule = p.absgp_page();
    }
    let skip = (pre_skip / 3).min(out.len());
    out.drain(..skip);
    if last_granule > pre_skip as u64 {
        let total = ((last_granule - pre_skip as u64) / 3) as usize;
        out.truncate(total);
    }
    Ok(out)
}

pub fn read_any(path: &Path) -> Result<Vec<f32>> {
    match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("opus") | Some("ogg") => read_opus(path),
        _ => audio::read_wav(path),
    }
}

pub fn decode_file(path: &Path) -> Result<Vec<f32>> {
    use anyhow::Context;
    use symphonia::core::audio::sample::Sample;
    use symphonia::core::codecs::audio::AudioDecoderOptions;
    use symphonia::core::errors::Error;
    use symphonia::core::formats::probe::Hint;
    use symphonia::core::formats::{FormatOptions, TrackType};
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;

    let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    if ext.as_deref() == Some("opus") {
        return read_opus(path);
    }
    let file = std::fs::File::open(path).with_context(|| format!("Tidak bisa membuka {}", path.display()))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(e) = ext.as_deref() {
        hint.with_extension(e);
    }
    let mut format = symphonia::default::get_probe()
        .probe(&hint, mss, FormatOptions::default(), MetadataOptions::default())
        .map_err(|_| anyhow::anyhow!("Format berkas ini tidak dikenali atau tidak didukung."))?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| anyhow::anyhow!("Berkas ini tidak punya jalur suara."))?;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|c| c.audio())
        .ok_or_else(|| anyhow::anyhow!("Jalur suara berkas ini tidak bisa dibaca."))?;
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(|_| anyhow::anyhow!("Jenis audio di berkas ini belum didukung."))?;
    let track_id = track.id;

    let mut mono: Vec<f32> = Vec::new();
    let mut rate = 0u32;
    let mut buf: Vec<f32> = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(Error::ResetRequired) => break,
            Err(_) if !mono.is_empty() => break,
            Err(e) => return Err(anyhow::anyhow!("Gagal membaca berkas: {e}")),
        };
        if packet.track_id != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(audio) => {
                rate = audio.spec().rate();
                let ch = audio.spec().channels().count().max(1);
                buf.resize(audio.samples_interleaved(), f32::MID);
                audio.copy_to_slice_interleaved(&mut buf);
                mono.extend(audio::to_mono(&buf, ch));
            }
            Err(Error::DecodeError(_)) => {}
            Err(_) => break,
        }
    }
    if mono.is_empty() || rate == 0 {
        anyhow::bail!("Tidak ada suara yang bisa dibaca dari berkas ini.");
    }
    if rate == crate::WHISPER_RATE {
        Ok(mono)
    } else {
        audio::resample(&mono, rate, crate::WHISPER_RATE)
    }
}

pub fn convert(path: &Path, to_opus: bool) -> Result<String> {
    let samples = read_any(path)?;
    let target = path.with_extension(if to_opus { "opus" } else { "wav" });
    let tmp = target.with_extension(if to_opus { "opus.tmp" } else { "wav.tmp" });
    if to_opus {
        write_opus(&tmp, &samples, BITRATE)?;
    } else {
        audio::write_wav(&tmp, &samples)?;
    }
    std::fs::rename(&tmp, &target).with_context(|| format!("tidak bisa mengganti nama {}", tmp.display()))?;
    if target != path {
        std::fs::remove_file(path).with_context(|| format!("tidak bisa menghapus {}", path.display()))?;
    }
    Ok(target.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    #[test]
    fn decode_file_reads_stereo_wav_at_other_rate() {
        let p = std::env::temp_dir().join(format!("wemeet-dec-{}.wav", std::process::id()));
        let spec = hound::WavSpec { channels: 2, sample_rate: 44_100, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&p, spec).unwrap();
        for i in 0..44_100 {
            let v = ((i as f32 / 44_100.0 * 440.0 * std::f32::consts::TAU).sin() * 12_000.0) as i16;
            w.write_sample(v).unwrap();
            w.write_sample(v).unwrap();
        }
        w.finalize().unwrap();
        let out = decode_file(&p).unwrap();
        let _ = std::fs::remove_file(&p);
        assert!((out.len() as i64 - 16_000).abs() < 400, "len {}", out.len());
        assert!(out.iter().any(|x| x.abs() > 0.2));
        assert!(decode_file(Path::new("tidak-ada.mp3")).is_err());
    }

    use super::*;

    fn speechish(secs: f32) -> Vec<f32> {
        (0..(secs * 16_000.0) as usize)
            .map(|i| {
                let t = i as f32 / 16_000.0;
                let env = (t * 3.0 * std::f32::consts::PI).sin().abs();
                env * 0.3 * ((t * 220.0 * std::f32::consts::TAU).sin() + 0.5 * (t * 660.0 * std::f32::consts::TAU).sin())
            })
            .collect()
    }

    #[test]
    fn opus_round_trip_keeps_length_and_sound() {
        let dir = std::env::temp_dir().join(format!("wemeet-opus-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = speechish(5.0);
        let p = dir.join("x.opus");
        write_opus(&p, &a, BITRATE).unwrap();
        let size = std::fs::metadata(&p).unwrap().len();
        assert!(size < 5 * 32_000 / 8 + 4_000, "ukuran {size}");
        let b = read_opus(&p).unwrap();
        assert!((b.len() as i64 - a.len() as i64).abs() <= 2, "panjang {} vs {}", b.len(), a.len());
        let e = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32;
        let (ea, eb) = (e(&a), e(&b));
        assert!((eb / ea - 1.0).abs() < 0.25, "energi {ea} vs {eb}");
        let dot: f32 = a.iter().zip(&b).map(|(x, y)| x * y).sum();
        let corr = dot / (a.iter().map(|x| x * x).sum::<f32>().sqrt() * b.iter().map(|x| x * x).sum::<f32>().sqrt());
        assert!(corr > 0.8, "korelasi {corr}");
        let w = dir.join("y.wav");
        audio::write_wav(&w, &a).unwrap();
        assert_eq!(convert(&w, true).unwrap(), "y.opus");
        assert!(!w.exists() && dir.join("y.opus").exists());
        assert_eq!(convert(&dir.join("y.opus"), false).unwrap(), "y.wav");
        assert!(dir.join("y.wav").exists() && !dir.join("y.opus").exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
