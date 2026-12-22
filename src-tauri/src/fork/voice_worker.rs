//! Finding who speaks when, in a process of its own, like Handy's
//! transcription (`engine_supervisor`): it uses the GPU when it can, and a GPU
//! driver that crashes or hangs takes only this process down. The recording is
//! then done again on the CPU.
//!
//! The app sends the audio piece by piece (a `u32` byte count, then `f32`
//! samples; an empty piece ends it) and gets text lines back: `ready <device>`,
//! `next` after each piece, `turn <start ms> <end ms> <voice>`, `done`, or
//! `error <message>`.

use anyhow::{anyhow, bail, Result};
use log::{info, warn};
use std::ffi::OsString;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;
use transcribe_cpp::{
    Backend, BackendMask, DiarizeOptions, DiarizeSessionOptions, Model, ModelOptions,
};

use super::turns::Turn;
use crate::engine_supervisor::fork as engine;

/// Hidden first argument that turns the executable into this worker.
const FLAG: &str = "--fork-voice-worker";
const CPU_ONLY_FLAG: &str = "--cpu-only";
/// Audio per piece: the unit of progress, of pausing and of stopping.
const PIECE_SAMPLES: usize = 30 * 16_000;
/// Without an answer for this long, the worker hangs. The first start on a Mac
/// compiles the GPU code, which takes ~15 s.
const GPU_TIMEOUT: Duration = Duration::from_secs(90);
const CPU_TIMEOUT: Duration = Duration::from_secs(300);

/// Who speaks when in 16 kHz mono `samples`, as the model tells it. `step`
/// gets the samples done, before each piece, and stops it with an error.
pub fn diarize(
    model: &Path,
    samples: &[f32],
    gpu: bool,
    step: &mut dyn FnMut(usize) -> Result<()>,
) -> Result<Vec<Turn>> {
    if gpu {
        match attempt(model, samples, true, step) {
            Err(Failed::Worker(e)) => {
                warn!("Voice separation failed with the GPU, trying the CPU: {e:#}")
            }
            Err(Failed::Stopped(e)) => return Err(e),
            Ok(turns) => return Ok(turns),
        }
    }
    attempt(model, samples, false, step).map_err(|e| match e {
        Failed::Worker(e) | Failed::Stopped(e) => e,
    })
}

enum Failed {
    /// `step` said to stop.
    Stopped(anyhow::Error),
    Worker(anyhow::Error),
}

impl<E: Into<anyhow::Error>> From<E> for Failed {
    fn from(e: E) -> Self {
        Failed::Worker(e.into())
    }
}

/// Ends the worker however the separation ends.
struct Worker(Child);

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn attempt(
    model: &Path,
    samples: &[f32],
    gpu: bool,
    step: &mut dyn FnMut(usize) -> Result<()>,
) -> Result<Vec<Turn>, Failed> {
    step(0).map_err(Failed::Stopped)?;
    let mut command = Command::new(engine::worker_exe()?);
    command.arg(FLAG).arg(model);
    if !gpu {
        command.arg(CPU_ONLY_FLAG);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut worker = Worker(
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let (Some(mut stdin), Some(stdout)) = (worker.0.stdin.take(), worker.0.stdout.take()) else {
        return Err(anyhow!("the worker has no pipes").into());
    };
    let (lines, answers) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if lines.send(line).is_err() {
                break;
            }
        }
    });
    let timeout = if gpu { GPU_TIMEOUT } else { CPU_TIMEOUT };
    let answer = || -> Result<String> {
        let line = answers.recv_timeout(timeout).map_err(|e| match e {
            mpsc::RecvTimeoutError::Timeout => anyhow!("the worker stopped answering"),
            mpsc::RecvTimeoutError::Disconnected => anyhow!("the worker crashed"),
        })?;
        match line.strip_prefix("error ") {
            Some(message) => bail!("{message}"),
            None => Ok(line),
        }
    };

    let ready = answer()?;
    info!(
        "Separating voices on {}",
        ready.strip_prefix("ready ").unwrap_or(&ready)
    );
    for (i, piece) in samples.chunks(PIECE_SAMPLES).enumerate() {
        step(i * PIECE_SAMPLES).map_err(Failed::Stopped)?;
        send(&mut stdin, piece)?;
        answer()?;
    }
    step(samples.len()).map_err(Failed::Stopped)?;
    send(&mut stdin, &[])?;
    let mut turns = Vec::new();
    loop {
        let line = answer()?;
        if line == "done" {
            return Ok(turns);
        }
        turns.push(parse_turn(&line).ok_or_else(|| anyhow!("unexpected answer: {line}"))?);
    }
}

fn send(stdin: &mut impl Write, piece: &[f32]) -> io::Result<()> {
    let mut frame = Vec::with_capacity(4 + piece.len() * 4);
    frame.extend_from_slice(&((piece.len() * 4) as u32).to_le_bytes());
    for sample in piece {
        frame.extend_from_slice(&sample.to_le_bytes());
    }
    stdin.write_all(&frame)?;
    stdin.flush()
}

