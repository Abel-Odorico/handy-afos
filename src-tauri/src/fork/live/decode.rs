//! Transcribes a recording piece by piece while it is still being made, and
//! whatever is left of it afterwards.
//!
//! A child module of `managers::transcription` (see the `Fork` line there), so
//! it can use the manager's own chunk decoding.

use anyhow::Result;
use log::{debug, info, warn};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use tauri::AppHandle;
use transcribe_cpp::Transcript;

use super::job::MAX_CHUNK_ATTEMPTS;
use super::{
    agreed_language, engine_error, post_process_transcription_text, BatchContext, ChunkControl,
    RunSetup, Transcription, TranscriptionManager,
};
use crate::audio_toolkit::chunking::Chunker;
use crate::audio_toolkit::SpeechScorer;
use crate::engine_supervisor::{CancelMark, EngineError};
use crate::fork::live::{self, Piece};
use crate::fork::own_voice::Speech;
use crate::managers::audio::create_detector;
use crate::settings::{get_settings, AppSettings};

const RATE: usize = 16_000;
/// Audio handed to the chunker at a time, as in `job.rs`.
const FEED_SAMPLES: usize = 60 * RATE;
/// How long to wait for audio before looking at the preview again.
pub(super) const IDLE: Duration = Duration::from_millis(300);
/// The least time between two previews of the piece being spoken.
const PREVIEW_EVERY: Duration = Duration::from_secs(3);
/// Speech shorter than this in a whole piece is noise, and Whisper would make
/// something up from it.
const MIN_SPEECH: usize = RATE / 4;

/// What a transcription was made with. Pieces made otherwise aren't reused.
fn made_with(settings: &AppSettings, model: &str) -> String {
    format!(
        "{model}|{}|{}|{}|{}",
        settings.selected_language,
        settings.spoken_languages.join(","),
        settings.translate_to_english,
        settings.custom_words.join(",")
    )
}

/// A transcript's text with the user's custom words, filler words and so on.
fn finished_text(settings: &AppSettings, setup: &RunSetup, transcript: &Transcript) -> String {
    let language = setup.output_language(settings, transcript.language.clone());
    post_process_transcription_text(
        transcript.text.clone(),
        settings,
        setup.custom_words_prompted(),
        &language,
        &setup.languages,
    )
    .trim()
    .to_string()
}

pub(super) fn shown_text(
    tm: &TranscriptionManager,
    setup: &RunSetup,
    transcript: &Transcript,
) -> String {
    finished_text(&get_settings(&tm.app_handle), setup, transcript)
}

/// Paces the preview of the words not yet in a piece: only while someone is
/// looking, and never more than about a third of the computer's time.
pub(super) struct Preview {
    last: Instant,
    cost: Duration,
    /// Samples there were at the last one.
    seen: usize,
    broken: bool,
}

impl Preview {
    pub(super) fn new() -> Self {
        Self {
            last: Instant::now(),
            cost: Duration::ZERO,
            seen: 0,
            broken: false,
        }
    }

    fn due(&self, samples: usize) -> bool {
        !self.broken
            && samples >= self.seen + RATE
            && self.last.elapsed() >= PREVIEW_EVERY.max(self.cost * 2)
            && live::is_watched()
    }

    /// The text of `pending`, if it's time for it. A failure only ends the
    /// previews: the same audio is transcribed again as a piece.
    pub(super) fn run(
        &mut self,
        samples: usize,
        pending: &[f32],
        decode: impl FnOnce(Vec<f32>) -> Result<String, EngineError>,
    ) -> Option<String> {
        if pending.len() < RATE || !self.due(samples) {
            return None;
        }
        let started = Instant::now();
        let text = decode(pending.to_vec());
        self.cost = started.elapsed();
        self.last = Instant::now();
        self.seen = samples;
        match text {
            Ok(text) => Some(text),
            Err(EngineError::Cancelled) => None,
            Err(e) => {
                warn!("No more live previews: {e}");
                self.broken = true;
                None
            }
        }
    }
}

