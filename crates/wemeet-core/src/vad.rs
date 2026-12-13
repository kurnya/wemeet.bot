
#[derive(Debug, Clone)]
pub struct Speech {
    pub audio: Vec<f32>,
    map: Vec<(usize, usize, usize)>,
    rate: u32,
    pub original_len: usize,
}

pub struct VadParams {
    pub floor_dbfs: f32,
    pub above_noise_db: f32,
    pub pad_ms: u32,
    pub min_gap_ms: u32,
    pub join_ms: u32,
}

impl Default for VadParams {
    fn default() -> Self {
        Self { floor_dbfs: -50.0, above_noise_db: 10.0, pad_ms: 300, min_gap_ms: 800, join_ms: 200 }
    }
}

const FRAME_MS: u32 = 30;

fn frame_db(f: &[f32]) -> f32 {
    let ms = f.iter().map(|s| s * s).sum::<f32>() / f.len().max(1) as f32;
    if ms <= 1e-12 { -120.0 } else { 10.0 * ms.log10() }
}

/// Potong bagian hening dari audio mono.
pub fn compact(samples: &[f32], rate: u32, p: &VadParams) -> Speech {
    let flen = (rate * FRAME_MS / 1000) as usize;
    let dbs: Vec<f32> = samples.chunks(flen).map(frame_db).collect();
    let mut sorted = dbs.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let noise = sorted.get(sorted.len() / 10).copied().unwrap_or(-120.0);
    let thr = p.floor_dbfs.max((noise + p.above_noise_db).min(-40.0));

    // Wilayah bersuara dalam satuan frame.
    let mut regions: Vec<(usize, usize)> = Vec::new();
    for (i, &d) in dbs.iter().enumerate() {
        if d > thr {
            match regions.last_mut() {
                Some(r) if r.1 == i => r.1 = i + 1,
                _ => regions.push((i, i + 1)),
            }
        }
    }
    let pad = (p.pad_ms / FRAME_MS) as usize;
    let gap = (p.min_gap_ms / FRAME_MS) as usize;
    let n = dbs.len();
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (s, e) in regions {
        let (s, e) = (s.saturating_sub(pad), (e + pad).min(n));
        match merged.last_mut() {
            Some(m) if s <= m.1 + gap => m.1 = m.1.max(e),
            _ => merged.push((s, e)),
        }
    }

    let join = (rate * p.join_ms / 1000) as usize;
    let mut audio = Vec::new();
    let mut map = Vec::new();
    for (k, (s, e)) in merged.into_iter().enumerate() {
        if k > 0 {
            audio.resize(audio.len() + join, 0.0);
        }
        let (os, oe) = (s * flen, (e * flen).min(samples.len()));
        map.push((audio.len(), os, oe - os));
        audio.extend_from_slice(&samples[os..oe]);
    }
    Speech { audio, map, rate, original_len: samples.len() }
}

impl Speech {
    pub fn to_original_ms(&self, compact_ms: u64) -> u64 {
        let x = (compact_ms * self.rate as u64 / 1000) as usize;
        let seg = self.map.iter().rev().find(|(c, _, _)| *c <= x);
        let orig = match seg {
            Some(&(c, o, len)) => o + (x - c).min(len),
            None => 0,
        };
        orig as u64 * 1000 / self.rate as u64
    }

    pub fn speech_secs(&self) -> f32 {
        self.map.iter().map(|m| m.2).sum::<usize>() as f32 / self.rate as f32
    }

    pub fn original_secs(&self) -> f32 {
        self.original_len as f32 / self.rate as f32
    }
}

impl Speech {
    pub fn chunks(&self, max_secs: f32) -> Vec<std::ops::Range<usize>> {
        let max = (max_secs * self.rate as f32) as usize;
        let mut out: Vec<std::ops::Range<usize>> = Vec::new();
        let mut cur: Option<std::ops::Range<usize>> = None;
        for &(c, _, len) in &self.map {
            let (rs, re) = (c, c + len);
            cur = match cur {
                Some(r) if re - r.start <= max => Some(r.start..re),
                Some(r) => {
                    out.push(r);
                    Some(rs..re)
                }
                None => Some(rs..re),
            };
        }
        out.extend(cur);
        // Pecah bagian yang masih terlalu panjang.
        let mut res = Vec::new();
        for r in out {
            let mut start = r.start;
            while r.end - start > max {
                let cut = quietest_cut(&self.audio, start + max * 2 / 3, start + max, self.rate);
                res.push(start..cut);
                start = cut;
            }
            res.push(start..r.end);
        }
        res
    }
}

