
use std::ops::Range;

use anyhow::Result;

use crate::mix::Labeler;
use crate::stt::{Session, Window};
use crate::vad::LiveSegmenter;
use crate::WHISPER_RATE;

/// Satu potongan yang siap ditranskripsi.
pub struct Job {
    pub range: Range<usize>,
    chunk: Vec<f32>,
    labels: Option<(usize, Vec<f32>, Vec<f32>)>,
}

pub struct LiveTranscriber<'a> {
    session: Session<'a>,
    seg: LiveSegmenter,
    online: bool,
}

impl<'a> LiveTranscriber<'a> {
    pub fn new(session: Session<'a>, online: bool) -> Self {
        Self { session, seg: LiveSegmenter::new(WHISPER_RATE), online }
    }

    pub fn careful(session: Session<'a>, online: bool) -> Self {
        Self { session, seg: LiveSegmenter::careful(WHISPER_RATE), online }
    }

    pub fn pick(&mut self, mix: &[f32], me: &[f32], them: &[f32], base: usize, flush: bool) -> Option<Job> {
        let range = self.seg.next_from(mix, base, flush)?;
        let chunk = mix[range.start - base..range.end - base].to_vec();
        let labels = self.online.then(|| {
            let hist = range.start.saturating_sub(120 * WHISPER_RATE as usize).max(base);
            let cut = |x: &[f32]| x[(hist - base).min(x.len())..(range.end - base).min(x.len())].to_vec();
            (hist, cut(me), cut(them))
        });
        Some(Job { range, chunk, labels })
    }

    pub fn cursor(&self) -> usize {
        self.seg.cursor()
    }

    pub fn skip_to(&mut self, pos: usize) {
        self.seg.skip_to(pos);
    }

    pub fn run(&mut self, job: Job) -> Result<Window> {
        let rate = WHISPER_RATE as u64;
        let mut w = self.session.push(&job.chunk, job.range.start as u64 * 1000 / rate)?;
        if let Some((hist, me, them)) = &job.labels {
            let l = Labeler::new(me, them, WHISPER_RATE);
            let base = *hist as u64 * 1000 / rate;
            for s in &mut w.segments {
                let (start_ms, end_ms) = (s.start_ms, s.end_ms);
                s.speaker = Some(l.speaker(start_ms.saturating_sub(base), end_ms.max(start_ms + 300).saturating_sub(base)));
            }
        }
        Ok(w)
    }
}
