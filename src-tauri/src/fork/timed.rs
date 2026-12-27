//! Transcribes a conversation once, in Handy's usual chunks, and gives each
//! stretch of text to the voice speaking at that time. Before this, every turn
//! was transcribed on its own, and Whisper takes as long for 2 seconds as for
//! 30.
//!
//! A child module of `managers::transcription` (see the `Fork` line there), so
//! it can use the manager's own chunk decoding.

use anyhow::Result;
use log::{info, warn};
use std::time::Instant;
use transcribe_cpp::{TimestampKind, Transcript};

use super::job::MAX_CHUNK_ATTEMPTS;
use super::{
    engine_error, post_process_transcription_text, real_time_factor, BatchContext, ChunkControl,
    TranscriptionManager,
};
use crate::audio_toolkit::chunking::Chunker;
use crate::engine_supervisor::EngineError;
use crate::fork::live::Piece;
use crate::fork::own_voice;
use crate::fork::speakers::SpeakerSegment;
use crate::fork::turns::{self, Turn};
use crate::managers::audio::create_detector;
use crate::settings::{get_settings, TranscribeAcceleratorSetting};

const SAMPLES_PER_MS: usize = 16;
/// Audio handed to the chunker at a time, as in `job.rs`.
const FEED_SAMPLES: usize = 60 * 16_000;

impl TranscriptionManager {
    /// Whether the user and this computer let models use the GPU.
    pub fn may_use_gpu(&self) -> bool {
        !super::transcribe_gpu_disabled_for_host()
            && get_settings(&self.app_handle).transcribe_accelerator
                != TranscribeAcceleratorSetting::Cpu
    }

    /// `samples` (16 kHz) as lines by voice. `on_lines` gets the conversation
    /// so far, and how far into the audio it goes, after each chunk. What was
    /// transcribed while recording (`known`) is reused. A line ends at its next
    /// full stop after each of `interruptions` (ms), when the user spoke.
    /// `None` if `control` stopped it.
    pub fn transcribe_by_voice(
        &self,
        samples: &[f32],
        turns: &[Turn],
        known: Vec<Piece>,
        interruptions: &[i64],
        control: &dyn ChunkControl,
        on_lines: &mut dyn FnMut(&[SpeakerSegment], i64),
    ) -> Result<Option<Vec<SpeakerSegment>>> {
        let started = Instant::now();
        self.touch_activity();
        self.initiate_model_load(false);
        let context = self.batch_context(samples)?;
        // Without times there's no telling who said what in a chunk, so those
        // models still get one stretch of one voice at a time.
        let timed = context.info.capabilities.max_timestamp_kind != TimestampKind::None;
        let known = if timed {
            self.usable(known, samples.len(), &context)
        } else {
            Vec::new()
        };
        let reused = known.last().map_or(0, |p| p.to);
        let stretches: Vec<(usize, usize, Option<i32>)> = if timed {
            vec![(reused, samples.len(), None)]
        } else {
            turns
                .iter()
                .map(|t| {
                    let to = (t.end_ms as usize * SAMPLES_PER_MS).min(samples.len());
                    let from = (t.start_ms as usize * SAMPLES_PER_MS).min(to);
                    (from, to, Some(t.speaker))
                })
                .collect()
        };
        let total: usize = stretches.iter().map(|s| s.1 - s.0).sum();
        let mut done = 0;
        let mut chunks = 0;
        let mut conversation: Vec<SpeakerSegment> = Vec::new();
        for piece in known {
            let start_ms = (piece.from / SAMPLES_PER_MS) as i64;
            let end_ms = (piece.to / SAMPLES_PER_MS) as i64;
            // The same rule as below: nobody speaks in it, so nothing was said.
            if turns
                .iter()
                .any(|t| t.start_ms < end_ms && t.end_ms > start_ms)
            {
                let lines = turns::lines(&piece.transcript, start_ms, end_ms, turns, interruptions);
                turns::append(
                    &mut conversation,
                    polish(lines, &context, &piece.transcript),
                    interruptions,
                );
            }
        }
        if reused > 0 {
            info!("Reusing {}s transcribed while recording", reused / 16_000);
            on_lines(&conversation, (reused / SAMPLES_PER_MS) as i64);
        }
        control.progress(0, total);

        for (from, to, voice) in stretches {
            let backend = context.settings.vad_backend;
            let app_handle = self.app_handle.clone();
            let mut chunker = Chunker::new(Box::new(move || create_detector(backend, &app_handle)));
            let mut pieces = samples[from..to].chunks(FEED_SAMPLES);
            let mut at = from;
            loop {
                if !control.proceed() {
                    return Ok(None);
                }
                let (ready, last) = match pieces.next() {
                    Some(piece) => (chunker.push(piece), false),
                    None => (chunker.finish(), true),
                };
                for chunk in ready {
                    let len = chunk.len();
                    let start_ms = (at / SAMPLES_PER_MS) as i64;
                    let end_ms = ((at + len) / SAMPLES_PER_MS) as i64;
                    at += len;
                    done += len;
                    // Nobody speaks in it: Whisper would make something up.
                    let anyone = turns
                        .iter()
                        .any(|t| t.start_ms < end_ms && t.end_ms > start_ms);
                    if anyone {
                        let Some(transcript) = self.decode_chunk(&context, chunk, control)? else {
                            return Ok(None);
                        };
                        chunks += 1;
                        let lines = match voice {
                            None => {
                                turns::lines(&transcript, start_ms, end_ms, turns, interruptions)
                            }
                            Some(speaker) => vec![SpeakerSegment {
                                start_ms,
                                end_ms,
                                speaker,
                                text: transcript.text.trim().to_string(),
                            }],
                        };
                        turns::append(
                            &mut conversation,
                            polish(lines, &context, &transcript),
                            interruptions,
                        );
                    }
                    on_lines(&conversation, end_ms);
                    control.progress(done, total);
                }
                if last {
                    break;
                }
            }
        }

        let elapsed = started.elapsed().as_secs_f64();
        let audio = total as f64 / 16_000.0;
        info!(
            "Transcribed {audio:.0}s of conversation in {chunks} chunks in {elapsed:.1}s ({:.1}x real time, {})",
            real_time_factor(audio, elapsed),
            if timed { "timestamps" } else { "turn by turn" }
        );
        Ok(Some(conversation))
    }

