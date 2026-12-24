//! Joins the microphone and the computer's sound into one 16 kHz track that
//! keeps real time: a source that goes missing becomes silence, not a gap.

use anyhow::{anyhow, Result};
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Indexing, Resampler};
use std::collections::VecDeque;

pub const RATE: usize = 16_000;
/// Audio a source gathers before it plays, so uneven delivery isn't heard. The
/// microphone comes in bursts, after checking that the call isn't muted.
pub const PREBUFFER: usize = RATE * 2;
const RESAMPLER_CHUNK: usize = 1024;

#[derive(Default)]
struct Source {
    queue: VecDeque<f32>,
    primed: bool,
    heard: bool,
}

impl Source {
    fn push(&mut self, samples: &[f32]) {
        self.heard |= samples.iter().any(|s| s.abs() > 1e-4);
        self.queue.extend(samples);
    }

    /// Adds this source into `out`.
    fn mix_into(&mut self, out: &mut [f32]) {
        if !self.primed && self.queue.len() < PREBUFFER {
            return;
        }
        let n = self.queue.len().min(out.len());
        for (o, s) in out.iter_mut().zip(self.queue.drain(..n)) {
            *o += s;
        }
        self.primed = n == out.len();
        // Its clock runs fast: drop what would become a growing delay.
        if self.queue.len() > PREBUFFER * 3 {
            self.queue.drain(..self.queue.len() - PREBUFFER);
        }
    }
}

#[derive(Default)]
pub struct Mixer {
    mic: Source,
    system: Source,
    written: usize,
}

impl Mixer {
    pub fn push_mic(&mut self, samples: &[f32]) {
        self.mic.push(samples);
    }

    pub fn push_system(&mut self, samples: &[f32]) {
        self.system.push(samples);
    }

    /// Whether any sound came from the computer so far.
    pub fn system_heard(&self) -> bool {
        self.system.heard
    }

    /// Whether any of the user's own voice was kept so far.
    pub fn mic_heard(&self) -> bool {
        self.mic.heard
    }

    /// The samples that bring the track up to `elapsed_ms`.
    pub fn take_until(&mut self, elapsed_ms: u64) -> Vec<f32> {
        let due = (elapsed_ms as usize * RATE / 1000).saturating_sub(self.written);
        let mut out = vec![0.0; due];
        self.mic.mix_into(&mut out);
        self.system.mix_into(&mut out);
        for s in &mut out {
            *s = s.clamp(-1.0, 1.0);
        }
        self.written += due;
        out
    }
}

/// Resamples a mono stream to 16 kHz piece by piece.
pub struct ToSpeechRate {
    resampler: Option<Fft<f32>>,
    pending: Vec<f32>,
    scratch: Vec<f32>,
}

impl ToSpeechRate {
    pub fn new(rate: usize) -> Result<Self> {
        let resampler = if rate == RATE {
            None
        } else {
            Some(
                Fft::<f32>::new(rate, RATE, RESAMPLER_CHUNK, 1, FixedSync::Input)
                    .map_err(|e| anyhow!("Failed to set up resampling from {rate} Hz: {e}"))?,
            )
        };
        let scratch = vec![0.0; resampler.as_ref().map_or(0, |r| r.output_frames_max())];
        Ok(Self {
            resampler,
            pending: Vec::new(),
            scratch,
        })
    }

    pub fn push(&mut self, samples: &[f32]) -> Result<Vec<f32>> {
        let Some(resampler) = self.resampler.as_mut() else {
            return Ok(samples.to_vec());
        };
        self.pending.extend_from_slice(samples);
        let mut out = Vec::new();
        let mut taken = 0;
        while self.pending.len() - taken >= resampler.input_frames_next() {
            let input = InterleavedSlice::new(&self.pending[..], 1, self.pending.len())
                .map_err(|e| anyhow!("Failed to resample: {e}"))?;
            let room = self.scratch.len();
            let mut output = InterleavedSlice::new_mut(&mut self.scratch[..], 1, room)
                .map_err(|e| anyhow!("Failed to resample: {e}"))?;
            let (read, made) = resampler
                .process_into_buffer(
                    &input,
                    &mut output,
                    Some(&Indexing::new().input_offset(taken)),
                )
                .map_err(|e| anyhow!("Failed to resample: {e}"))?;
            out.extend_from_slice(&self.scratch[..made]);
            taken += read;
        }
        self.pending.drain(..taken);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixes_both_sources_and_keeps_time_when_one_is_missing() {
        let mut m = Mixer::default();
        m.push_mic(&vec![0.25; PREBUFFER]);
        m.push_system(&vec![0.5; PREBUFFER]);
        let first = m.take_until(500);
        assert_eq!(first.len(), RATE / 2);
        assert!(first.iter().all(|s| *s == 0.75));
        // Three more seconds, with less than that left in each source.
        let rest = m.take_until(3500);
        assert_eq!(rest.len(), 3 * RATE);
        assert_eq!(rest[0], 0.75);
        assert_eq!(rest[rest.len() - 1], 0.0);
        assert!(m.system_heard());
    }

    #[test]
    fn waits_for_the_prebuffer_and_never_falls_far_behind() {
        let mut m = Mixer::default();
        m.push_mic(&[0.5; 160]);
        assert!(m.take_until(100).iter().all(|s| *s == 0.0));
        m.push_mic(&vec![0.5; RATE * 10]);
        assert!(m.take_until(200).iter().all(|s| *s == 0.5));
        assert!(m.mic.queue.len() <= PREBUFFER);
        assert!(!m.system_heard());
    }

    #[test]
    fn resamples_a_tone_in_uneven_pieces() {
        let mut r = ToSpeechRate::new(48_000).unwrap();
        let tone: Vec<f32> = (0..48_000)
            .map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin())
            .collect();
        let out: Vec<f32> = tone.chunks(471).flat_map(|c| r.push(c).unwrap()).collect();
        assert!((15_000..=16_000).contains(&out.len()), "{}", out.len());
        // The tone survives: a 440 Hz sine crosses zero 880 times a second.
        let steady = &out[2000..14_000];
        let crossings = steady.windows(2).filter(|w| w[0] * w[1] < 0.0).count();
        assert!((655..=665).contains(&crossings), "{crossings}");
    }
}