fn parse_turn(line: &str) -> Option<Turn> {
    let mut fields = line.strip_prefix("turn ")?.split(' ');
    Some(Turn {
        start_ms: fields.next()?.parse().ok()?,
        end_ms: fields.next()?.parse().ok()?,
        speaker: fields.next()?.parse().ok()?,
    })
}

/// Runs the worker if this process was started as one, and returns its exit
/// code. Called from `main` before anything else of the app starts.
pub fn run_if_worker() -> Option<i32> {
    let mut args = std::env::args_os().skip(1);
    if args.next()? != FLAG {
        return None;
    }
    let model = PathBuf::from(args.next()?);
    let cpu_only = args.any(|a: OsString| a == CPU_ONLY_FLAG);
    let mut out = match engine::claim_worker_process() {
        Ok(out) => out,
        Err(_) => return Some(2),
    };
    Some(match serve(&model, cpu_only, &mut out) {
        Ok(()) => 0,
        Err(e) => {
            let message = format!("{e:#}").replace('\n', " ");
            let _ = writeln!(out, "error {message}");
            1
        }
    })
}

fn serve(model: &Path, cpu_only: bool, out: &mut impl Write) -> Result<()> {
    if cpu_only {
        transcribe_cpp::init_backends_with(None::<&Path>, BackendMask::CPU)?;
    } else {
        transcribe_cpp::init_backends_default()?;
    }
    let model = Model::load_with(
        model,
        &ModelOptions {
            backend: if cpu_only {
                Backend::Cpu
            } else {
                Backend::Auto
            },
            device: None,
            ..Default::default()
        },
    )?;
    // Half the cores: the fast ones on a Mac, and the rest stay free.
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut session = model.diarize_session_with(&DiarizeSessionOptions {
        n_threads: (cores / 2).clamp(2, 8) as i32,
    })?;
    let mut stream = session.stream(&DiarizeOptions::default())?;
    writeln!(out, "ready {}", model.backend())?;

    let mut input = BufReader::new(io::stdin().lock());
    loop {
        let mut len = [0u8; 4];
        // The app closing the pipe ends this process too.
        input.read_exact(&mut len)?;
        let len = u32::from_le_bytes(len) as usize;
        if len > PIECE_SAMPLES * 4 {
            bail!("a piece of {len} bytes is too large");
        }
        if len == 0 {
            break;
        }
        let mut bytes = vec![0u8; len];
        input.read_exact(&mut bytes)?;
        let piece: Vec<f32> = bytes
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect();
        stream.feed(&piece)?;
        writeln!(out, "next")?;
    }
    for s in stream.flush()?.segments {
        writeln!(out, "turn {} {} {}", s.t0_ms, s.t1_ms, s.speaker_id - 1)?;
    }
    writeln!(out, "done")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fork::turns;
    use std::time::Instant;

    #[test]
    fn a_turn_is_read_back() {
        assert_eq!(
            parse_turn("turn 120 4500 2"),
            Some(Turn {
                start_ms: 120,
                end_ms: 4500,
                speaker: 2
            })
        );
        assert_eq!(parse_turn("turn 120"), None);
        assert_eq!(parse_turn("next"), None);
    }

    /// Runs the real model: set FORK_VOICE_MODEL to its file, FORK_VOICE_WAV to
    /// a recording with several people, and HANDY_TRANSCRIBE_WORKER_EXE to a
    /// built app.
    #[test]
    #[ignore]
    fn finds_several_voices_in_a_real_recording() {
        let var = |name| PathBuf::from(std::env::var(name).unwrap());
        let samples = crate::audio_toolkit::decode_audio_file(&var("FORK_VOICE_WAV")).unwrap();
        let started = Instant::now();
        let raw = diarize(&var("FORK_VOICE_MODEL"), &samples, true, &mut |_| Ok(())).unwrap();
        let turns = turns::tidy(raw, samples.len() as i64 / 16);
        let voices = turns.iter().map(|t| t.speaker).max().unwrap() + 1;
        println!(
            "{voices} voices, {} turns, {:.1}s for {}s of audio",
            turns.len(),
            started.elapsed().as_secs_f64(),
            samples.len() / 16_000
        );
        for t in &turns {
            println!(
                "{:.2} {:.2} {}",
                t.start_ms as f64 / 1e3,
                t.end_ms as f64 / 1e3,
                t.speaker
            );
        }
        assert!(voices >= 2);

        // Stopping comes out as the error that asked for it.
        let stopped = diarize(&var("FORK_VOICE_MODEL"), &samples, true, &mut |done| {
            if done > 0 {
                bail!("stop")
            }
            Ok(())
        });
        assert_eq!(stopped.unwrap_err().to_string(), "stop");
    }
}
