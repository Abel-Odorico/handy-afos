//! A recording as it's transcribed: whole, or, for a call with both the user
//! and the computer heard, one side at a time.

use anyhow::Result;
use log::{info, warn};
use std::path::Path;
use tauri::AppHandle;

use super::{db, pieces, Piece};
use crate::audio_toolkit::decode_audio_file;
use crate::fork::calls::tracks::Tracks;
use crate::fork::own_voice;
use crate::fork::speakers::SpeakerSegment;
use crate::fork::turns::Turn;
use crate::managers::transcription::{ChunkControl, Transcription, TranscriptionManager};

/// Added to a call's file name for the pieces of the user's side.
pub const OWN: &str = "#mic";

/// A phrase whose sound was all but this much the computer's isn't the user's.
const MOSTLY_ECHO: f32 = 0.08;
/// One that also repeats the computer's words isn't either, below this.
const MAYBE_ECHO: f32 = 0.5;

pub struct Side {
    /// What its pieces are kept under.
    pub key: String,
    pub samples: Vec<f32>,
}

pub struct Sides {
    /// The computer's side of a call, or everything there is.
    pub main: Side,
    own: Option<(String, Tracks)>,
}

/// The user's side of a call.
pub struct Own {
    pub samples: Vec<f32>,
    /// Never empty; all of `speaker` 0.
    pub lines: Vec<SpeakerSegment>,
}

impl Own {
    /// When the user started to speak, each time.
    pub fn starts(&self) -> Vec<i64> {
        self.lines.iter().map(|l| l.start_ms).collect()
    }
}

/// Told how many samples were transcribed so far, and of how many.
type Progress<'a> = &'a mut dyn FnMut(usize, usize);

impl Sides {
    pub fn open(path: &Path) -> Result<Self> {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let own_key = format!("{name}{OWN}");
        let whole = |key: &str, samples| Self {
            main: Side {
                key: key.to_string(),
                samples,
            },
            own: None,
        };
        Ok(match Tracks::open(path)? {
            None => whole(name, decode_audio_file(path)?),
            // People around one computer: all of them are in the microphone.
            Some(tracks) if !tracks.system_heard => whole(&own_key, tracks.mic()?.samples),
            Some(tracks) => {
                let main = whole(name, tracks.system()?).main;
                let own = tracks.mic_heard.then_some((own_key, tracks));
                Self { main, own }
            }
        })
    }

    /// Everything in the microphone, for a call where the computer turned out
    /// to say nothing: people around it, and a notification.
    pub fn microphone_only(&self) -> Result<Option<Self>> {
        let Some((key, tracks)) = &self.own else {
            return Ok(None);
        };
        Ok(Some(Self {
            main: Side {
                key: key.clone(),
                samples: tracks.mic()?.samples,
            },
            own: None,
        }))
    }

    pub fn is_call(&self) -> bool {
        self.own.is_some()
    }

    /// Transcribes what is missing of both sides and returns the computer's
    /// pieces and the user's side, if they said anything. `None` if `control`
    /// stopped it.
    pub fn transcribe(
        &self,
        app: &AppHandle,
        tm: &TranscriptionManager,
        control: &dyn ChunkControl,
        progress: Progress,
    ) -> Result<Option<(Vec<Piece>, Transcription, Option<Own>)>> {
        let length = self.main.samples.len();
        let total = length * if self.is_call() { 2 } else { 1 };
        let Some((main, mut transcription)) =
            transcribe_side(app, tm, &self.main, control, &mut |at| progress(at, total))?
        else {
            return Ok(None);
        };
        let Some((key, tracks)) = &self.own else {
            return Ok(Some((main, transcription, None)));
        };
        let mut mic = tracks.mic()?;
        let side = Side {
            key: key.clone(),
            samples: std::mem::take(&mut mic.samples),
        };
        let Some((pieces, own)) = transcribe_side(app, tm, &side, control, &mut |at| {
            progress(length + at, total)
        })?
        else {
            return Ok(None);
        };
        let mut phrases = tm.phrases(&pieces, &side.samples)?;
        let said = phrases.len();
        if mic.echo {
            let computer = tm.phrases(&main, &self.main.samples)?;
            let share = |p: &SpeakerSegment| mic.share(&side.samples, p.start_ms, p.end_ms);
            phrases = own_voice::without_echo(phrases, &computer, |p| share(p) < MAYBE_ECHO);
            // What is left of the echo makes the model write other words.
            phrases.retain(|p| share(p) >= MOSTLY_ECHO);
        }
        info!(
            "The user said {said} phrases; {} were the computer's sound (echo heard: {})",
            said - phrases.len(),
            mic.echo
        );
        if phrases.is_empty() {
            return Ok(Some((main, transcription, None)));
        }
        if transcription.text.trim().is_empty() {
            transcription.language = own.language;
        }
        let own = Own {
            samples: side.samples,
            lines: own_voice::into_lines(phrases),
        };
        Ok(Some((main, transcription, Some(own))))
    }

    /// The whole text, without telling the computer's voices apart. `None` if
    /// `control` stopped it.
    pub fn text(
        &self,
        app: &AppHandle,
        tm: &TranscriptionManager,
        control: &dyn ChunkControl,
        progress: Progress,
    ) -> Result<Option<Transcription>> {
        let Some((pieces, transcription, own)) = self.transcribe(app, tm, control, progress)?
        else {
            return Ok(None);
        };
        let Some(own) = own else {
            return Ok(Some(transcription));
        };
        let samples = &self.main.samples;
        let everyone = [Turn {
            start_ms: 0,
            end_ms: (samples.len() / super::SAMPLES_PER_MS) as i64,
            speaker: 1,
        }];
        let lines = tm.transcribe_by_voice(
            samples,
            &everyone,
            pieces,
            &own.starts(),
            control,
            &mut |_, _| {},
        )?;
        Ok(lines.map(|computer| {
            let lines = own_voice::together(&computer, &own.lines);
            let texts: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
            Transcription {
                text: texts.join("\n\n"),
                language: transcription.language,
            }
        }))
    }
}

/// Every piece of `side`, transcribing and keeping the ones that are missing,
/// and its text.
fn transcribe_side(
    app: &AppHandle,
    tm: &TranscriptionManager,
    side: &Side,
    control: &dyn ChunkControl,
    progress: &mut dyn FnMut(usize),
) -> Result<Option<(Vec<Piece>, Transcription)>> {
    let conn = db::open(&db::path(app)?)?;
    let mut known = pieces::load(&conn, &side.key)?;
    let mut new: Vec<Piece> = Vec::new();
    let done = tm.transcribe_rest(
        &side.samples,
        side.key.ends_with(OWN),
        known.clone(),
        control,
        &mut |piece, _| {
            if let Err(e) = pieces::save(&conn, &side.key, piece) {
                warn!("Could not keep a piece of {}: {e}", side.key);
            }
            progress(piece.to);
            new.push(piece.clone());
        },
    )?;
    // The ones made with another model were transcribed again.
    if let Some(first) = new.first() {
        known.retain(|p| p.to <= first.from);
    }
    known.append(&mut new);
    Ok(done.map(|text| (known, text)))
}
