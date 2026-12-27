//! Voice separation ("who spoke when") for the Participants tab.
//!
//! NVIDIA's Nemotron 3 Diarization (up to 8 voices) finds who speaks when. It
//! runs in Handy's own engine, transcribe.cpp (`voice_worker`), and is
//! downloaded the first time it's needed. The recording is then transcribed
//! once, with the model the user picked in Handy, and each stretch of text goes
//! to the voice speaking at that time (`timed`, `turns`).
//!
//! On macOS a speaker-embedding model (sherpa-onnx, in
//! `resources/fork/diarization/`) also takes a print of each voice, to
//! recognize people across recordings (`voices`).
//!
//! Results live in the fork's database (`speaker_runs`, `speaker_segments`,
//! `speaker_names`); voices start as "Pessoa 1", "Pessoa 2"… and can be
//! renamed.

use anyhow::{anyhow, bail, Result};
use hf_hub::api::tokio::CancellationToken;
use log::info;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Listener, Manager};

use super::db::{self, history_paths, open};
use super::live::sides::{Own, Sides};
use super::own_voice;
use super::turns::{self, Turn};
use super::voice_worker::diarize;
use super::voices;
use crate::managers::model::fork_voice_model::VOICE_MODEL_ID;
use crate::managers::model::ModelManager;
use crate::managers::transcription::{ChunkControl, TranscriptionManager};

/// Event the UI listens to while a separation runs.
pub const PROGRESS_EVENT: &str = "fork-speakers-progress";
/// The conversation so far, as a [`SpeakerResult`]: turns not transcribed yet
/// have no text.
pub const LIVE_EVENT: &str = "fork-speakers-live";
/// The error of a separation the user stopped.
const CANCELLED: &str = "cancelled";
/// The error of a separation that would replace the text with much less.
const LOST_TEXT: &str = "lost_text";

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct SpeakerSegment {
    pub start_ms: i64,
    pub end_ms: i64,
    /// 0-based voice number, in order of first appearance.
    pub speaker: i32,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct SpeakerName {
    pub speaker: i32,
    pub name: String,
    /// Named by voice memory, not yet confirmed by the user.
    pub recognized: bool,
}

/// A separated recording.
#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct SpeakerResult {
    pub entry_id: i64,
    /// Unix seconds, when the separation ran.
    pub created_at: i64,
    pub num_speakers: i32,
    pub duration_ms: i64,
    pub segments: Vec<SpeakerSegment>,
    /// Names the user gave; voices without one show as "Pessoa N".
    pub names: Vec<SpeakerName>,
}

/// Where a separation is.
#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct SpeakerProgress {
    pub entry_id: i64,
    pub stage: SpeakerStage,
    /// Of this stage.
    pub percent: u32,
    /// Seconds left in this stage, once there's enough to tell.
    pub seconds_left: Option<u32>,
    /// Paused until a dictation is over.
    pub waiting: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum SpeakerStage {
    Starting,
    /// Fetching the voice model, the first time.
    Downloading,
    Separating,
    Transcribing,
    /// Over, whether it worked or not.
    Finished,
}

/// One separation at a time: it holds the transcription model.
static RUNNING: Mutex<()> = Mutex::new(());

struct Current {
    progress: SpeakerProgress,
    cancel: CancellationToken,
}

/// The separation under way, for the UI to ask about and to stop.
static CURRENT: Mutex<Option<Current>> = Mutex::new(None);

fn current() -> MutexGuard<'static, Option<Current>> {
    CURRENT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Tells the UI how a separation is going.
#[derive(Clone)]
struct Reporter {
    app: AppHandle,
    entry_id: i64,
    cancel: CancellationToken,
    /// Milliseconds spent waiting for dictations, which say nothing about how
    /// long the work takes.
    waited_ms: Arc<AtomicU64>,
}