    /// Pieces of `samples` as one line per phrase, all of voice 0.
    pub fn phrases(&self, pieces: &[Piece], samples: &[f32]) -> Result<Vec<SpeakerSegment>> {
        let context = self.batch_context(samples)?;
        Ok(pieces
            .iter()
            .flat_map(|piece| {
                let start_ms = (piece.from / SAMPLES_PER_MS) as i64;
                let end_ms = (piece.to / SAMPLES_PER_MS) as i64;
                let phrases = own_voice::phrases(&piece.transcript, start_ms, end_ms, 0);
                polish(phrases, &context, &piece.transcript)
            })
            .filter(|phrase| !phrase.text.trim().is_empty())
            .collect())
    }

    /// One chunk, tried again when a dictation's cancel interrupts it, as in
    /// `transcribe_in_chunks`.
    fn decode_chunk(
        &self,
        context: &BatchContext,
        chunk: Vec<f32>,
        control: &dyn ChunkControl,
    ) -> Result<Option<Transcript>> {
        let mut attempts = 0;
        loop {
            if !control.proceed() {
                return Ok(None);
            }
            attempts += 1;
            let mark = self.engine.cancel_mark();
            let options = &context.setup.run_options;
            match self.run_batch(mark, chunk.clone(), options, &context.active_model) {
                Ok(transcript) => return Ok(Some(transcript)),
                Err(EngineError::Cancelled) if attempts < MAX_CHUNK_ATTEMPTS => {
                    warn!("A conversation chunk was cancelled; trying it again");
                }
                Err(e) => return Err(engine_error(e)),
            }
        }
    }
}

/// The user's custom words, filler words and so on, line by line.
fn polish(
    lines: Vec<SpeakerSegment>,
    context: &BatchContext,
    transcript: &Transcript,
) -> Vec<SpeakerSegment> {
    let language = context
        .setup
        .output_language(&context.settings, transcript.language.clone());
    lines
        .into_iter()
        // `run_batch` empties a transcript that only repeats the custom words.
        .filter(|_| !transcript.text.trim().is_empty())
        .map(|mut line| {
            line.text = post_process_transcription_text(
                std::mem::take(&mut line.text),
                &context.settings,
                context.setup.custom_words_prompted(),
                &language,
                &context.setup.languages,
            );
            line
        })
        .collect()
}
