//! Takes the computer's sound out of the microphone. Without headphones the
//! microphone also hears the other people through the speakers, and the speech
//! model writes whoever is louder.
//!
//! First it finds how late the echo arrives (`find_lag`); without an echo the
//! microphone goes through untouched. Then an adaptive filter learns how the
//! room changes the sound and subtracts it.

use rustfft::num_complex::Complex32;
use rustfft::{Fft, FftPlanner};
use std::collections::VecDeque;
use std::sync::Arc;

use super::mixer::RATE;

/// Samples cleaned at a time.
const BLOCK: usize = 512;
const FFT: usize = BLOCK * 2;
/// How much of the room's echo is modelled: 384 ms.
const PARTITIONS: usize = 12;
/// Learning speed of the filter, and how much sound that isn't echo slows it.
const STEP: f32 = 0.5;
const CAUTION: f32 = 16.0;
/// How long after the computer's sound its echo can come, by Bluetooth too.
const MAX_LAG: usize = RATE;
/// How much earlier it can seem to come, as the tracks are only lined up to a
/// tenth of a second. Any earlier, it is the user's own voice coming back from
/// someone else's speakers, which has to stay in the microphone.
const MIN_LAG: isize = -(RATE as isize) * 3 / 20;
/// How far to look for the same sound, either way, to tell what is usual.
const LOOK_AROUND: usize = RATE * 5 / 2;
/// Room left before the echo's first arrival, for what the lag misses.
const LEAD: isize = 1024;
/// The echo may wander this much inside the filter before it starts over.
const DRIFT: usize = 640;
/// Audio looked at to find the lag, and how often.
const LAG_WINDOW: usize = RATE * 8;
const LAG_EVERY: usize = RATE * 2;
/// Audio read ahead of what is cleaned, so the first words are covered too.
const AHEAD: usize = RATE * 4;
/// How far a real echo stands out from chance, in standard deviations. Two
/// unrelated voices stay under 6.
const CLEAR_ECHO: f32 = 9.0;

pub struct EchoCanceller {
    /// Both tracks, from `start` samples into the recording.
    mic: VecDeque<f32>,
    system: VecDeque<f32>,
    start: usize,
    /// The next sample to clean.
    at: usize,
    next_look: usize,
    lag: Option<isize>,
    filter: Filter,
    lag_fft: (Arc<dyn Fft<f32>>, Arc<dyn Fft<f32>>),
}

impl Default for EchoCanceller {
    fn default() -> Self {
        let mut planner = FftPlanner::new();
        let size = LAG_WINDOW * 2;
        Self {
            mic: VecDeque::new(),
            system: VecDeque::new(),
            start: 0,
            at: 0,
            next_look: 0,
            lag: None,
            filter: Filter::new(&mut planner),
            lag_fft: (
                planner.plan_fft_forward(size),
                planner.plan_fft_inverse(size),
            ),
        }
    }
}

impl EchoCanceller {
    /// Takes the same stretch of both tracks and returns the microphone
    /// cleaned so far, which runs a few seconds behind.
    pub fn push(&mut self, mic: &[f32], system: &[f32]) -> Vec<f32> {
        debug_assert_eq!(mic.len(), system.len());
        self.mic.extend(mic);
        self.system.extend(system);
        self.clean(self.end().saturating_sub(AHEAD))
    }

    /// What is left when the recording ends.
    pub fn finish(mut self) -> Vec<f32> {
        let end = self.end();
        let short = (end - self.at).next_multiple_of(BLOCK) - (end - self.at);
        self.mic.extend(std::iter::repeat_n(0.0, short));
        self.system.extend(std::iter::repeat_n(0.0, short));
        let mut out = self.clean(end + short);
        out.truncate(out.len() - short);
        out
    }

    /// Whether the microphone heard the computer at any time.
    pub fn found(&self) -> bool {
        self.lag.is_some()
    }

    fn end(&self) -> usize {
        self.start + self.mic.len()
    }

    fn clean(&mut self, until: usize) -> Vec<f32> {
        let mut out = Vec::new();
        while self.at + BLOCK <= until {
            if self.at >= self.next_look {
                self.next_look = self.at + LAG_EVERY;
                self.look();
            }
            let from = self.at - self.start;
            let mic: Vec<f32> = self.mic.range(from..from + BLOCK).copied().collect();
            out.extend(match self.lag {
                Some(lag) => {
                    let first = self.at as isize - lag + LEAD;
                    let heard: Vec<f32> = (first..first + BLOCK as isize)
                        .map(|i| self.system_at(i))
                        .collect();
                    self.filter.run(&mic, &heard)
                }
                None => mic,
            });
            self.at += BLOCK;
        }
        let keep_from = self
            .at
            .saturating_sub(LAG_WINDOW.max(MAX_LAG + LEAD as usize));
        if keep_from > self.start {
            self.mic.drain(..keep_from - self.start);
            self.system.drain(..keep_from - self.start);
            self.start = keep_from;
        }
        out
    }

    fn system_at(&self, at: isize) -> f32 {
        usize::try_from(at - self.start as isize)
            .ok()
            .and_then(|i| self.system.get(i))
            .copied()
            .unwrap_or(0.0)
    }

