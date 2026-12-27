//! Lines up the microphone and the computer's sound as two 16 kHz tracks that
//! keep real time: a source that goes missing becomes silence, not a gap.

use anyhow::{anyhow, Result};
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Indexing, Resampler};
use std::collections::VecDeque;

pub const RATE: usize = 16_000;
/// Audio a source gathers before it plays, so uneven delivery isn't heard. The
/// microphone comes in bursts, after checking that the call isn't muted.
pub const PREBUFFER: usize = RATE * 3;
const RESAMPLER_CHUNK: usize = 1024;

#[derive(Default)]
struct Source {
    queue: VecDeque<f32>,
    /// Samples that already arrived but come later, once checked.
    held: usize,
    primed: bool,
    heard: bool,
    energy: f64,
    sounding: usize,
}

impl Source {
    fn push(&mut self, samples: &[f32]) {
        self.heard |= samples.iter().any(|s| s.abs() > 1e-4);
        self.queue.extend(samples);
    }

    /// The next `len` samples of this source.
    fn take(&mut self, len: usize) -> Vec<f32> {
        let mut out = vec![0.0; len];
        // What is being checked counts too, or this source would play later than
        // the other by that much.
        if !self.primed && self.queue.len() + self.held < PREBUFFER {
            return out;
        }
        let n = self.queue.len().min(len);
        for (o, s) in out.iter_mut().zip(self.queue.drain(..n)) {
            *o = s.clamp(-1.0, 1.0);
        }
        self.primed = n == out.len();
        // Its clock runs fast: drop what would become a growing delay.
        if self.queue.len() > PREBUFFER * 3 {
            self.queue.drain(..self.queue.len() - PREBUFFER);
        }
        self.energy += out.iter().map(|s| f64::from(s * s)).sum::<f64>();
        self.sounding += out.iter().filter(|s| s.abs() > 1e-4).count();
        out
    }

    /// How loud it was while it had any sound, in dBFS.
    fn level(&self) -> f64 {
        10.0 * (self.energy / self.sounding.max(1) as f64)
            .max(1e-12)
            .log10()
    }
}

#[derive(Default)]
pub struct Mixer {
    mic: Source,
    system: Source,
    written: usize,
}

impl Mixer {
    /// `held` more samples arrived and are still being checked.
    pub fn push_mic(&mut self, samples: &[f32], held: usize) {
        self.mic.push(samples);
        self.mic.held = held;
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

    /// For the log: how loud the microphone and the computer were, in dBFS.
    pub fn levels(&self) -> (f64, f64) {
        (self.mic.level(), self.system.level())
    }

    /// The microphone's and the computer's samples that bring the recording up
    /// to `elapsed_ms`.
    pub fn take_until(&mut self, elapsed_ms: u64) -> (Vec<f32>, Vec<f32>) {
        let due = (elapsed_ms as usize * RATE / 1000).saturating_sub(self.written);
        self.written += due;
        (self.mic.take(due), self.system.take(due))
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
    fn keeps_both_sources_apart_and_in_time_when_one_is_missing() {
        let mut m = Mixer::default();
        m.push_mic(&vec![0.25; PREBUFFER], 0);
        m.push_system(&vec![0.5; PREBUFFER]);
        let (mic, system) = m.take_until(500);
        assert_eq!((mic.len(), system.len()), (RATE / 2, RATE / 2));
        assert!(mic.iter().all(|s| *s == 0.25));
        assert!(system.iter().all(|s| *s == 0.5));
        // Three more seconds, with less than that left in each source.
        let (mic, system) = m.take_until(3500);
        assert_eq!((mic.len(), system.len()), (3 * RATE, 3 * RATE));
        assert_eq!((mic[0], system[0]), (0.25, 0.5));
        assert_eq!((mic[3 * RATE - 1], system[3 * RATE - 1]), (0.0, 0.0));
        assert!(m.system_heard());
    }

    #[test]
    fn checking_the_microphone_does_not_put_it_out_of_step() {
        // The same second reaches both; the microphone's last 1.5 s of audio
        // are still being checked when they start to play.
        let sound: Vec<f32> = (0..PREBUFFER).map(|i| i as f32 / 1e5).collect();
        let checked = PREBUFFER - RATE * 3 / 2;
        let mut m = Mixer::default();
        m.push_mic(&sound[..checked], sound.len() - checked);
        m.push_system(&sound);
        let (mic, system) = m.take_until(500);
        assert_eq!(mic, system);
        assert!(mic[RATE / 4] > 0.0);
    }

    #[test]
    fn waits_for_the_prebuffer_and_never_falls_far_behind() {
        let mut m = Mixer::default();
        m.push_mic(&[0.5; 160], 0);
        assert!(m.take_until(100).0.iter().all(|s| *s == 0.0));
        m.push_mic(&vec![0.5; RATE * 10], 0);
        assert!(m.take_until(200).0.iter().all(|s| *s == 0.5));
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
