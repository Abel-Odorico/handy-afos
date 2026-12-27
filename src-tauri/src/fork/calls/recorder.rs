//! Records a call to a WAV: the microphone through Handy's recorder library,
//! in a stream of its own so dictation keeps working, plus the computer's
//! sound, each in its own track. Either source can fail and come back without ending the recording.

#[cfg(not(target_os = "macos"))]
use anyhow::anyhow;
use anyhow::Result;
use handy_recorder::{AudioChunk, Recorder, RecorderConfig, Sink};
use log::{info, warn};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use super::echo::EchoCanceller;
use super::mixer::{Mixer, PREBUFFER, RATE};
use super::tracks;
use super::voice::{Verdict, VoiceGate};

const TICK: Duration = Duration::from_millis(100);
/// What the mixer still holds when the recording stops.
const TAIL_MS: u64 = (PREBUFFER * 1000 / RATE) as u64;
const REOPEN_EVERY: Duration = Duration::from_secs(3);
/// How often the file is made readable, in case Handy quits mid-call.
const FLUSH_EVERY: Duration = Duration::from_secs(5);

/// Collects the microphone between ticks.
struct MicSink(Arc<Mutex<Vec<(Instant, Vec<f32>)>>>);

impl Sink for MicSink {
    fn process_chunk(&mut self, chunk: AudioChunk<'_>) {
        if let Ok(mut samples) = self.0.lock() {
            samples.push((Instant::now(), chunk.samples[..chunk.valid_frames].to_vec()));
        }
    }
}

struct Mic {
    _recorder: Recorder<MicSink>,
    samples: Arc<Mutex<Vec<(Instant, Vec<f32>)>>>,
    failed: Arc<AtomicBool>,
}

impl Mic {
    /// `name` is the microphone picked in Handy; without it, the default one.
    fn open(name: Option<&str>) -> Result<Self> {
        let device = name.and_then(|name| {
            handy_recorder::list_input_devices()
                .ok()?
                .into_iter()
                .find(|d| d.name == name)
                .map(|d| d.id)
        });
        let failed = Arc::new(AtomicBool::new(false));
        let on_failure = Arc::clone(&failed);
        let recorder = Recorder::open_with_failure_handler(
            RecorderConfig {
                device,
                ..RecorderConfig::speech()
            },
            move |error| {
                warn!("Call recording lost the microphone: {error}");
                on_failure.store(true, Ordering::Release);
            },
        )?;
        let samples = Arc::new(Mutex::new(Vec::new()));
        recorder
            .start(MicSink(Arc::clone(&samples)))
            .map_err(handy_recorder::Error::from)?;
        Ok(Self {
            _recorder: recorder,
            samples,
            failed,
        })
    }
}

/// The computer's sound at 16 kHz, reopened when it stops or changes rate.
#[cfg(target_os = "macos")]
struct System {
    tap: super::macos::SystemTap,
    resampler: super::mixer::ToSpeechRate,
    callbacks: u64,
    last_callback: Instant,
    opened: Instant,
}

#[cfg(target_os = "macos")]
impl System {
    fn open() -> Result<Self> {
        let tap = super::macos::SystemTap::open()?;
        Ok(Self {
            resampler: super::mixer::ToSpeechRate::new(tap.rate)?,
            tap,
            callbacks: 0,
            last_callback: Instant::now(),
            opened: Instant::now(),
        })
    }

    fn read(&mut self) -> Result<Vec<f32>> {
        let callbacks = self.tap.callbacks();
        if callbacks != self.callbacks {
            self.callbacks = callbacks;
            self.last_callback = Instant::now();
        }
        let samples = self.tap.read();
        self.resampler.push(&samples)
    }

    /// `heard`: any sound came through since the recording started. A tap
    /// opened before the user allows it stays silent, so until then it is
    /// opened again now and then.
    fn needs_reopen(&self, heard: bool) -> bool {
        (self.callbacks > 0 && self.last_callback.elapsed() > Duration::from_secs(5))
            || (!heard && self.opened.elapsed() > Duration::from_secs(15))
            || self.tap.rate_changed()
    }
}

#[cfg(not(target_os = "macos"))]
struct System;

#[cfg(not(target_os = "macos"))]
impl System {
    fn open() -> Result<Self> {
        Err(anyhow!("Only available on macOS"))
    }
    fn read(&mut self) -> Result<Vec<f32>> {
        Ok(Vec::new())
    }
    fn needs_reopen(&self, _heard: bool) -> bool {
        false
    }
}

/// Opens and closes the computer's sound away from the recording loop: macOS
/// can hold the call for minutes while it asks for permission, and the
/// microphone must not wait for that.
#[derive(Default)]
struct SystemSource {
    system: Option<System>,
    opening: Option<mpsc::Receiver<Result<System>>>,
    last_try: Option<Instant>,
}

