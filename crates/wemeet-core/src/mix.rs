
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Speaker {
    /// Mikrofon pemilik aplikasi.
    Me,
    /// Audio sistem: peserta lain di panggilan.
    Them,
}

impl Speaker {
    pub fn label(self) -> &'static str {
        match self {
            Speaker::Me => "Saya",
            Speaker::Them => "Mereka",
        }
    }
}

pub fn mix(me: &[f32], them: &[f32]) -> Vec<f32> {
    let n = me.len().max(them.len());
    (0..n)
        .map(|i| (me.get(i).copied().unwrap_or(0.0) + them.get(i).copied().unwrap_or(0.0)).clamp(-1.0, 1.0))
        .collect()
}

const FRAME: usize = 480;

fn frame_db(f: &[f32]) -> f32 {
    let ms = f.iter().map(|s| s * s).sum::<f32>() / f.len().max(1) as f32;
    if ms <= 1e-12 { -120.0 } else { 10.0 * ms.log10() }
}

pub struct Labeler<'a> {
    me: &'a [f32],
    them: &'a [f32],
    rate: u32,
    me_ref: f32,
    them_ref: f32,
}

fn reference_db(x: &[f32]) -> f32 {
    let mut d: Vec<f32> = x.chunks(FRAME).map(frame_db).filter(|&d| d > -50.0).collect();
    if d.is_empty() {
        return -50.0;
    }
    d.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    d[d.len() * 4 / 5]
}

impl<'a> Labeler<'a> {
    pub fn new(me: &'a [f32], them: &'a [f32], rate: u32) -> Self {
        Self { me, them, rate, me_ref: reference_db(me), them_ref: reference_db(them) }
    }

    fn level(&self, x: &[f32], start_ms: u64, end_ms: u64) -> f32 {
        let s = (start_ms * self.rate as u64 / 1000) as usize;
        let e = ((end_ms * self.rate as u64 / 1000) as usize).min(x.len());
        if s >= e {
            return -120.0;
        }
        let mut d: Vec<f32> = x[s..e].chunks(FRAME).map(frame_db).collect();
        d.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
        let top = &d[..d.len().div_ceil(2)];
        top.iter().sum::<f32>() / top.len() as f32
    }

    pub fn speaker(&self, start_ms: u64, end_ms: u64) -> Speaker {
        let me = self.level(self.me, start_ms, end_ms);
        let them = self.level(self.them, start_ms, end_ms);
        if them < -50.0 {
            return Speaker::Me;
        }
        if me < -50.0 {
            return Speaker::Them;
        }
        if me - self.me_ref >= them - self.them_ref { Speaker::Me } else { Speaker::Them }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(secs: f32, amp: f32) -> Vec<f32> {
        (0..(secs * 16_000.0) as usize).map(|i| (i as f32 * 0.05).sin() * amp).collect()
    }
    fn quiet(secs: f32) -> Vec<f32> {
        vec![0.0; (secs * 16_000.0) as usize]
    }

    #[test]
    fn labels_follow_the_active_track_even_with_different_levels() {
        let mut me = tone(5.0, 0.05);
        me.extend(quiet(5.0));
        let mut them = quiet(5.0);
        them.extend(tone(5.0, 0.6));
        let l = Labeler::new(&me, &them, 16_000);
        assert_eq!(l.speaker(500, 4500), Speaker::Me);
        assert_eq!(l.speaker(5500, 9500), Speaker::Them);
        assert_eq!(mix(&me, &them).len(), me.len());
    }

    #[test]
    fn echo_in_microphone_still_counts_as_them() {
        let mut me = tone(5.0, 0.3);
        me.extend(tone(5.0, 0.03));
        let mut them = quiet(5.0);
        them.extend(tone(5.0, 0.3));
        let l = Labeler::new(&me, &them, 16_000);
        assert_eq!(l.speaker(500, 4500), Speaker::Me);
        assert_eq!(l.speaker(5500, 9500), Speaker::Them);
    }
}
