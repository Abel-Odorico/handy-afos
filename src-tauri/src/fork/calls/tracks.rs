//! A call's file: the microphone and the computer's sound, both at 16 kHz and
//! kept apart. Mixed together, the speech model writes only the louder one.
//!
//! In stereo, each side holds one of them and half of the other, so it plays
//! like a conversation with the user a little to the left, and any program
//! that joins the channels hears both. The numbers are chosen so that the two
//! come back apart exactly.

use anyhow::Result;
use std::path::{Path, PathBuf};

use super::echo::EchoCanceller;
use super::mixer::RATE;

/// A third of the range each, so that no sum of the two clips.
const FULL: f32 = (i16::MAX / 3) as f32;
/// Frames read at a time.
const STEP: usize = RATE;
/// Samples in each measure of how loud the microphone was. Fits in [`STEP`].
const LEVEL: usize = RATE / 10;
/// Quieter than this is silence, as in `mixer.rs`.
const SILENCE: f32 = 2.0 / FULL;

pub const SPEC: hound::WavSpec = hound::WavSpec {
    channels: 2,
    sample_rate: RATE as u32,
    bits_per_sample: 16,
    sample_format: hound::SampleFormat::Int,
};

/// What goes in the left and right channels.
pub fn join(mic: f32, system: f32) -> (i16, i16) {
    let whole = |s: f32| (s.clamp(-1.0, 1.0) * FULL).round() as i16;
    let (mic, system) = (whole(mic), whole(system));
    (2 * mic + system, mic + 2 * system)
}

fn split(left: i16, right: i16) -> (f32, f32) {
    let (left, right) = (i32::from(left), i32::from(right));
    (
        ((2 * left - right) / 3) as f32 / FULL,
        ((2 * right - left) / 3) as f32 / FULL,
    )
}

pub struct Mic {
    pub samples: Vec<f32>,
    /// Whether it also heard the computer.
    pub echo: bool,
    /// The energy there was before cleaning, by stretches of [`LEVEL`].
    before: Vec<f32>,
}

impl Mic {
    /// How much of the sound between two moments wasn't the computer's, from
    /// 0 to 1. `samples` are the cleaned ones, which may have been taken out.
    pub fn share(&self, samples: &[f32], start_ms: i64, end_ms: i64) -> f32 {
        let at = |ms: i64| (ms.max(0) as usize * RATE / 1000 / LEVEL).min(self.before.len());
        let (from, to) = (at(start_ms), at(end_ms));
        let before: f32 = self.before[from..to].iter().sum();
        let end = |at: usize| (at * LEVEL).min(samples.len());
        let after = energy(&samples[end(from)..end(to)]);
        if before > 0.0 {
            after / before
        } else {
            1.0
        }
    }
}

fn energy(track: &[f32]) -> f32 {
    track.iter().map(|s| s * s).sum()
}

/// A recorded call with its two tracks.
pub struct Tracks {
    path: PathBuf,
    /// Whether each one has any sound.
    pub mic_heard: bool,
    pub system_heard: bool,
}

impl Tracks {
    /// `None` for any other recording, such as calls from older versions. The
    /// name doesn't tell, because a synced call has another one; the format
    /// does, because everything else is kept in one channel.
    pub fn open(path: &Path) -> Result<Option<Self>> {
        if hound::WavReader::open(path).map_or(true, |wav| wav.spec() != SPEC) {
            return Ok(None);
        }
        let mut tracks = Self {
            path: path.to_path_buf(),
            mic_heard: false,
            system_heard: false,
        };
        let (mut mic_heard, mut system_heard) = (false, false);
        let heard = |track: &[f32]| track.iter().any(|s| s.abs() >= SILENCE);
        tracks.read(&mut |mic, system| {
            mic_heard |= heard(mic);
            system_heard |= heard(system);
        })?;
        tracks.mic_heard = mic_heard;
        tracks.system_heard = system_heard;
        Ok(Some(tracks))
    }

    pub fn system(&self) -> Result<Vec<f32>> {
        let mut all = Vec::with_capacity(self.len()?);
        self.read(&mut |_, system| all.extend_from_slice(system))?;
        Ok(all)
    }