impl Reporter {
    fn start(app: &AppHandle, entry_id: i64) -> Self {
        let reporter = Self {
            app: app.clone(),
            entry_id,
            cancel: CancellationToken::new(),
            waited_ms: Arc::default(),
        };
        *current() = Some(Current {
            progress: reporter.progress(SpeakerStage::Starting, 0, None),
            cancel: reporter.cancel.clone(),
        });
        reporter.emit(SpeakerStage::Starting, 0, None);
        reporter
    }

    fn progress(
        &self,
        stage: SpeakerStage,
        percent: u32,
        seconds_left: Option<u32>,
    ) -> SpeakerProgress {
        SpeakerProgress {
            entry_id: self.entry_id,
            stage,
            percent: percent.min(100),
            seconds_left,
            waiting: false,
        }
    }

    fn emit(&self, stage: SpeakerStage, percent: u32, seconds_left: Option<u32>) {
        let progress = self.progress(stage, percent, seconds_left);
        if let Some(c) = current().as_mut() {
            c.progress = progress.clone();
        }
        let _ = self.app.emit(PROGRESS_EVENT, progress);
    }

    /// Now, as a stage's start for [`Self::step`].
    fn begin(&self) -> Instant {
        self.waited_ms.store(0, Ordering::Relaxed);
        Instant::now()
    }

    /// `done` of `total` since `started`.
    fn step(&self, stage: SpeakerStage, started: Instant, done: usize, total: usize) {
        let share = done as f64 / total.max(1) as f64;
        let waited = Duration::from_millis(self.waited_ms.load(Ordering::Relaxed));
        let elapsed = started.elapsed().saturating_sub(waited).as_secs_f64();
        let left = (done > 0 && elapsed > 2.0).then(|| (elapsed / share - elapsed).ceil() as u32);
        self.emit(stage, (share * 100.0) as u32, left);
    }

    /// Waits while `in_the_way`, and says so; an error once the user stops the
    /// separation.
    fn wait_out(&self, in_the_way: impl Fn(&AppHandle) -> bool) -> Result<()> {
        let started = Instant::now();
        let mut waiting = false;
        while !self.cancel.is_cancelled() && in_the_way(&self.app) {
            if !waiting {
                waiting = true;
                self.set_waiting(true);
                info!("Entry {}: waiting for a dictation to end", self.entry_id);
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        if waiting {
            let waited = started.elapsed();
            self.waited_ms
                .fetch_add(waited.as_millis() as u64, Ordering::Relaxed);
            self.set_waiting(false);
            info!(
                "Entry {}: waited {:.1}s for a dictation",
                self.entry_id,
                waited.as_secs_f64()
            );
        }
        if self.cancel.is_cancelled() {
            bail!(CANCELLED);
        }
        Ok(())
    }

    fn set_waiting(&self, waiting: bool) {
        let progress = current().as_mut().map(|c| {
            c.progress.waiting = waiting;
            c.progress.clone()
        });
        if let Some(progress) = progress {
            let _ = self.app.emit(PROGRESS_EVENT, progress);
        }
    }
}

/// Says it's over however the separation ends.
struct Finish(Reporter);

impl Drop for Finish {
    fn drop(&mut self) {
        self.0.emit(SpeakerStage::Finished, 100, None);
        *current() = None;
    }
}

/// Progress of the transcription half.
struct Transcribing<'a> {
    reporter: &'a Reporter,
    started: Instant,
}

impl ChunkControl for Transcribing<'_> {
    fn proceed(&self) -> bool {
        self.reporter
            .wait_out(crate::tray::dictation_in_progress)
            .is_ok()
    }
    fn progress(&self, done: usize, total: usize) {
        self.reporter
            .step(SpeakerStage::Transcribing, self.started, done, total);
    }
}

/// Whether this build can separate voices.
#[tauri::command]
#[specta::specta]
pub fn fork_speakers_available() -> bool {
    crate::catalog::voice_model().is_some()
}