    /// Looks for the echo in the latest audio.
    fn look(&mut self) {
        let from = self.mic.len().saturating_sub(LAG_WINDOW);
        let mic: Vec<f32> = self.mic.range(from..).copied().collect();
        let system: Vec<f32> = self.system.range(from..).copied().collect();
        let Some(lag) = find_lag(&mic, &system, &self.lag_fft) else {
            return;
        };
        if self.lag.is_none_or(|old| old.abs_diff(lag) > DRIFT) {
            self.lag = Some(lag);
            self.filter.forget();
        }
    }
}

/// How many samples after `system` the same sound shows up in `mic`, from the
/// phases of both (GCC-PHAT), which neither loudness nor another voice disturb
/// much. `None` when nothing stands out.
fn find_lag(
    mic: &[f32],
    system: &[f32],
    (forward, inverse): &(Arc<dyn Fft<f32>>, Arc<dyn Fft<f32>>),
) -> Option<isize> {
    let enough = |track: &[f32]| track.iter().filter(|s| s.abs() > 1e-5).count() >= RATE * 2;
    if !enough(mic) || !enough(system) {
        return None;
    }
    let size = LAG_WINDOW * 2;
    let spectrum = |track: &[f32]| {
        let mut buffer: Vec<Complex32> = track.iter().map(|s| Complex32::new(*s, 0.0)).collect();
        buffer.resize(size, Complex32::ZERO);
        forward.process(&mut buffer);
        buffer
    };
    let system = spectrum(system);
    let mut product = spectrum(mic);
    // Speech lives in 100-4000 Hz; the rest is mostly noise.
    let bin = |hz: usize| hz * size / RATE;
    for (i, (m, s)) in product.iter_mut().zip(&system).enumerate() {
        let frequency = i.min(size - i);
        let cross = *m * s.conj();
        let power = cross.norm();
        *m = if power > 1e-12 && (bin(100)..bin(4000)).contains(&frequency) {
            cross / power
        } else {
            Complex32::ZERO
        };
    }
    inverse.process(&mut product);
    // The user's own voice may come back later than that, and it leaves weaker
    // marks all around: next to it, they mean nothing.
    let around = LOOK_AROUND as isize;
    let (mut best, mut peak, mut highest, mut sum) = (0, 0.0_f32, 0.0_f32, 0.0_f64);
    for lag in -around..=around {
        let score = product[lag.rem_euclid(size as isize) as usize].re.abs();
        sum += f64::from(score) * f64::from(score);
        highest = highest.max(score);
        if score > peak && (MIN_LAG..=MAX_LAG as isize).contains(&lag) {
            (best, peak) = (lag, score);
        }
    }
    let usual = (sum / (2 * LOOK_AROUND + 1) as f64).sqrt() as f32;
    (peak > CLEAR_ECHO * usual && peak > highest / 2.0).then_some(best)
}

/// A partitioned frequency-domain adaptive filter.
struct Filter {
    forward: Arc<dyn Fft<f32>>,
    inverse: Arc<dyn Fft<f32>>,
    weights: Vec<Vec<Complex32>>,
    /// The computer's latest blocks, newest first.
    heard: VecDeque<Vec<Complex32>>,
    last: Vec<f32>,
}

impl Filter {
    fn new(planner: &mut FftPlanner<f32>) -> Self {
        let mut filter = Self {
            forward: planner.plan_fft_forward(FFT),
            inverse: planner.plan_fft_inverse(FFT),
            weights: Vec::new(),
            heard: VecDeque::new(),
            last: Vec::new(),
        };
        filter.forget();
        filter
    }

    fn forget(&mut self) {
        let empty = vec![Complex32::ZERO; FFT];
        self.weights = vec![empty.clone(); PARTITIONS];
        self.heard = vec![empty; PARTITIONS].into();
        self.last = vec![0.0; BLOCK];
    }

    /// `first` then `second`, as a spectrum.
    fn spectrum(&self, first: &[f32], second: &[f32]) -> Vec<Complex32> {
        let mut buffer: Vec<Complex32> = first
            .iter()
            .chain(second)
            .map(|s| Complex32::new(*s, 0.0))
            .collect();
        self.forward.process(&mut buffer);
        buffer
    }