/// Follows a dictation's chunks as Handy decodes them (`chunked.rs`): keeps
/// each one and shows it.
pub(super) struct Watch {
    app: AppHandle,
    recording: live::Recording,
    model: String,
    at: usize,
    pub(super) preview: Preview,
}

impl Watch {
    /// `None` when there's no dictation to follow.
    pub(super) fn dictation(app: &AppHandle, model: &str) -> Option<Self> {
        Some(Self {
            app: app.clone(),
            recording: live::current_dictation()?,
            model: model.to_string(),
            at: 0,
            preview: Preview::new(),
        })
    }

    pub(super) fn chunk(&mut self, len: usize, setup: &RunSetup, transcript: &Transcript) {
        let settings = get_settings(&self.app);
        let from = self.at;
        self.at += len;
        let piece = Piece {
            from,
            to: self.at,
            made_with: made_with(&settings, &self.model),
            transcript: transcript.clone(),
        };
        let text = finished_text(&settings, setup, transcript);
        self.recording.piece(&self.app, &piece, text);
    }

    pub(super) fn show_preview(&self, text: String) {
        self.recording.preview(&self.app, text);
    }
}

/// Cuts audio into pieces and transcribes them, yielding to dictation.
struct Pieces<'a> {
    tm: &'a TranscriptionManager,
    control: &'a dyn ChunkControl,
    chunker: Chunker,
    speech: Option<Box<dyn SpeechScorer>>,
    context: Option<BatchContext>,
    at: usize,
    /// Whether to transcribe only the speech (see [`Speech`]).
    sparse: bool,
}

impl<'a> Pieces<'a> {
    fn new(
        tm: &'a TranscriptionManager,
        control: &'a dyn ChunkControl,
        at: usize,
        sparse: bool,
    ) -> Self {
        let backend = get_settings(&tm.app_handle).vad_backend;
        let app = tm.app_handle.clone();
        Self {
            tm,
            control,
            chunker: Chunker::new(Box::new(move || create_detector(backend, &app))),
            speech: create_detector(backend, &tm.app_handle)
                .inspect_err(|e| warn!("Can't tell speech from silence: {e:#}"))
                .ok(),
            context: None,
            at,
            sparse,
        }
    }

    /// Transcribes `chunks`. `false` if `control` stopped it.
    fn decode(
        &mut self,
        chunks: Vec<Vec<f32>>,
        on_piece: &mut dyn FnMut(Piece, String),
    ) -> Result<bool> {
        for chunk in chunks {
            let (from, to) = (self.at, self.at + chunk.len());
            let transcript = if self.has_speech(&chunk) {
                match self.run(chunk)? {
                    Some(transcript) => transcript,
                    None => return Ok(false),
                }
            } else {
                Transcript::default()
            };
            self.at = to;
            let settings = get_settings(&self.tm.app_handle);
            let (model, text) = match &self.context {
                Some(c) => (
                    c.active_model.clone(),
                    finished_text(&c.settings, &c.setup, &transcript),
                ),
                None => (settings.selected_model.clone(), String::new()),
            };
            let piece = Piece {
                from,
                to,
                made_with: made_with(&settings, &model),
                transcript,
            };
            on_piece(piece, text);
        }
        Ok(true)
    }

    /// Whether each frame of `chunk` has speech, and a frame's length.
    fn speaks(&mut self, chunk: &[f32]) -> Option<(Vec<bool>, usize)> {
        let scorer = self.speech.as_mut()?;
        let frame = scorer.frame_samples();
        let probs = scorer.score(&chunk[..chunk.len() / frame * frame]).ok()?;
        Some((probs.iter().map(|p| *p >= 0.5).collect(), frame))
    }