/// The voice model's file, downloading it the first time.
fn voice_model(reporter: &Reporter) -> Result<std::path::PathBuf> {
    let models = Arc::clone(&reporter.app.state::<Arc<ModelManager>>());
    if let Some(path) = models.voice_model_path() {
        return Ok(path);
    }
    reporter.emit(SpeakerStage::Downloading, 0, None);
    let listener = {
        let reporter = reporter.clone();
        let started = Instant::now();
        reporter
            .app
            .clone()
            .listen("model-download-progress", move |event| {
                #[derive(Deserialize)]
                struct Download {
                    model_id: String,
                    downloaded: usize,
                    total: usize,
                }
                if let Ok(d) = serde_json::from_str::<Download>(event.payload()) {
                    if d.model_id == VOICE_MODEL_ID {
                        reporter.step(SpeakerStage::Downloading, started, d.downloaded, d.total);
                    }
                }
            })
    };
    let fetched = tauri::async_runtime::block_on(models.fetch_voice_model(&reporter.cancel));
    reporter.app.unlisten(listener);
    fetched?.ok_or_else(|| anyhow!(CANCELLED))
}

/// The model that takes voice prints, where it's bundled.
fn print_model(app: &AppHandle) -> Option<String> {
    let path = app
        .path()
        .resolve(
            "resources/fork/diarization/embedding.onnx",
            tauri::path::BaseDirectory::Resource,
        )
        .ok()?;
    path.is_file().then(|| path.to_string_lossy().into_owned())
}

/// A voice print for each voice, from up to 30 s of its longest turns.
#[cfg(target_os = "macos")]
fn voice_prints(embedding_model: String, samples: &[f32], turns: &[Turn]) -> Vec<(i32, Vec<f32>)> {
    use sherpa_onnx::{SpeakerEmbeddingExtractor, SpeakerEmbeddingExtractorConfig};
    let Some(extractor) = SpeakerEmbeddingExtractor::create(&SpeakerEmbeddingExtractorConfig {
        model: Some(embedding_model),
        num_threads: 2,
        ..Default::default()
    }) else {
        return Vec::new();
    };
    let voices = turns.iter().map(|t| t.speaker).max().map_or(0, |m| m + 1);
    (0..voices)
        .filter_map(|voice| {
            let mut audio: Vec<f32> = Vec::new();
            let mut own: Vec<&Turn> = turns.iter().filter(|t| t.speaker == voice).collect();
            own.sort_by_key(|t| t.start_ms - t.end_ms);
            for turn in own {
                let from = (turn.start_ms * 16) as usize;
                let to = ((turn.end_ms * 16) as usize).min(samples.len());
                audio.extend_from_slice(&samples[from.min(to)..to]);
                if audio.len() >= 30 * 16_000 {
                    break;
                }
            }
            if audio.len() < 16_000 {
                return None; // under a second: too little to recognize
            }
            let stream = extractor.create_stream()?;
            stream.accept_waveform(16_000, &audio);
            stream.input_finished();
            if !extractor.is_ready(&stream) {
                return None;
            }
            extractor.compute(&stream).map(|p| (voice, p))
        })
        .collect()
}

#[cfg(not(target_os = "macos"))]
fn voice_prints(_: String, _: &[f32], _: &[Turn]) -> Vec<(i32, Vec<f32>)> {
    Vec::new()
}

/// Waits out dictation, like Handy's own background transcriptions.
pub(super) struct YieldToDictation<'a> {
    pub(super) app: &'a AppHandle,
}

impl ChunkControl for YieldToDictation<'_> {
    fn proceed(&self) -> bool {
        while crate::tray::dictation_in_progress(self.app) {
            std::thread::sleep(Duration::from_millis(250));
        }
        true
    }
    fn progress(&self, _done: usize, _total: usize) {}
}