    fn run(&mut self, mic: &[f32], system: &[f32]) -> Vec<f32> {
        let spectrum = self.spectrum(&self.last, system);
        self.last = system.to_vec();
        self.heard.rotate_right(1);
        self.heard[0] = spectrum;
        // Muted: nothing to clean, and nothing to learn from.
        if mic.iter().all(|s| *s == 0.0) {
            return mic.to_vec();
        }

        let mut echo = vec![Complex32::ZERO; FFT];
        let mut power = vec![0.0_f32; FFT];
        for (weights, heard) in self.weights.iter().zip(&self.heard) {
            for (((e, p), w), x) in echo.iter_mut().zip(&mut power).zip(weights).zip(heard) {
                *e += w * x;
                *p += x.norm_sqr();
            }
        }
        self.inverse.process(&mut echo);
        let clean: Vec<f32> = mic
            .iter()
            .zip(&echo[BLOCK..])
            // Exactly silent is muted, which has to stay silent.
            .map(|(m, e)| {
                if *m == 0.0 {
                    0.0
                } else {
                    m - e.re / FFT as f32
                }
            })
            .collect();

        let error = self.spectrum(&[0.0; BLOCK], &clean);
        for (weights, heard) in self.weights.iter_mut().zip(&self.heard) {
            let mut change: Vec<Complex32> = heard
                .iter()
                .zip(&error)
                .zip(&power)
                .map(|((x, e), p)| x.conj() * e * (STEP / (p + CAUTION * e.norm_sqr() + 1e-2)))
                .collect();
            // Only changes that a filter this long can make.
            self.inverse.process(&mut change);
            for (i, c) in change.iter_mut().enumerate() {
                *c = if i < BLOCK {
                    *c / FFT as f32
                } else {
                    Complex32::ZERO
                };
            }
            self.forward.process(&mut change);
            for (w, c) in weights.iter_mut().zip(change) {
                *w += c;
            }
        }

        // Never louder than what came in: the filter went astray.
        let energy = |track: &[f32]| track.iter().map(|s| s * s).sum::<f32>();
        if energy(&clean) > 2.0 * energy(mic) {
            for weight in self.weights.iter_mut().flatten() {
                *weight *= 0.5;
            }
            return mic.to_vec();
        }
        clean
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: usize = RATE;

    /// Noise in bursts, about as uneven as speech.
    fn voice(seed: u32, len: usize) -> Vec<f32> {
        let mut state = seed;
        let mut random = move || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1 << 23) as f32 - 1.0
        };
        let (mut loud, mut last) = (0.0, 0.0);
        (0..len)
            .map(|i| {
                if i % 2400 == 0 {
                    loud = random().max(0.0) * 0.3;
                }
                last = last * 0.7 + random() * 0.3;
                last * loud
            })
            .collect()
    }

    /// `sound` through a room, `late` samples later (or earlier, if negative).
    fn echo(sound: &[f32], late: isize, gain: f32) -> Vec<f32> {
        let at = |i: isize| {
            usize::try_from(i)
                .ok()
                .and_then(|i| sound.get(i))
                .copied()
                .unwrap_or(0.0)
        };
        (0..sound.len() as isize)
            .map(|i| gain * (at(i - late) + 0.5 * at(i - late - 211) - 0.3 * at(i - late - 1900)))
            .collect()
    }

    fn clean(mic: &[f32], system: &[f32]) -> Vec<f32> {
        let mut canceller = EchoCanceller::default();
        let mut out = Vec::new();
        for (mic, system) in mic.chunks(1600).zip(system.chunks(1600)) {
            out.extend(canceller.push(mic, system));
        }
        out.extend(canceller.finish());
        assert_eq!(out.len(), mic.len());
        out
    }

    fn energy(track: &[f32]) -> f32 {
        track.iter().map(|s| s * s).sum()
    }

    fn difference(a: &[f32], b: &[f32]) -> f32 {
        a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum()
    }

    #[test]
    fn takes_the_echo_out_and_leaves_the_voice() {
        for late in [900, -1300, 12_000] {
            let system = voice(1, 40 * SECOND);
            let echo = echo(&system, late, 0.6);
            let mut own = voice(2, 40 * SECOND);
            own[..20 * SECOND].fill(0.0);
            let mic: Vec<f32> = own.iter().zip(&echo).map(|(o, e)| o + e).collect();
            let out = clean(&mic, &system);
            let alone = 10 * SECOND..20 * SECOND;
            assert!(
                energy(&out[alone.clone()]) < 0.05 * energy(&mic[alone]),
                "{late}: the echo is still there"
            );
            let both = 25 * SECOND..40 * SECOND;
            assert!(
                difference(&out[both.clone()], &own[both.clone()]) < 0.15 * energy(&own[both]),
                "{late}: the voice changed"
            );
        }
    }

    #[test]
    fn without_an_echo_the_microphone_stays_as_it_is() {
        let mic = voice(3, 20 * SECOND + 77);
        let system = voice(4, 20 * SECOND + 77);
        assert!(clean(&mic, &system) == mic);
    }

    #[test]
    fn the_users_voice_coming_back_stays_in_the_microphone() {
        let mic = voice(6, 20 * SECOND);
        let system = echo(&mic, 6000, 0.3);
        assert!(clean(&mic, &system) == mic);
    }

    #[test]
    fn a_muted_stretch_stays_silent_and_is_not_learned_from() {
        let system = voice(5, 60 * SECOND);
        let mut mic = echo(&system, 700, 0.6);
        mic[15 * SECOND..45 * SECOND].fill(0.0);
        let out = clean(&mic, &system);
        assert!(out[15 * SECOND..45 * SECOND].iter().all(|s| *s == 0.0));
        let after = 45 * SECOND..46 * SECOND;
        assert!(energy(&out[after.clone()]) < 0.05 * energy(&mic[after]));
    }
}