    fn has_speech(&mut self, chunk: &[f32]) -> bool {
        self.speaks(chunk).is_none_or(|(speaks, frame)| {
            speaks.iter().filter(|s| **s).count() * frame >= MIN_SPEECH
        })
    }

    /// One piece, tried again when a dictation's cancel interrupts it.
    fn run(&mut self, chunk: Vec<f32>) -> Result<Option<Transcript>> {
        let mut attempts = 0;
        loop {
            if !self.control.proceed() {
                return Ok(None);
            }
            attempts += 1;
            let mark = self.tm.engine.cancel_mark();
            match self.run_once(mark, chunk.clone())? {
                Ok(transcript) => return Ok(Some(transcript)),
                Err(EngineError::Cancelled) if attempts < MAX_CHUNK_ATTEMPTS => {
                    warn!("A piece was cancelled; trying it again");
                }
                Err(e) => return Err(engine_error(e)),
            }
        }
    }

    fn run_once(
        &mut self,
        mark: CancelMark,
        chunk: Vec<f32>,
    ) -> Result<Result<Transcript, EngineError>> {
        self.tm.touch_activity();
        // A dictation in between may have unloaded or changed the model.
        self.tm.initiate_model_load(false);
        let model = self.tm.get_current_model();
        if self.context.as_ref().map(|c| &c.active_model) != model.as_ref() {
            self.context = None;
        }
        if self.context.is_none() {
            self.context = Some(self.tm.batch_context(&chunk)?);
        }
        let speech = match self.sparse {
            true => self
                .speaks(&chunk)
                .map(|(speaks, frame)| Speech::of(&chunk, &speaks, frame))
                .filter(|speech| !speech.samples.is_empty()),
            false => None,
        };
        let context = self.context.as_ref().expect("set above");
        let transcript = self.tm.run_batch(
            mark,
            speech.as_ref().map_or(chunk, |s| s.samples.clone()),
            &context.setup.run_options,
            &context.active_model,
        );
        Ok(transcript.map(|mut transcript| {
            if let Some(speech) = speech {
                speech.restore(&mut transcript);
            }
            transcript
        }))
    }
}

/// The pieces from the start of the recording that `fit`, with no gap between
/// them.
fn unbroken(known: Vec<Piece>, fit: impl Fn(&Piece) -> bool) -> Vec<Piece> {
    let mut at = 0;
    known
        .into_iter()
        .take_while(|p| {
            let follows = p.from == at && fit(p);
            at = p.to;
            follows
        })
        .collect()
}