fn recording_of(app: &AppHandle, entry_id: i64) -> Result<std::path::PathBuf> {
    let conn = open(&db::path(app)?)?;
    let file_name: Option<String> = conn
        .query_row(
            "SELECT file_name FROM dashboard_events WHERE entry_id = ?1",
            [entry_id],
            |r| r.get(0),
        )
        .ok()
        .flatten();
    let file_name = match file_name {
        Some(f) => f,
        None => {
            // Not logged with its file yet: ask Handy's history.
            let (history_db, _) = history_paths(app)?;
            rusqlite::Connection::open(history_db)?.query_row(
                "SELECT file_name FROM transcription_history WHERE id = ?1",
                [entry_id],
                |r| r.get(0),
            )?
        }
    };
    let (_, recordings) = history_paths(app)?;
    let path = recordings.join(&file_name);
    if !path.is_file() {
        bail!("Vozerio already deleted this recording, so its voices can't be separated. To keep recordings, set History > Recording retention to keep them.");
    }
    Ok(path)
}

/// Whether a separation is running.
pub(super) fn is_busy() -> bool {
    matches!(RUNNING.try_lock(), Err(std::sync::TryLockError::WouldBlock))
}

pub(super) fn run(
    app: &AppHandle,
    entry_id: i64,
    max_voices: Option<i32>,
) -> Result<SpeakerResult> {
    let _guard = RUNNING
        .try_lock()
        .map_err(|_| anyhow!("Another recording is being separated; try again when it finishes"))?;
    separate(app, entry_id, max_voices)
}

/// Like [`run`], but waits for its turn.
pub(super) fn run_when_free(
    app: &AppHandle,
    entry_id: i64,
    max_voices: Option<i32>,
) -> Result<SpeakerResult> {
    let _guard = RUNNING.lock().unwrap_or_else(|p| p.into_inner());
    separate(app, entry_id, max_voices)
}