impl SystemSource {
    /// `heard`: any sound came through since the recording started.
    fn read(&mut self, heard: bool) -> Vec<f32> {
        if let Some(opening) = &self.opening {
            match opening.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return Vec::new(),
                Ok(Ok(system)) => self.system = Some(system),
                Ok(Err(e)) => warn!("Call recording has no computer sound: {e}"),
                Err(mpsc::TryRecvError::Disconnected) => {}
            }
            self.opening = None;
        }
        let samples = match self.system.as_mut().map(System::read) {
            Some(Ok(samples)) => samples,
            Some(Err(e)) => {
                warn!("Call recording lost the computer's sound: {e}");
                self.close();
                Vec::new()
            }
            None => Vec::new(),
        };
        let due = self.last_try.is_none_or(|t| t.elapsed() >= REOPEN_EVERY);
        if due && self.system.as_ref().is_none_or(|s| s.needs_reopen(heard)) {
            self.close();
            self.last_try = Some(Instant::now());
            let (sender, receiver) = mpsc::channel();
            self.opening = Some(receiver);
            // If the recording ends first, the send fails and drops the tap.
            std::thread::spawn(move || {
                let _ = sender.send(System::open());
            });
        }
        samples
    }

    fn close(&mut self) {
        if let Some(system) = self.system.take() {
            std::thread::spawn(move || {
                let _closed_here = system;
            });
        }
    }
}

impl Drop for SystemSource {
    fn drop(&mut self) {
        self.close();
    }
}

pub struct Recorded {
    /// Whether the computer's sound was ever heard, or only the microphone.
    pub system_heard: bool,
    /// Whether the microphone was ever kept with any sound in it.
    pub mic_heard: bool,
}

/// Records into `path` until `stop`. An error means nothing was recorded.
/// The microphone is written only where `verdicts` allow it (see `voice.rs`).
/// `on_audio` gets the audio to transcribe meanwhile: the microphone, cleaned
/// of the computer's sound and so a few seconds behind, and the computer.
pub fn record(
    path: &Path,
    mic_name: Option<&str>,
    stop: &AtomicBool,
    verdicts: &mpsc::Receiver<Verdict>,
    on_audio: &mut dyn FnMut(&[f32], &[f32]),
) -> Result<Recorded> {
    let mut mic = Some(Mic::open(mic_name)?);
    let mut system = SystemSource::default();
    let mut wav = hound::WavWriter::create(path, tracks::SPEC)?;

    let mut mixer = Mixer::default();
    let mut echo = EchoCanceller::default();
    let mut gate = VoiceGate::default();
    let started = Instant::now();
    let mut last_open = started;
    let mut last_flush = started;
    loop {
        let stopping = stop.load(Ordering::Acquire);
        if let Some(mic) = &mic {
            let samples = mic
                .samples
                .lock()
                .map(|mut s| std::mem::take(&mut *s))
                .unwrap_or_default();
            for (arrived, samples) in samples {
                gate.push(arrived, samples);
            }
        }
        for verdict in verdicts.try_iter() {
            gate.verdict(verdict);
        }
        let checked = gate.drain(Instant::now());
        mixer.push_mic(&checked, gate.held());
        let samples = system.read(mixer.system_heard());
        mixer.push_system(&samples);
        let (own, computer) = mixer
            .take_until(started.elapsed().as_millis() as u64 + if stopping { TAIL_MS } else { 0 });
        on_audio(&echo.push(&own, &computer), &computer);
        let written = own.iter().zip(&computer).try_for_each(|(mic, system)| {
            let (left, right) = tracks::join(*mic, *system);
            wav.write_sample(left)?;
            wav.write_sample(right)
        });
        if let Err(e) = written {
            // Most likely a full disk: keep what was recorded so far.
            warn!("Call recording stopped early: {e}");
            break;
        }
        if stopping {
            break;
        }

        if last_flush.elapsed() >= FLUSH_EVERY {
            last_flush = Instant::now();
            if let Err(e) = wav.flush() {
                warn!("Call recording stopped early: {e}");
                break;
            }
        }
        if last_open.elapsed() >= REOPEN_EVERY {
            if mic
                .as_ref()
                .map_or(true, |m| m.failed.load(Ordering::Acquire))
            {
                last_open = Instant::now();
                drop(mic.take());
                mic = Mic::open(mic_name).ok();
            }
        }
        std::thread::sleep(TICK);
    }
    on_audio(&echo.finish(), &[]);
    let system_heard = mixer.system_heard();
    let (mic_level, system_level) = mixer.levels();
    if let Err(e) = wav.finalize() {
        warn!("Call recording was not closed cleanly: {e}");
    }
    info!(
        "Recorded a call of {:?}; computer sound heard: {system_heard}; \
         microphone at {mic_level:.0} dB, computer at {system_level:.0} dB",
        started.elapsed()
    );
    Ok(Recorded {
        system_heard,
        mic_heard: mixer.mic_heard(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// macOS may hold the first tap for minutes; the recording loop calls
    /// this ten times a second and must never wait for it.
    #[test]
    fn reading_the_computers_sound_never_blocks() {
        let mut source = SystemSource::default();
        for _ in 0..5 {
            let before = Instant::now();
            source.read(false);
            assert!(before.elapsed() < Duration::from_millis(500));
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}