impl TranscriptionManager {
    /// Transcribes 16 kHz audio as it arrives, until the sender is dropped and
    /// everything is done. `sparse` audio is mostly silence.
    pub fn transcribe_live(
        &self,
        audio: &Receiver<Vec<f32>>,
        sparse: bool,
        control: &dyn ChunkControl,
        on_piece: &mut dyn FnMut(Piece, String),
        on_preview: &mut dyn FnMut(String),
    ) -> Result<()> {
        let mut pieces = Pieces::new(self, control, 0, sparse);
        let mut preview = Preview::new();
        loop {
            match audio.recv_timeout(IDLE) {
                Ok(mut pcm) => {
                    pcm.extend(audio.try_iter().flatten());
                    let chunks = pieces.chunker.push(pcm);
                    if !chunks.is_empty() {
                        pieces.decode(chunks, on_piece)?;
                        continue; // Catch up before previewing.
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if crate::tray::dictation_in_progress(&self.app_handle) {
                continue;
            }
            let samples = pieces.chunker.samples();
            if preview.due(samples) && !pieces.chunker.pending().is_empty() {
                let pending = pieces.chunker.pending().to_vec();
                if !pieces.has_speech(&pending) {
                    preview.seen = samples;
                    continue;
                }
                let text = preview.run(samples, &pending, |pcm| {
                    let mark = self.engine.cancel_mark();
                    let run = pieces
                        .run_once(mark, pcm)
                        .map_err(|e| EngineError::Failed(e.to_string()))?;
                    run.map(|t| {
                        pieces
                            .context
                            .as_ref()
                            .map_or_else(String::new, |c| finished_text(&c.settings, &c.setup, &t))
                    })
                });
                if let Some(text) = text {
                    on_preview(text);
                }
            }
        }
        let rest = pieces.chunker.finish();
        debug!("{} pieces left when the recording stopped", rest.len());
        pieces.decode(rest, on_piece)?;
        Ok(())
    }

    /// A whole recording as paragraphs, reusing the pieces already `known`.
    /// `on_piece` gets each new one. `None` if `control` stopped it.
    pub fn transcribe_rest(
        &self,
        samples: &[f32],
        sparse: bool,
        known: Vec<Piece>,
        control: &dyn ChunkControl,
        on_piece: &mut dyn FnMut(&Piece, &str),
    ) -> Result<Option<Transcription>> {
        self.touch_activity();
        self.initiate_model_load(false);
        let context = self.batch_context(samples)?;
        let known = self.usable(known, samples.len(), &context);
        let mut at = known.last().map_or(0, |p| p.to);
        info!(
            "{:.0}s of {:.0}s were already transcribed",
            at as f64 / RATE as f64,
            samples.len() as f64 / RATE as f64
        );
        let mut texts: Vec<String> = known
            .iter()
            .map(|p| finished_text(&context.settings, &context.setup, &p.transcript))
            .collect();
        let mut transcripts: Vec<Transcript> = known.into_iter().map(|p| p.transcript).collect();

        let mut pieces = Pieces::new(self, control, at, sparse);
        pieces.context = Some(context);
        let mut keep = |piece: Piece, text: String| {
            on_piece(&piece, &text);
            texts.push(text);
            transcripts.push(piece.transcript);
        };
        while at < samples.len() {
            let to = (at + FEED_SAMPLES).min(samples.len());
            let chunks = pieces.chunker.push(&samples[at..to]);
            at = to;
            if !pieces.decode(chunks, &mut keep)? {
                return Ok(None);
            }
        }
        let rest = pieces.chunker.finish();
        if !pieces.decode(rest, &mut keep)? {
            return Ok(None);
        }
        texts.retain(|t| !t.is_empty());
        transcripts.retain(|t| !t.text.trim().is_empty());
        let language = pieces.context.as_ref().map(|c| {
            c.setup
                .spoken_language(agreed_language(&transcripts).as_deref())
        });
        Ok(Some(Transcription {
            text: texts.join("\n\n"),
            language,
        }))
    }

    /// The pieces that fit this recording, model and settings, up to the first
    /// that doesn't: what comes after it is transcribed again.
    pub(super) fn usable(
        &self,
        known: Vec<Piece>,
        samples: usize,
        context: &BatchContext,
    ) -> Vec<Piece> {
        let now = made_with(&context.settings, &context.active_model);
        // A piece reaching past the end belongs to a file that was cut short.
        unbroken(known, |p| p.made_with == now && p.to <= samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reuses_pieces_only_up_to_the_first_gap() {
        let piece = |from, to, made_with: &str| Piece {
            from,
            to,
            made_with: made_with.into(),
            transcript: Transcript::default(),
        };
        let kept = |known| unbroken(known, |p| p.made_with == "a").len();
        assert_eq!(kept(vec![piece(0, 5, "a"), piece(5, 9, "a")]), 2);
        // Made with other settings, or missing: nothing after it is reused.
        let other = vec![piece(0, 5, "a"), piece(5, 9, "b"), piece(9, 12, "a")];
        assert_eq!(kept(other), 1);
        assert_eq!(kept(vec![piece(0, 5, "a"), piece(6, 9, "a")]), 1);
        assert_eq!(kept(vec![piece(3, 9, "a")]), 0);
    }
}