fn separate(app: &AppHandle, entry_id: i64, max_voices: Option<i32>) -> Result<SpeakerResult> {
    let reporter = Reporter::start(app, entry_id);
    let _finish = Finish(reporter.clone());

    let path = recording_of(app, entry_id)?;
    let model = voice_model(&reporter)?;
    let mut sides = Sides::open(&path)?;
    if sides.main.samples.is_empty() {
        bail!("The recording has no audio");
    }
    let total_ms = sides.main.samples.len() as i64 * 1000 / 16_000;

    let started = reporter.begin();
    let tm = Arc::clone(&app.state::<Arc<TranscriptionManager>>());
    let gpu = tm.may_use_gpu();
    // It has its own process, so with a GPU it only makes way for a dictation
    // being transcribed, not for one still being said.
    let in_the_way = |app: &AppHandle| {
        crate::tray::dictation_in_progress(app) && !(gpu && crate::tray::dictation_recording(app))
    };
    let find_turns = |samples: &[f32]| -> Result<Vec<Turn>> {
        let raw = diarize(&model, samples, gpu, &mut |done| {
            reporter.step(SpeakerStage::Separating, started, done, samples.len());
            reporter.wait_out(in_the_way)
        })?;
        Ok(turns::tidy(raw, total_ms))
    };
    let mut turns = find_turns(&sides.main.samples)?;
    if turns.is_empty() {
        if let Some(room) = sides.microphone_only()? {
            sides = room;
            turns = find_turns(&sides.main.samples)?;
        }
    }
    if turns.is_empty() {
        bail!("No speech was found in the recording");
    }
    let samples = &sides.main.samples;
    let mut prints = match print_model(app) {
        Some(model) => voice_prints(model, samples, &turns),
        None => Vec::new(),
    };
    // The user is known apart, so only the others can be joined.
    let max = max_voices
        .and_then(|n| usize::try_from(n).ok())
        .filter(|n| *n > 0)
        .map(|n| if sides.is_call() { n.max(2) - 1 } else { n });
    turns::join_voices(&mut turns, &mut prints, max);
    let mut num_speakers = turns.iter().map(|t| t.speaker).max().map_or(0, |m| m + 1);
    info!(
        "Entry {entry_id}: {num_speakers} voices in {} turns, {:.1}s for {:.0}s of audio",
        turns.len(),
        started.elapsed().as_secs_f64(),
        total_ms as f64 / 1000.0
    );

    let db_path = db::path(app)?;
    let mut live = SpeakerResult {
        entry_id,
        created_at: chrono::Utc::now().timestamp(),
        num_speakers,
        duration_ms: total_ms,
        segments: Vec::new(),
        names: voices::assign(&prints, &voices::known(&open(&db_path)?)?)
            .into_iter()
            .map(|(speaker, name)| SpeakerName {
                speaker,
                name,
                recognized: true,
            })
            .collect(),
    };
    let mut show = |lines: &[SpeakerSegment], until_ms: i64| {
        live.segments = lines.to_vec();
        live.segments
            .extend(
                turns
                    .iter()
                    .filter(|t| t.end_ms > until_ms)
                    .map(|t| SpeakerSegment {
                        start_ms: t.start_ms.max(until_ms),
                        end_ms: t.end_ms,
                        speaker: t.speaker,
                        text: String::new(),
                    }),
            );
        let _ = app.emit(LIVE_EVENT, &live);
    };
    show(&[], 0);

    let text = text_of(&db_path, entry_id)?;
    // One voice said it all, so its text is known: transcribing again takes
    // time and can only make it worse.
    if let (1, false, Some((text, _))) = (num_speakers, sides.is_call(), &text) {
        let segments = turns::whole(text, total_ms, &turns);
        return keep(
            &db_path,
            entry_id,
            total_ms,
            num_speakers,
            &segments,
            &prints,
            None,
        );
    }

    tm.set_job_active(true);
    let control = Transcribing {
        reporter: &reporter,
        started: reporter.begin(),
    };
    let mut own = None;
    let mut transcribe = || -> Result<Option<Vec<SpeakerSegment>>> {
        let known = if sides.is_call() {
            let both = sides.transcribe(app, &tm, &control, &mut |done, total| {
                control.progress(done, total)
            })?;
            let Some((pieces, _, said)) = both else {
                return Ok(None);
            };
            own = said;
            pieces
        } else {
            super::live::known_pieces(app, &sides.main.key)
        };
        let interruptions = own.as_ref().map_or_else(Vec::new, Own::starts);
        tm.transcribe_by_voice(samples, &turns, known, &interruptions, &control, &mut show)
    };
    let transcribed = transcribe();
    tm.set_job_active(false);
    if !crate::tray::dictation_in_progress(app) {
        tm.maybe_unload_immediately("voice separation");
    }
    let mut segments = transcribed?.ok_or_else(|| anyhow!(CANCELLED))?;
    let mut own_name = None;
    if let Some(mut own) = own {
        let speaker = num_speakers;
        num_speakers += 1;
        if let Some(model) = print_model(app) {
            let said: Vec<Turn> = own
                .lines
                .iter()
                .map(|l| Turn {
                    start_ms: l.start_ms,
                    end_ms: l.end_ms,
                    speaker: 0,
                })
                .collect();
            let print = voice_prints(model, &own.samples, &said);
            prints.extend(print.into_iter().map(|(_, print)| (speaker, print)));
        }
        for line in &mut own.lines {
            line.speaker = speaker;
        }
        segments = own_voice::together(&segments, &own.lines);
        let language = crate::settings::get_settings(app).app_language;
        let name = if language.starts_with("pt") {
            "Você"
        } else {
            "You"
        };
        own_name = Some((speaker, name));
    }
    if segments.is_empty() {
        bail!("No speech was found in the recording");
    }

    if text.is_some_and(|(text, rewritten)| loses_text(&text, rewritten, &segments)) {
        bail!(LOST_TEXT);
    }
    keep(
        &db_path,
        entry_id,
        total_ms,
        num_speakers,
        &segments,
        &prints,
        own_name,
    )
}