    /// The microphone without the computer's sound that it also heard.
    pub fn mic(&self) -> Result<Mic> {
        let mut all = Vec::with_capacity(self.len()?);
        let mut canceller = EchoCanceller::default();
        let mut before = Vec::new();
        self.read(&mut |mic, system| {
            before.extend(mic.chunks(LEVEL).map(energy));
            all.extend(canceller.push(mic, system));
        })?;
        let echo = canceller.found();
        all.extend(canceller.finish());
        Ok(Mic {
            samples: all,
            echo,
            before,
        })
    }

    fn len(&self) -> Result<usize> {
        Ok(hound::WavReader::open(&self.path)?.duration() as usize)
    }

    /// Goes through the file a second at a time: a long meeting is big.
    fn read(&self, each: &mut dyn FnMut(&[f32], &[f32])) -> Result<()> {
        let mut reader = hound::WavReader::open(&self.path)?;
        let mut samples = reader.samples::<i16>();
        loop {
            let (mut mic, mut system) = (Vec::with_capacity(STEP), Vec::with_capacity(STEP));
            while mic.len() < STEP {
                let (Some(left), Some(right)) = (samples.next(), samples.next()) else {
                    break;
                };
                let (m, s) = split(left?, right?);
                mic.push(m);
                system.push(s);
            }
            each(&mic, &system);
            if mic.len() < STEP {
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, frames: &[(f32, f32)]) {
        let mut wav = hound::WavWriter::create(path, SPEC).unwrap();
        for (mic, system) in frames {
            let (left, right) = join(*mic, *system);
            wav.write_sample(left).unwrap();
            wav.write_sample(right).unwrap();
        }
        wav.finalize().unwrap();
    }

    #[test]
    fn the_two_tracks_come_back_apart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("call-1.wav");
        // The loudest of both, and a muted microphone under a loud call.
        let frames: Vec<(f32, f32)> = (0..RATE * 2 + 5)
            .map(|i| match i % 4 {
                0 => (1.0, 1.0),
                1 => (0.0, -1.0),
                2 => (0.01, 0.9),
                _ => (-0.5, 0.25),
            })
            .collect();
        write(&path, &frames);
        let tracks = Tracks::open(&path).unwrap().unwrap();
        assert!(tracks.mic_heard && tracks.system_heard);
        let (mic, system) = (tracks.mic().unwrap().samples, tracks.system().unwrap());
        assert_eq!((mic.len(), system.len()), (frames.len(), frames.len()));
        for ((m, s), (mic, system)) in frames.iter().zip(mic.iter().zip(&system)) {
            assert!((m - mic).abs() < 1e-4 && (s - system).abs() < 1e-4);
            assert!(*m != 0.0 || *mic == 0.0, "muted has to stay silent");
        }
    }

    #[test]
    fn measures_how_much_of_the_microphone_was_the_user() {
        let mic = Mic {
            samples: [vec![0.1; RATE], vec![0.5; RATE]].concat(),
            echo: true,
            before: vec![0.25 * LEVEL as f32; 20],
        };
        assert!((mic.share(&mic.samples, 0, 1000) - 0.04).abs() < 1e-3);
        assert!((mic.share(&mic.samples, 1000, 9000) - 1.0).abs() < 1e-3);
        assert_eq!(mic.share(&mic.samples, 9000, 9500), 1.0);
    }

    #[test]
    fn tells_a_track_with_no_sound_and_other_recordings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("call-2.wav");
        write(&path, &[(0.3, 0.0); 500]);
        let tracks = Tracks::open(&path).unwrap().unwrap();
        assert!(tracks.mic_heard && !tracks.system_heard);

        // A call from before, in one track, and a file that isn't a WAV.
        let old = dir.path().join("call-3.wav");
        let spec = hound::WavSpec {
            channels: 1,
            ..SPEC
        };
        let mut wav = hound::WavWriter::create(&old, spec).unwrap();
        wav.write_sample(5_i16).unwrap();
        wav.finalize().unwrap();
        assert!(Tracks::open(&old).unwrap().is_none());
        let other = dir.path().join("sync-1.m4a");
        std::fs::write(&other, "ftyp").unwrap();
        assert!(Tracks::open(&other).unwrap().is_none());
    }
}