fn quietest_cut(audio: &[f32], from: usize, to: usize, rate: u32) -> usize {
    let flen = (rate * FRAME_MS / 1000) as usize;
    let to = to.min(audio.len());
    let mut best = (to, f32::MAX);
    let mut i = from;
    while i + flen <= to {
        let d = frame_db(&audio[i..i + flen]);
        if d < best.1 {
            best = (i + flen / 2, d);
        }
        i += flen;
    }
    best.0.max(from + 1)
}

pub struct LiveSegmenter {
    rate: u32,
    cursor: usize,
    pub end_silence_ms: u32,
    /// Ucapan terpanjang sebelum dipotong paksa.
    pub max_ms: u32,
    pub pad_ms: u32,
    pub floor_dbfs: f32,
    pub min_ms: u32,
}

impl LiveSegmenter {
    pub fn new(rate: u32) -> Self {
        Self { rate, cursor: 0, end_silence_ms: 700, max_ms: 25_000, pad_ms: 300, floor_dbfs: -50.0, min_ms: 0 }
    }

    pub fn careful(rate: u32) -> Self {
        Self { rate, cursor: 0, end_silence_ms: 600, max_ms: 28_000, pad_ms: 300, floor_dbfs: -50.0, min_ms: 12_000 }
    }

    /// Posisi awal audio yang belum dipotong.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn skip_to(&mut self, pos: usize) {
        self.cursor = self.cursor.max(pos);
    }

    pub fn next_from(&mut self, audio: &[f32], base: usize, flush: bool) -> Option<std::ops::Range<usize>> {
        self.cursor = self.cursor.max(base) - base;
        let r = self.next(audio, flush);
        self.cursor += base;
        r.map(|r| (r.start + base)..(r.end + base))
    }

    pub fn next(&mut self, audio: &[f32], flush: bool) -> Option<std::ops::Range<usize>> {
        let flen = (self.rate * FRAME_MS / 1000) as usize;
        if audio.len() < self.cursor + flen {
            return None;
        }
        let tail = &audio[self.cursor..];
        let dbs: Vec<f32> = tail.chunks(flen).map(frame_db).collect();
        let hist_from = audio.len().saturating_sub(30 * self.rate as usize);
        let mut hist: Vec<f32> = audio[hist_from..].chunks(flen).map(frame_db).collect();
        hist.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let noise = hist.get(hist.len() / 10).copied().unwrap_or(-120.0);
        let thr = self.floor_dbfs.max((noise + 10.0).min(-40.0));

        let ms_frames = |ms: u32| (ms / FRAME_MS) as usize;
        let speech: Vec<usize> = dbs.iter().enumerate().filter(|(_, d)| **d > thr).map(|(i, _)| i).collect();
        let Some(&first) = speech.first() else {
            if dbs.len() > ms_frames(10_000) {
                self.cursor += (dbs.len() - ms_frames(1_000)) * flen;
            }
            return None;
        };
        let last = *speech.last().unwrap();
        let start = first.saturating_sub(ms_frames(self.pad_ms));
        let trailing = dbs.len() - 1 - last;
        if self.min_ms > 0 {
            return self.next_careful(audio, &dbs, thr, start, flush);
        }
        let end_frame = if trailing >= ms_frames(self.end_silence_ms) {
            (last + 1 + ms_frames(self.pad_ms)).min(dbs.len())
        } else if dbs.len() - start >= ms_frames(self.max_ms) {
            let lo = start + ms_frames(self.max_ms * 2 / 3);
            let hi = start + ms_frames(self.max_ms);
            (lo..hi).min_by(|&a, &b| dbs[a].partial_cmp(&dbs[b]).unwrap_or(std::cmp::Ordering::Equal)).unwrap_or(hi) + 1
        } else if flush {
            dbs.len()
        } else {
            return None;
        };
        let range = (self.cursor + start * flen)..(self.cursor + end_frame * flen).min(audio.len());
        self.cursor = range.end;
        if range.len() < self.rate as usize * 2 / 5 {
            return None;
        }
        Some(range)
    }

    fn next_careful(&mut self, audio: &[f32], dbs: &[f32], thr: f32, start: usize, flush: bool) -> Option<std::ops::Range<usize>> {
        let flen = (self.rate * FRAME_MS / 1000) as usize;
        let ms_frames = |ms: u32| (ms / FRAME_MS) as usize;
        let n = dbs.len();
        let avail = n - start;
        let longest_gap = |lo: usize, hi: usize| -> Option<(usize, usize)> {
            let mut best: Option<(usize, usize)> = None;
            let mut run_start = None;
            for (i, d) in dbs.iter().enumerate().take(hi).skip(lo) {
                if *d <= thr {
                    run_start.get_or_insert(i);
                } else if let Some(s) = run_start.take() {
                    if best.is_none_or(|(_, l)| i - s > l) {
                        best = Some((s, i - s));
                    }
                }
            }
            if let Some(s) = run_start {
                // Jeda yang masih berlanjut di ujung audio.
                if best.is_none_or(|(_, l)| hi - s > l) {
                    best = Some((s, hi - s));
                }
            }
            best
        };
        let cut_in = |s: usize, len: usize| s + (len / 2).min(ms_frames(self.pad_ms) * 2).max(1);

        let end_frame = if avail < ms_frames(self.min_ms) {
            let trailing = dbs.iter().rev().take_while(|d| **d <= thr).count();
            if flush {
                n
            } else if trailing >= ms_frames(2_000) && avail > trailing {
                n - trailing + ms_frames(self.pad_ms).min(trailing)
            } else {
                return None;
            }
        } else {
            let lo = start + ms_frames(self.min_ms);
            let hi = (start + ms_frames(self.max_ms)).min(n);
            match longest_gap(lo, hi) {
                Some((s, len)) if len >= ms_frames(self.end_silence_ms) && (s + len < n || flush) => cut_in(s, len),
                _ if hi < start + ms_frames(self.max_ms) && !flush => return None,
                Some((s, len)) if len >= 2 => cut_in(s, len),
                _ => {
                    if flush && hi == n {
                        n
                    } else {
                        (lo..hi).min_by(|&a, &b| dbs[a].partial_cmp(&dbs[b]).unwrap_or(std::cmp::Ordering::Equal)).unwrap_or(hi) + 1
                    }
                }
            }
        };
        let range = (self.cursor + start * flen)..(self.cursor + end_frame.min(n) * flen).min(audio.len());
        self.cursor = range.end;
        if range.len() < self.rate as usize * 2 / 5 {
            return None;
        }
        Some(range)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(secs: f32) -> Vec<f32> {
        (0..(secs * 16_000.0) as usize).map(|i| (i as f32 * 0.07).sin() * 0.3).collect()
    }
    fn silence(secs: f32) -> Vec<f32> {
        vec![0.0005; (secs * 16_000.0) as usize]
    }

    #[test]
    fn removes_long_silence_and_maps_time_back() {
        let mut a = silence(5.0);
        a.extend(tone(2.0));
        a.extend(silence(10.0));
        a.extend(tone(3.0));
        a.extend(silence(4.0));
        let s = compact(&a, 16_000, &VadParams::default());
        assert!(s.audio.len() < a.len() / 3, "padat {} dari {}", s.audio.len(), a.len());
        assert!((s.speech_secs() - 6.2).abs() < 0.6, "suara {}", s.speech_secs());
        let second_start = s.map[1].0 as u64 * 1000 / 16_000;
        let back = s.to_original_ms(second_start + 300);
        assert!((back as i64 - 17_000).abs() < 400, "kembali ke {back}");
        // Awal potongan pertama berada sekitar 5 dtk.
        assert!((s.to_original_ms(300) as i64 - 5_000).abs() < 400);
    }

    #[test]
    fn short_pauses_are_kept() {
        let mut a = tone(2.0);
        a.extend(silence(0.4));
        a.extend(tone(2.0));
        let s = compact(&a, 16_000, &VadParams::default());
        assert_eq!(s.map.len(), 1);
    }

    #[test]
    fn continuous_speech_is_not_cut() {
        let a = tone(20.0);
        let s = compact(&a, 16_000, &VadParams::default());
        assert!(s.audio.len() as f32 >= a.len() as f32 * 0.99);
    }

    #[test]
    fn chunks_cut_at_pauses_and_respect_max() {
        let mut a = Vec::new();
        for _ in 0..3 {
            a.extend(tone(10.0));
            a.extend(silence(2.0));
        }
        let s = compact(&a, 16_000, &VadParams::default());
        let c = s.chunks(25.0);
        assert_eq!(c.len(), 2, "{c:?}");
        assert!(c.iter().all(|r| r.len() <= 25 * 16_000));
        let s = compact(&tone(70.0), 16_000, &VadParams::default());
        let c = s.chunks(28.0);
        assert!(c.len() >= 3);
        assert!(c.iter().all(|r| r.len() <= 28 * 16_000));
        assert_eq!(c.last().unwrap().end, s.audio.len());
    }

    #[test]
    fn live_segmenter_cuts_after_each_utterance() {
        let mut seg = LiveSegmenter::new(16_000);
        let mut a = silence(1.0);
        a.extend(tone(3.0));
        // Ucapan belum selesai: belum ada potongan.
        assert!(seg.next(&a, false).is_none());
        a.extend(silence(1.0));
        let r = seg.next(&a, false).expect("ucapan pertama selesai");
        assert!((r.start as i64 - 11_200).abs() < 1_000, "{r:?}");
        assert!((r.end as i64 - 4 * 16_000 - 4_800).abs() < 1_000, "{r:?}");
        a.extend(tone(2.0));
        assert!(seg.next(&a, false).is_none());
        let r2 = seg.next(&a, true).expect("sisa saat rekaman diakhiri");
        assert!(r2.start >= r.end && r2.end == a.len());
    }

    #[test]
    fn live_segmenter_splits_long_speech_and_drops_long_silence() {
        let mut seg = LiveSegmenter::new(16_000);
        let a = tone(40.0);
        let r = seg.next(&a, false).expect("dipotong paksa");
        assert!(r.len() <= 25 * 16_000 && r.len() >= 16 * 16_000, "{}", r.len());
        let mut seg = LiveSegmenter::new(16_000);
        let s = silence(20.0);
        assert!(seg.next(&s, false).is_none());
        assert!(seg.cursor() > 15 * 16_000);
    }

    #[test]
    fn all_silence_gives_empty_audio() {
        let s = compact(&silence(5.0), 16_000, &VadParams::default());
        assert!(s.audio.is_empty());
    }

    #[test]
    fn careful_segmenter_groups_short_utterances_and_cuts_at_pauses() {
        let mut a = Vec::new();
        for i in 0..12 {
            a.extend(tone(3.0));
            a.extend(silence(if i == 5 { 1.5 } else { 0.8 }));
        }
        let mut seg = LiveSegmenter::careful(16_000);
        let mut parts = Vec::new();
        while let Some(r) = seg.next(&a, false) {
            parts.push(r);
        }
        while let Some(r) = seg.next(&a, true) {
            parts.push(r);
        }
        assert!(parts.len() >= 2, "potongan {}", parts.len());
        for (i, r) in parts.iter().enumerate() {
            let secs = r.len() as f32 / 16_000.0;
            assert!(secs <= 28.5, "potongan {i} {secs} dtk terlalu panjang");
            if i + 1 < parts.len() {
                assert!(secs >= 11.5, "potongan {i} {secs} dtk terlalu pendek");
                // Dipotong di jeda, bukan di tengah nada.
                let tail = &a[r.end - 160..r.end];
                assert!(tail.iter().all(|x| x.abs() < 0.01), "potongan {i} berakhir di tengah ucapan");
            }
        }
        assert!(parts.last().unwrap().end.min(a.len()) >= a.len() - 16_000);
    }

    #[test]
    fn careful_segmenter_waits_while_audio_is_short() {
        let mut a = tone(4.0);
        a.extend(silence(0.8));
        a.extend(tone(3.0));
        let mut seg = LiveSegmenter::careful(16_000);
        assert!(seg.next(&a, false).is_none(), "belum 12 dtk dan belum ada jeda panjang");
        a.extend(silence(2.5));
        assert!(seg.next(&a, false).is_some(), "jeda 2 dtk menandai akhir pembicaraan");
    }

    #[test]
    fn next_from_matches_full_buffer_when_old_audio_is_dropped() {
        let mut a = Vec::new();
        for i in 0..40 {
            a.extend(tone(2.0 + (i % 3) as f32));
            a.extend(silence(0.7 + (i % 4) as f32 * 0.4));
        }
        for careful in [false, true] {
            let mk = || if careful { LiveSegmenter::careful(16_000) } else { LiveSegmenter::new(16_000) };
            // Penuh, dengan audio bertambah tiap 0,5 dtk.
            let (mut s1, mut full) = (mk(), Vec::new());
            let (mut s2, mut trimmed, mut base) = (mk(), Vec::new(), 0usize);
            let step = 8_000;
            let mut i = 0;
            while i < a.len() {
                let j = (i + step).min(a.len());
                let flush = j == a.len();
                loop {
                    let r1 = s1.next(&a[..j], flush);
                    let r2 = s2.next_from(&a[base..j], base, flush);
                    assert_eq!(r1, r2, "careful={careful} di {j}");
                    match r1 {
                        Some(r) => { full.push(r.clone()); trimmed.push(r); }
                        None => break,
                    }
                }
                let keep = s2.cursor().saturating_sub(40 * 16_000);
                if keep > base { base = keep; }
                i = j;
            }
            assert!(!full.is_empty());
            assert_eq!(full, trimmed);
        }
    }
}
