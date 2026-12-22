//! A copy on disk of a dictation while it is being recorded. Handy only keeps
//! it in memory until it ends, so a long one would be lost if the app closed.

use anyhow::Result;
use log::warn;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const RATE: usize = 16_000;
/// Shorter dictations never touch the disk: they are quickly said again.
pub const KEEP_FROM: usize = 30 * RATE;
/// How often the file is made readable, in case Handy quits.
const FLUSH_EVERY: Duration = Duration::from_secs(5);

type Writer = hound::WavWriter<std::io::BufWriter<std::fs::File>>;

pub struct Backup {
    sender: mpsc::Sender<Vec<f32>>,
    writer: JoinHandle<usize>,
    path: PathBuf,
}

impl Backup {
    /// `on_file` runs once, right before the file is created.
    pub fn start(path: PathBuf, on_file: impl FnOnce() + Send + 'static) -> Self {
        let (sender, frames) = mpsc::channel();
        let target = path.clone();
        let writer = std::thread::spawn(move || write(&target, &frames, on_file));
        Self {
            sender,
            writer,
            path,
        }
    }

    pub fn push(&self, frame: &[f32]) {
        let _ = self.sender.send(frame.to_vec());
    }

    /// Closes the file. Returns it, if there is one, and how many samples
    /// were recorded.
    pub fn close(self) -> (Option<PathBuf>, usize) {
        drop(self.sender);
        let samples = self.writer.join().unwrap_or(0);
        (self.path.is_file().then_some(self.path), samples)
    }
}

fn write(path: &Path, frames: &mpsc::Receiver<Vec<f32>>, on_file: impl FnOnce()) -> usize {
    let mut on_file = Some(on_file);
    let mut waiting: Vec<f32> = Vec::new();
    let mut wav: Option<Writer> = None;
    let mut samples = 0;
    let mut broken = false;
    let mut last_flush = Instant::now();
    loop {
        match frames.recv_timeout(FLUSH_EVERY) {
            Ok(frame) => {
                samples += frame.len();
                if !broken {
                    waiting.extend(frame);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if samples < KEEP_FROM || last_flush.elapsed() < FLUSH_EVERY {
            continue;
        }
        last_flush = Instant::now();
        if let Some(on_file) = on_file.take() {
            on_file();
        }
        if let Err(e) = append(&mut wav, path, &mut waiting) {
            // Most likely a full disk. The recording itself goes on.
            warn!("The dictation's copy on disk stopped: {e}");
            broken = true;
            waiting = Vec::new();
        }
    }
    if let Some(mut open) = wav {
        let last: Result<()> = std::mem::take(&mut waiting)
            .into_iter()
            .try_for_each(|s| open.write_sample(to_i16(s)))
            .and_then(|()| open.finalize())
            .map_err(Into::into);
        if let Err(e) = last {
            warn!("The dictation's copy on disk was not closed cleanly: {e}");
        }
    }
    samples
}

fn append(wav: &mut Option<Writer>, path: &Path, waiting: &mut Vec<f32>) -> Result<()> {
    let open = match wav {
        Some(open) => open,
        None => wav.insert(hound::WavWriter::create(
            path,
            hound::WavSpec {
                channels: 1,
                sample_rate: RATE as u32,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )?),
    };
    for sample in waiting.drain(..) {
        open.write_sample(to_i16(sample))?;
    }
    open.flush()?;
    Ok(())
}

fn to_i16(sample: f32) -> i16 {
    (sample * i16::MAX as f32) as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_dictation_never_reaches_the_disk() {
        let dir = tempfile::tempdir().unwrap();
        let backup = Backup::start(dir.path().join("a.wav"), || panic!("no file expected"));
        backup.push(&[0.1; RATE]);
        assert_eq!(backup.close(), (None, RATE));
    }

    #[test]
    fn a_long_one_is_readable_while_it_is_still_being_recorded() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.wav");
        let backup = Backup::start(path.clone(), || {});
        for _ in 0..40 {
            backup.push(&[0.1; RATE]);
        }
        // Without closing it, as when the app is killed.
        std::thread::sleep(FLUSH_EVERY + Duration::from_millis(1500));
        let killed = hound::WavReader::open(&path).unwrap().duration() as usize;
        assert!(killed >= KEEP_FROM, "{killed} samples on disk");
        backup.push(&[0.1; RATE]);
        let (file, samples) = backup.close();
        assert_eq!(samples, 41 * RATE);
        let kept = hound::WavReader::open(file.unwrap()).unwrap().duration();
        assert_eq!(kept as usize, 41 * RATE);
    }
}