/// Saves a separation and reads it back as the UI shows it. `own_name` names
/// the user's voice, unless it was recognized.
fn keep(
    db_path: &Path,
    entry_id: i64,
    duration_ms: i64,
    num_speakers: i32,
    segments: &[SpeakerSegment],
    prints: &[(i32, Vec<f32>)],
    own_name: Option<(i32, &str)>,
) -> Result<SpeakerResult> {
    save(
        db_path,
        entry_id,
        duration_ms,
        num_speakers,
        segments,
        prints,
    )?;
    if let Some((speaker, name)) = own_name {
        open(db_path)?.execute(
            "INSERT OR IGNORE INTO speaker_names (entry_id, speaker, name, recognized)
             VALUES (?1, ?2, ?3, 0)",
            params![entry_id, speaker, name],
        )?;
    }
    super::iphone::mark_dirty();
    load(db_path, entry_id)?.ok_or_else(|| anyhow!("Separation was not saved"))
}

/// The text the entry already has, and whether post-processing rewrote it.
fn text_of(db_path: &Path, entry_id: i64) -> Result<Option<(String, bool)>> {
    let found: Option<(Option<String>, bool)> = open(db_path)?
        .query_row(
            "SELECT text, post_processed FROM dashboard_events WHERE entry_id = ?1",
            [entry_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    Ok(found
        .and_then(|(text, rewritten)| Some((text?, rewritten)))
        .filter(|(text, _)| !text.trim().is_empty()))
}

/// Whether separated lines hold far less than the entry's own text. A rewritten
/// text can be longer than what was said, so it takes more to tell. The same
/// rule as `db::LOST_SEPARATIONS`, for results not saved yet.
fn loses_text(text: &str, rewritten: bool, segments: &[SpeakerSegment]) -> bool {
    let had = text.chars().count();
    let left: usize = segments.iter().map(|s| s.text.chars().count()).sum();
    had >= 40 && had > left * if rewritten { 4 } else { 2 }
}

fn save(
    db_path: &Path,
    entry_id: i64,
    duration_ms: i64,
    num_speakers: i32,
    segments: &[SpeakerSegment],
    prints: &[(i32, Vec<f32>)],
) -> Result<()> {
    let mut conn = open(db_path)?;
    let known = voices::known(&conn)?;
    let tx = conn.transaction()?;
    // A new run numbers voices afresh, so old names no longer fit.
    for table in ["speaker_segments", "speaker_names", "speaker_embeddings"] {
        tx.execute(
            &format!("DELETE FROM {table} WHERE entry_id = ?1"),
            [entry_id],
        )?;
    }
    for (speaker, print) in prints {
        tx.execute(
            "INSERT INTO speaker_embeddings (entry_id, speaker, embedding) VALUES (?1, ?2, ?3)",
            params![entry_id, speaker, voices::to_blob(print)],
        )?;
    }
    for (speaker, name) in voices::assign(prints, &known) {
        tx.execute(
            "INSERT INTO speaker_names (entry_id, speaker, name, recognized) VALUES (?1, ?2, ?3, 1)",
            params![entry_id, speaker, name],
        )?;
    }
    tx.execute(
        "INSERT OR REPLACE INTO speaker_runs (entry_id, created_at, num_speakers, duration_ms)
         VALUES (?1, ?2, ?3, ?4)",
        params![
            entry_id,
            chrono::Utc::now().timestamp(),
            num_speakers,
            duration_ms
        ],
    )?;
    for (i, s) in segments.iter().enumerate() {
        tx.execute(
            "INSERT INTO speaker_segments (entry_id, idx, start_ms, end_ms, speaker, text)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![entry_id, i as i64, s.start_ms, s.end_ms, s.speaker, s.text],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub(super) fn load(db_path: &Path, entry_id: i64) -> Result<Option<SpeakerResult>> {
    let conn = open(db_path)?;
    let run: Option<(i64, i32, i64)> = conn
        .query_row(
            &format!(
                "SELECT created_at, num_speakers, duration_ms FROM speaker_runs
                 WHERE entry_id = ?1 AND entry_id NOT IN ({})",
                db::LOST_SEPARATIONS
            ),
            [entry_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .ok();
    let Some((created_at, num_speakers, duration_ms)) = run else {
        return Ok(None);
    };
    let segments = conn
        .prepare(
            "SELECT start_ms, end_ms, speaker, text FROM speaker_segments
             WHERE entry_id = ?1 ORDER BY idx",
        )?
        .query_map([entry_id], |r| {
            Ok(SpeakerSegment {
                start_ms: r.get(0)?,
                end_ms: r.get(1)?,
                speaker: r.get(2)?,
                text: r.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let names = conn
        .prepare(
            "SELECT speaker, name, recognized FROM speaker_names
             WHERE entry_id = ?1 ORDER BY speaker",
        )?
        .query_map([entry_id], |r| {
            Ok(SpeakerName {
                speaker: r.get(0)?,
                name: r.get(1)?,
                recognized: r.get::<_, i64>(2)? != 0,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(Some(SpeakerResult {
        entry_id,
        created_at,
        num_speakers,
        duration_ms,
        segments,
        names,
    }))
}

/// Separate a transcription's recording by voice and transcribe it. `max_voices`
/// joins the most alike voices when more are found. It waits for a separation
/// under way. Progress arrives as `fork-speakers-progress` events, and the
/// conversation as it takes shape as `fork-speakers-live`.
#[tauri::command]
#[specta::specta]
pub async fn fork_separate_speakers(
    app: AppHandle,
    entry_id: i64,
    max_voices: Option<i32>,
) -> Result<SpeakerResult, String> {
    tauri::async_runtime::spawn_blocking(move || run_when_free(&app, entry_id, max_voices))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

/// The separation under way, whoever asked for it (the user, a call or the
/// iPhone folder).
#[tauri::command]
#[specta::specta]
pub fn fork_speakers_progress() -> Option<SpeakerProgress> {
    current().as_ref().map(|c| c.progress.clone())
}

/// Stop separating `entry_id`; what it had before stays as it was.
#[tauri::command]
#[specta::specta]
pub fn fork_cancel_speakers(entry_id: i64) {
    if let Some(c) = current()
        .as_ref()
        .filter(|c| c.progress.entry_id == entry_id)
    {
        c.cancel.cancel();
    }
}

/// A transcription's separated voices, if it has been separated.
#[tauri::command]
#[specta::specta]
pub fn fork_get_speakers(app: AppHandle, entry_id: i64) -> Result<Option<SpeakerResult>, String> {
    db::path(&app)
        .and_then(|p| load(&p, entry_id))
        .map_err(|e| e.to_string())
}

/// Name a voice (or confirm a recognized name) and remember its voice print
/// under that name; an empty name goes back to "Pessoa N".
#[tauri::command]
#[specta::specta]
pub fn fork_rename_speaker(
    app: AppHandle,
    entry_id: i64,
    speaker: i32,
    name: String,
) -> Result<(), String> {
    let run = || -> Result<()> {
        let conn = open(&db::path(&app)?)?;
        let name = name.trim();
        if name.is_empty() {
            super::suggest::name_taken_off(&conn, entry_id, speaker)?;
            conn.execute(
                "DELETE FROM speaker_names WHERE entry_id = ?1 AND speaker = ?2",
                params![entry_id, speaker],
            )?;
        } else {
            conn.execute(
                "INSERT OR REPLACE INTO speaker_names (entry_id, speaker, name, recognized)
                 VALUES (?1, ?2, ?3, 0)",
                params![entry_id, speaker, name],
            )?;
            voices::learn(&conn, entry_id, speaker, name)?;
        }
        super::iphone::mark_dirty();
        Ok(())
    };
    run().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_load_and_names_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("d.db");
        let segs = vec![
            SpeakerSegment {
                start_ms: 0,
                end_ms: 1000,
                speaker: 0,
                text: "oi".into(),
            },
            SpeakerSegment {
                start_ms: 1000,
                end_ms: 2000,
                speaker: 1,
                text: "olá".into(),
            },
        ];
        save(&path, 7, 2000, 2, &segs, &[]).unwrap();
        open(&path)
            .unwrap()
            .execute("INSERT INTO speaker_names VALUES (7, 1, 'Marina', 0)", [])
            .unwrap();
        let r = load(&path, 7).unwrap().unwrap();
        assert_eq!(r.num_speakers, 2);
        assert_eq!(r.segments.len(), 2);
        assert_eq!(r.names[0].name, "Marina");
        // A second run replaces the lines, and names that no longer fit.
        save(&path, 7, 2000, 1, &segs[..1], &[]).unwrap();
        let r = load(&path, 7).unwrap().unwrap();
        assert_eq!(r.segments.len(), 1);
        assert!(r.names.is_empty());
        assert!(load(&path, 8).unwrap().is_none());
    }

    #[test]
    fn a_separation_that_lost_the_text_does_not_hide_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("d.db");
        let text = "palavra ".repeat(96);
        let conn = open(&path).unwrap();
        for (id, rewritten) in [(1, true), (2, false), (3, true)] {
            conn.execute(
                "INSERT INTO dashboard_events
                    (entry_id, timestamp, kind, words, chars, text, post_processed)
                 VALUES (?1, 1, 'dictation', 96, 672, ?2, ?3)",
                params![id, text, rewritten],
            )
            .unwrap();
        }
        let said = |words| {
            [SpeakerSegment {
                start_ms: 0,
                end_ms: 29_000,
                speaker: 0,
                text: "palavra ".repeat(words),
            }]
        };
        // Lost, lost, and a text that post-processing made longer.
        for (id, words, rewritten, lost) in [
            (1, 16, true, true),
            (2, 40, false, true),
            (3, 40, true, false),
        ] {
            save(&path, id, 29_000, 1, &said(words), &[]).unwrap();
            assert_eq!(load(&path, id).unwrap().is_none(), lost, "entry {id}");
            assert_eq!(loses_text(&text, rewritten, &said(words)), lost);
        }
        // Separating it again, well this time, brings it back.
        save(&path, 1, 29_000, 1, &said(90), &[]).unwrap();
        assert!(load(&path, 1).unwrap().is_some());
        assert_eq!(text_of(&path, 1).unwrap(), Some((text, true)));
        assert_eq!(text_of(&path, 9).unwrap(), None);
    }

    #[test]
    fn a_named_voice_is_recognized_in_the_next_recording() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("d.db");
        let seg = |speaker| SpeakerSegment {
            start_ms: 0,
            end_ms: 1000,
            speaker,
            text: "oi".into(),
        };
        let ana = vec![0.9f32, 0.1, 0.0];
        let other = vec![0.0f32, 0.2, 0.9];
        save(&path, 1, 1000, 1, &[seg(0)], &[(0, ana.clone())]).unwrap();
        let conn = open(&path).unwrap();
        conn.execute("INSERT INTO speaker_names VALUES (1, 0, 'Ana', 0)", [])
            .unwrap();
        voices::learn(&conn, 1, 0, "Ana").unwrap();
        // Next recording: Ana is now the second voice.
        save(
            &path,
            2,
            2000,
            2,
            &[seg(0), seg(1)],
            &[(0, other), (1, vec![0.85, 0.15, 0.05])],
        )
        .unwrap();
        let names = load(&path, 2).unwrap().unwrap().names;
        assert_eq!(names.len(), 1);
        assert_eq!((names[0].speaker, names[0].recognized), (1, true));
        assert_eq!(names[0].name, "Ana");
    }
}
