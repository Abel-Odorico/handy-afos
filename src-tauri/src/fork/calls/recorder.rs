//! Records a call to a WAV: the microphone through Handy's recorder library,
//! in a stream of its own so dictation keeps working, plus the computer's
//! sound. Either source can fail and come back without ending the recording.

use anyhow::{anyhow, Result};
use handy_recorder::{AudioChunk, Recorder, RecorderConfig, Sink};
use log::{info, warn};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::mixer::{Mixer, RATE};

const TICK: Duration = Duration::from_millis(100);
const REOPEN_EVERY: Duration = Duration::from_secs(3);
/// How often the file is made readable, in case Handy quits mid-call.
const FLUSH_EVERY: Duration = Duration::from_secs(5);

/// Collects the microphone between ticks.
struct MicSink(Arc<Mutex<Vec<f32>>>);

impl Sink for MicSink {
    fn process_chunk(&mut self, chunk: AudioChunk<'_>) {
        if let Ok(mut samples) = self.0.lock() {
            samples.extend_from_slice(&chunk.samples[..chunk.valid_frames]);
        }
    }
}

struct Mic {
    _recorder: Recorder<MicSink>,
    samples: Arc<Mutex<Vec<f32>>>,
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
        self.last_callback.elapsed() > Duration::from_secs(5)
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

pub struct Recorded {
    /// Whether the computer's sound was ever heard, or only the microphone.
    pub system_heard: bool,
}

/// Records into `path` until `stop`. An error means nothing was recorded.
pub fn record(path: &Path, mic_name: Option<&str>, stop: &AtomicBool) -> Result<Recorded> {
    let mut mic = Mic::open(mic_name)
        .map_err(|e| warn!("Call recording has no microphone: {e}"))
        .ok();
    let mut system = System::open()
        .map_err(|e| warn!("Call recording has no computer sound: {e}"))
        .ok();
    if mic.is_none() && system.is_none() {
        return Err(anyhow!("Could not open the microphone"));
    }
    let mut wav = hound::WavWriter::create(
        path,
        hound::WavSpec {
            channels: 1,
            sample_rate: RATE as u32,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )?;

    let mut mixer = Mixer::default();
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
            mixer.push_mic(&samples);
        }
        match system.as_mut().map(System::read) {
            Some(Ok(samples)) => mixer.push_system(&samples),
            Some(Err(e)) => {
                warn!("Call recording lost the computer's sound: {e}");
                system = None;
            }
            None => {}
        }
        let written = mixer
            .take_until(started.elapsed().as_millis() as u64)
            .into_iter()
            .try_for_each(|s| wav.write_sample((s * i16::MAX as f32) as i16));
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
            if system.as_ref().map_or(cfg!(target_os = "macos"), |s| {
                s.needs_reopen(mixer.system_heard())
            }) {
                last_open = Instant::now();
                drop(system.take());
                system = System::open().ok();
            }
        }
        std::thread::sleep(TICK);
    }
    let system_heard = mixer.system_heard();
    if let Err(e) = wav.finalize() {
        warn!("Call recording was not closed cleanly: {e}");
    }
    info!(
        "Recorded a call of {:?}; computer sound heard: {system_heard}",
        started.elapsed()
    );
    Ok(Recorded { system_heard })
}
