//! Transcribes long recordings while they are being made, so little is left
//! to do when they end, and shows the text as it comes.
//!
//! - A dictation goes through Handy's own live chunks (`transcription/live.rs`
//!   and `chunked.rs`), which upstream keeps off for Whisper; `decode::Watch`
//!   follows them.
//! - A call goes through `TranscriptionManager::transcribe_live`.
//!
//! Every piece is kept as it comes (`pieces`), and a long dictation's audio is
//! copied to disk (`backup`), so neither is lost if Handy closes.

mod backup;
pub mod pieces;
pub mod sides;
mod window;

use anyhow::{anyhow, Result};
use log::{info, warn};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

use super::own_voice;
use super::speakers::SpeakerSegment;
use super::{calls, db, speakers};
use crate::managers::history::HistoryManager;
use crate::managers::transcription::{ChunkControl, Transcription, TranscriptionManager};
use backup::Backup;
pub use pieces::Piece;
use sides::Sides;

/// Carries a [`LiveState`] to the window, while it's open.
const STATE_EVENT: &str = "fork-live-state";
/// Asks the main window to show an entry (see `navigation.ts`).
const OPEN_EVENT: &str = "fork-open-entry";
const SETTING: &str = "live_transcription";
const SAMPLES_PER_MS: usize = 16;
/// A cancelled dictation at least this long goes to the history instead of
/// being erased: the cancel shortcut is Escape, easily pressed in a meeting.
const KEEP_CANCELLED_FROM: usize = 2 * 60 * 1000 * SAMPLES_PER_MS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum LiveSource {
    Dictation,
    Call,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum LivePhase {
    Idle,
    Recording,
    /// Stopped; the last pieces are being transcribed.
    Finishing,
    Done,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct LiveLine {
    pub start_ms: i64,
    pub text: String,
    /// Said by the user in a call, into the microphone.
    pub own: bool,
}

/// What the window shows.
#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct LiveState {
    /// Whether recordings are transcribed while they're made.
    pub enabled: bool,
    pub phase: LivePhase,
    pub source: LiveSource,
    /// Unix milliseconds.
    pub started_at: Option<i64>,
    pub lines: Vec<LiveLine>,
    /// Words not in `lines` yet, which may still change.
    pub preview: String,
    /// The same for the user's side of a call.
    pub own_preview: String,
    /// Audio recorded so far and how much of it is in `lines`. A dictation's
    /// silences are left out of both.
    pub recorded_ms: i64,
    pub done_ms: i64,
    pub entry_id: Option<i64>,
}

struct Inner {
    /// The recording `shown` is about; an older one's news are ignored.
    recording: u64,
    shown: LiveState,
    /// Both sides of a call by phrase, to tell the user's from an echo.
    computer: Vec<SpeakerSegment>,
    own: Vec<SpeakerSegment>,
}

impl Inner {
    /// Puts the user's lines among the others, leaving out the echo known so
    /// far: the computer's words may come after the microphone's.
    fn place_own(&mut self) {
        let own = own_voice::without_echo(self.own.clone(), &self.computer, |_| false);
        self.shown.lines.retain(|l| !l.own);
        self.shown
            .lines
            .extend(own_voice::into_lines(own).into_iter().map(|l| LiveLine {
                start_ms: l.start_ms,
                text: l.text,
                own: true,
            }));
        self.shown.lines.sort_by_key(|l| l.start_ms);
    }
}

static STATE: LazyLock<Mutex<Inner>> = LazyLock::new(|| {
    Mutex::new(Inner {
        recording: 0,
        shown: LiveState {
            enabled: true,
            phase: LivePhase::Idle,
            source: LiveSource::Dictation,
            started_at: None,
            lines: Vec::new(),
            preview: String::new(),
            own_preview: String::new(),
            recorded_ms: 0,
            done_ms: 0,
            entry_id: None,
        },
        computer: Vec::new(),
        own: Vec::new(),
    })
});
static NEXT: AtomicU64 = AtomicU64::new(1);
static WATCHED: AtomicBool = AtomicBool::new(false);
/// Hidden by the user while something was being recorded.
static MINIMIZED: AtomicBool = AtomicBool::new(false);
static DICTATION: Mutex<Option<Dictation>> = Mutex::new(None);
/// Lets the microphone's thread skip the lock when nothing is recorded.
static DICTATING: AtomicBool = AtomicBool::new(false);
static CALL: Mutex<Option<CallInProgress>> = Mutex::new(None);
static SETTLING: Mutex<Vec<i64>> = Mutex::new(Vec::new());

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn enabled() -> bool {
    lock(&STATE).shown.enabled
}

/// Whether the window is open, so previews are worth their cost.
pub fn is_watched() -> bool {
    WATCHED.load(Ordering::Acquire)
}

/// Whether the menu bar should offer the window back.
pub fn is_minimized() -> bool {
    MINIMIZED.load(Ordering::Acquire)
}

fn set_minimized(app: &AppHandle, minimized: bool) {
    if MINIMIZED.swap(minimized, Ordering::AcqRel) != minimized {
        super::minimized::refresh(app);
    }
}

fn in_progress(phase: LivePhase) -> bool {
    matches!(phase, LivePhase::Recording | LivePhase::Finishing)
}

fn publish(app: &AppHandle) {
    if is_watched() {
        let state = lock(&STATE).shown.clone();
        let _ = app.emit(STATE_EVENT, state);
    }
}

fn with_db(app: &AppHandle, run: impl FnOnce(&rusqlite::Connection) -> Result<()>) {
    let result = db::path(app)
        .and_then(|p| db::open(&p))
        .and_then(|conn| run(&conn));
    if let Err(e) = result {
        warn!("Live transcription could not use its database: {e}");
    }
}

/// A recording under way, as the ones transcribing it see it.
#[derive(Clone)]
pub struct Recording {
    id: u64,
    /// Its file's name while it's being recorded.
    key: String,
    samples: Arc<AtomicU64>,
}

impl Recording {
    /// A dictation in the middle of a call doesn't take the call's place in
    /// the window.
    fn begin(app: &AppHandle, source: LiveSource, key: String) -> Self {
        let recording = Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            key,
            samples: Arc::default(),
        };
        {
            let mut s = lock(&STATE);
            let in_a_call = s.shown.source == LiveSource::Call && in_progress(s.shown.phase);
            if source == LiveSource::Call || !in_a_call {
                s.recording = recording.id;
                s.computer.clear();
                s.own.clear();
                s.shown = LiveState {
                    enabled: s.shown.enabled,
                    phase: LivePhase::Recording,
                    source,
                    started_at: Some(chrono::Utc::now().timestamp_millis()),
                    lines: Vec::new(),
                    preview: String::new(),
                    own_preview: String::new(),
                    recorded_ms: 0,
                    done_ms: 0,
                    entry_id: None,
                };
            }
        }
        publish(app);
        recording
    }

    fn change(&self, app: &AppHandle, change: impl FnOnce(&mut Inner)) {
        {
            let mut s = lock(&STATE);
            if s.recording != self.id {
                return;
            }
            s.shown.recorded_ms =
                self.samples.load(Ordering::Relaxed) as i64 / SAMPLES_PER_MS as i64;
            change(&mut s);
        }
        publish(app);
    }

    fn heard(&self, samples: usize) -> usize {
        let before = self.samples.fetch_add(samples as u64, Ordering::Relaxed);
        before as usize + samples
    }

    /// Keeps a transcribed piece and shows its text.
    pub fn piece(&self, app: &AppHandle, piece: &Piece, text: String) {
        // A short dictation leaves nothing behind but its history entry.
        if self.samples.load(Ordering::Relaxed) as usize >= backup::KEEP_FROM {
            with_db(app, |conn| pieces::save(conn, &self.key, piece));
        }
        let start_ms = (piece.from / SAMPLES_PER_MS) as i64;
        self.change(app, |s| {
            s.shown.done_ms = (piece.to / SAMPLES_PER_MS) as i64;
            s.shown.preview.clear();
            if !text.is_empty() {
                s.shown.lines.push(LiveLine {
                    start_ms,
                    text,
                    own: false,
                });
            }
            if s.shown.source == LiveSource::Call {
                let end_ms = s.shown.done_ms;
                let phrases = own_voice::phrases(&piece.transcript, start_ms, end_ms, 0);
                s.computer.extend(phrases);
                s.place_own();
            }
        });
    }

    /// Like [`Self::piece`], for the user's side of a call.
    fn own_piece(&self, app: &AppHandle, piece: &Piece) {
        let key = format!("{}{}", self.key, sides::OWN);
        with_db(app, |conn| pieces::save(conn, &key, piece));
        let start_ms = (piece.from / SAMPLES_PER_MS) as i64;
        let end_ms = (piece.to / SAMPLES_PER_MS) as i64;
        self.change(app, |s| {
            s.shown.own_preview.clear();
            let phrases = own_voice::phrases(&piece.transcript, start_ms, end_ms, 0);
            s.own.extend(phrases);
            s.place_own();
        });
    }

    pub fn preview(&self, app: &AppHandle, text: String) {
        self.change(app, |s| s.shown.preview = text);
    }

    fn own_preview(&self, app: &AppHandle, text: String) {
        self.change(app, |s| s.shown.own_preview = text);
    }

    fn phase(&self, app: &AppHandle, phase: LivePhase, entry_id: Option<i64>) {
        self.change(app, |s| {
            s.shown.phase = phase;
            s.shown.entry_id = entry_id;
            if phase == LivePhase::Done || phase == LivePhase::Idle {
                s.shown.preview.clear();
                s.shown.own_preview.clear();
            }
        });
        if !in_progress(lock(&STATE).shown.phase) {
            set_minimized(app, false);
        }
    }
}

// ---- Dictation ----

struct Dictation {
    recording: Recording,
    backup: Backup,
    /// Its history entry and file, once it has them.
    saved: Option<(i64, String)>,
}

/// A dictation is about to start: follow it.
pub fn dictation_started(app: &AppHandle) {
    let started = || -> Result<Dictation> {
        let (_, recordings) = db::history_paths(app)?;
        let key = format!("live-{}.wav", chrono::Utc::now().timestamp_millis());
        let recording = Recording::begin(app, LiveSource::Dictation, key.clone());
        let handle = app.clone();
        let backup = Backup::start(recordings.join(&key), move || {
            with_db(&handle, |conn| {
                conn.execute(
                    "INSERT INTO live_recordings (file_name) VALUES (?1)",
                    [&key],
                )?;
                Ok(())
            });
        });
        Ok(Dictation {
            recording,
            backup,
            saved: None,
        })
    };
    match started() {
        Ok(dictation) => {
            *lock(&DICTATION) = Some(dictation);
            DICTATING.store(true, Ordering::Release);
        }
        Err(e) => warn!("Can't follow this dictation: {e}"),
    }
}

/// The dictation being recorded or finished, for `decode::Watch`.
pub fn current_dictation() -> Option<Recording> {
    lock(&DICTATION).as_ref().map(|d| d.recording.clone())
}

/// A frame of the dictation, on the microphone's delivery thread.
pub fn dictation_heard(frame: &[f32]) {
    if !DICTATING.load(Ordering::Acquire) {
        return;
    }
    if let Some(d) = lock(&DICTATION).as_ref() {
        d.recording.heard(frame.len());
        d.backup.push(frame);
    }
}

pub fn dictation_stopping(app: &AppHandle) {
    if let Some(recording) = current_dictation() {
        recording.phase(app, LivePhase::Finishing, None);
    }
}

/// The dictation is in the history, with its own recording.
pub fn dictation_saved(entry_id: i64, file_name: &str) {
    if let Some(d) = lock(&DICTATION).as_mut() {
        d.saved = Some((entry_id, file_name.to_string()));
    }
}

/// The text of a model that streams (`emit_stream_text`), as one line.
pub fn dictation_streamed(app: &AppHandle, committed: &str, preview: &str) {
    if let Some(recording) = current_dictation() {
        recording.change(app, |s| {
            s.shown.done_ms = s.shown.recorded_ms;
            s.shown.preview = preview.to_string();
            s.shown.lines = vec![LiveLine {
                start_ms: 0,
                text: committed.to_string(),
                own: false,
            }];
        });
    }
}

/// The dictation is over. One that ended without reaching the history, for
/// whatever reason, is recovered from its copy; a cancelled one only if long.
pub fn dictation_over(app: &AppHandle, cancelled: bool) {
    DICTATING.store(false, Ordering::Release);
    let Some(d) = lock(&DICTATION).take() else {
        return;
    };
    let key = d.recording.key.clone();
    let (file, samples) = d.backup.close();
    let keep = !cancelled || samples >= KEEP_CANCELLED_FROM;
    match (d.saved, file) {
        (Some((entry_id, file_name)), file) => {
            with_db(app, |conn| pieces::rename(conn, &key, &file_name));
            discard(app, &key, file.as_deref());
            d.recording.phase(app, LivePhase::Done, Some(entry_id));
        }
        (None, Some(_)) if keep => {
            info!("This dictation didn't reach the history; recovering it from its copy");
            let app = app.clone();
            std::thread::spawn(move || match recover(&app, &key) {
                Ok(id) => d.recording.phase(&app, LivePhase::Done, id),
                Err(e) => {
                    warn!("Could not recover {key}: {e}");
                    d.recording.phase(&app, LivePhase::Idle, None);
                }
            });
        }
        (None, file) => {
            with_db(app, |conn| pieces::forget(conn, &key));
            discard(app, &key, file.as_deref());
            d.recording.phase(app, LivePhase::Idle, None);
        }
    }
}

fn discard(app: &AppHandle, key: &str, file: Option<&Path>) {
    let Some(file) = file else { return };
    if let Err(e) = std::fs::remove_file(file) {
        warn!("Could not delete {key}: {e}");
    }
    with_db(app, |conn| forget_recording(conn, key));
}

fn forget_recording(conn: &rusqlite::Connection, key: &str) -> Result<()> {
    conn.execute("DELETE FROM live_recordings WHERE file_name = ?1", [key])?;
    Ok(())
}

/// Puts a dictation's copy in the history and transcribes what's missing.
/// `None` if there was nothing left to recover.
fn recover(app: &AppHandle, key: &str) -> Result<Option<i64>> {
    let (_, recordings) = db::history_paths(app)?;
    let path = recordings.join(key);
    let readable = super::dashboard::audio_duration_ms(&path).unwrap_or(0) > 0;
    let conn = db::open(&db::path(app)?)?;
    // Forgotten first: a recording that crashes Handy must not do it again.
    forget_recording(&conn, key)?;
    if !readable {
        pieces::forget(&conn, key)?;
        return Ok(None);
    }
    let portuguese = crate::settings::get_settings(app)
        .app_language
        .starts_with("pt");
    let title = if portuguese {
        "Gravação recuperada"
    } else {
        "Recovered recording"
    };
    let hm = Arc::clone(&app.state::<Arc<HistoryManager>>());
    let entry = hm.save_file_entry(key.into(), title.into())?;
    let text = transcribe_file(app, key)?;
    hm.update_transcription(entry.id, text.text, None, None, text.language)?;
    info!("Recovered {key} as entry {}", entry.id);
    Ok(Some(entry.id))
}

/// A recording's whole text, transcribing only what wasn't yet. Each new piece
/// is kept, so separating the voices afterwards doesn't transcribe it again.
pub fn transcribe_file(app: &AppHandle, file_name: &str) -> Result<Transcription> {
    let (_, recordings) = db::history_paths(app)?;
    let sides = Sides::open(&recordings.join(file_name))?;
    let tm = Arc::clone(&app.state::<Arc<TranscriptionManager>>());
    let control = speakers::YieldToDictation { app };
    tm.set_job_active(true);
    let text = sides.text(app, &tm, &control, &mut |_, _| {});
    tm.set_job_active(false);
    if !crate::tray::dictation_in_progress(app) {
        tm.maybe_unload_immediately("recording transcription");
    }
    text?.ok_or_else(|| anyhow!("Cancelled"))
}

/// Transcribes a recorded call again, both sides of it. `None` for any other
/// recording, and `Some(None)` if `control` stopped it.
pub fn transcribe_call_again(
    app: &AppHandle,
    file_name: &str,
    control: &dyn ChunkControl,
) -> Result<Option<Option<Transcription>>> {
    let (_, recordings) = db::history_paths(app)?;
    let path = recordings.join(file_name);
    if calls::tracks::Tracks::open(&path)?.is_none() {
        return Ok(None);
    }
    let conn = db::open(&db::path(app)?)?;
    pieces::forget(&conn, file_name)?;
    pieces::forget(&conn, &format!("{file_name}{}", sides::OWN))?;
    let tm = Arc::clone(&app.state::<Arc<TranscriptionManager>>());
    let text = Sides::open(&path)?.text(app, &tm, control, &mut |done, total| {
        control.progress(done, total)
    })?;
    Ok(Some(text))
}

/// Pieces already transcribed of a recording in the history, if any.
pub fn known_pieces(app: &AppHandle, key: &str) -> Vec<Piece> {
    let load = || -> Result<Vec<Piece>> { pieces::load(&db::open(&db::path(app)?)?, key) };
    load().unwrap_or_else(|e| {
        warn!("Could not read what was already transcribed: {e}");
        Vec::new()
    })
}

// ---- Calls ----

/// The thread transcribing a call, until [`call_text`] takes over.
struct CallInProgress {
    file_name: String,
    recording: Recording,
    workers: [JoinHandle<()>; 2],
}

/// A call being recorded and transcribed at once.
pub struct Call {
    recording: Recording,
    mic: mpsc::Sender<Vec<f32>>,
    computer: mpsc::Sender<Vec<f32>>,
}

impl Call {
    /// The microphone may come later than the computer's sound.
    pub fn heard(&self, mic: &[f32], computer: &[f32]) {
        self.recording.heard(computer.len());
        let _ = self.mic.send(mic.to_vec());
        let _ = self.computer.send(computer.to_vec());
    }
}

/// Transcribes the call recorded in `file_name` as it goes, if that's on.
pub fn call_started(app: &AppHandle, file_name: &str) -> Option<Call> {
    if !enabled() {
        return None;
    }
    let recording = Recording::begin(app, LiveSource::Call, file_name.to_string());
    // Each side on its own: together, only the louder one would be written.
    let follow = |own: bool| {
        let (audio, arriving) = mpsc::channel();
        let (handle, following) = (app.clone(), recording.clone());
        let worker = std::thread::spawn(move || {
            let tm = Arc::clone(&handle.state::<Arc<TranscriptionManager>>());
            let result = tm.transcribe_live(
                &arriving,
                own,
                &speakers::YieldToDictation { app: &handle },
                &mut |piece, text| match own {
                    true => following.own_piece(&handle, &piece),
                    false => following.piece(&handle, &piece, text),
                },
                &mut |text| match own {
                    true => following.own_preview(&handle, text),
                    false => following.preview(&handle, text),
                },
            );
            if let Err(e) = result {
                warn!("The call can't be transcribed while it's recorded: {e}");
            }
        });
        (audio, worker)
    };
    let (mic, own_worker) = follow(true);
    let (computer, worker) = follow(false);
    *lock(&CALL) = Some(CallInProgress {
        file_name: file_name.to_string(),
        recording: recording.clone(),
        workers: [own_worker, worker],
    });
    Some(Call {
        recording,
        mic,
        computer,
    })
}

/// The recording ended; what is left is transcribed by [`call_text`].
pub fn call_stopped(app: &AppHandle, call: Option<Call>) -> Option<Recording> {
    let call = call?;
    call.recording.phase(app, LivePhase::Finishing, None);
    Some(call.recording)
}

/// The text of a call transcribed while it was recorded, once its last pieces
/// are done, and what to call [`call_over`] with when it's saved. `None` if it
/// wasn't.
pub fn call_text(app: &AppHandle, file_name: &str) -> Result<Option<(Transcription, Recording)>> {
    let call = lock(&CALL).take_if(|c| c.file_name == file_name);
    let Some(call) = call else {
        return Ok(None);
    };
    // Even if it failed, the pieces before that are kept: the rest is done now.
    for worker in call.workers {
        let _ = worker.join();
    }
    Ok(Some((transcribe_file(app, file_name)?, call.recording)))
}

/// The call is in the history, or was dropped with no `entry_id`.
pub fn call_over(app: &AppHandle, recording: Option<&Recording>, entry_id: Option<i64>) {
    if let Some(recording) = recording {
        let phase = match entry_id {
            Some(_) => LivePhase::Done,
            None => LivePhase::Idle,
        };
        recording.phase(app, phase, entry_id);
    }
}

/// While held, the entry's text is still provisional: its voices are being
/// separated, so it's too early to summarize it.
pub struct Settling(i64);

pub fn settling(entry_id: i64) -> Settling {
    lock(&SETTLING).push(entry_id);
    Settling(entry_id)
}

impl Drop for Settling {
    fn drop(&mut self) {
        lock(&SETTLING).retain(|id| *id != self.0);
    }
}

pub fn is_settling(entry_id: i64) -> bool {
    lock(&SETTLING).contains(&entry_id)
}

// ---- Setup and commands ----

/// Read the setting and recover what a sudden quit left behind. Call once,
/// after the history manager is set up.
pub fn init(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    window::prepare(app);
    // To look at the window without a recording: see `fork-mac-check.yml`.
    if cfg!(debug_assertions) && std::env::var_os("HANDY_FORK_SHOW_LIVE").is_some() {
        fork_live_show(app.clone(), true);
    }
    let mut left: Vec<String> = Vec::new();
    with_db(app, |conn| {
        let off: bool = conn.query_row(
            "SELECT COUNT(*) > 0 FROM fork_settings WHERE key = ?1 AND value = '0'",
            [SETTING],
            |r| r.get(0),
        )?;
        lock(&STATE).shown.enabled = !off;
        left = conn
            .prepare("SELECT file_name FROM live_recordings")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(())
    });
    if left.is_empty() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(10));
        for key in left {
            match recover(&app, &key) {
                Ok(_) => {}
                Err(e) => warn!("Could not recover {key}: {e}"),
            }
        }
    });
}

#[tauri::command]
#[specta::specta]
pub fn fork_live_state() -> LiveState {
    lock(&STATE).shown.clone()
}

/// Show the text of what's being recorded, or hide it.
#[tauri::command]
#[specta::specta]
pub fn fork_live_show(app: AppHandle, open: bool) {
    WATCHED.store(open, Ordering::Release);
    window::set_open(&app, open);
    publish(&app);
    let phase = lock(&STATE).shown.phase;
    set_minimized(&app, !open && in_progress(phase));
}

/// Stop recording and finish the transcription.
#[tauri::command]
#[specta::specta]
pub fn fork_live_stop(app: AppHandle) {
    let source = lock(&STATE).shown.source;
    match source {
        LiveSource::Call => calls::fork_call_stop(),
        LiveSource::Dictation => super::overlay_stop::fork_overlay_stop(app),
    }
}

/// Copy the text so far. Done here because the window never has the focus,
/// which a page needs to write to the clipboard.
#[tauri::command]
#[specta::specta]
pub fn fork_live_copy(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    let text = {
        let s = lock(&STATE);
        let lines = s.shown.lines.iter().map(|l| l.text.as_str());
        let all: Vec<&str> = lines
            .chain([s.shown.preview.as_str(), s.shown.own_preview.as_str()])
            .filter(|t| !t.trim().is_empty())
            .collect();
        all.join("\n\n")
    };
    app.clipboard().write_text(text).map_err(|e| e.to_string())
}

/// Show the finished recording in the main window.
#[tauri::command]
#[specta::specta]
pub fn fork_live_open_entry(app: AppHandle) {
    let entry_id = lock(&STATE).shown.entry_id;
    if let Some(entry_id) = entry_id {
        crate::show_main_window(&app);
        let _ = app.emit_to("main", OPEN_EVENT, (entry_id, false));
        fork_live_show(app, false);
    }
}

/// Whether to transcribe recordings while they're made.
#[tauri::command]
#[specta::specta]
pub fn fork_live_set_enabled(app: AppHandle, enabled: bool) -> Result<(), String> {
    db::path(&app)
        .and_then(|p| db::open(&p))
        .and_then(|conn| {
            conn.execute(
                "INSERT OR REPLACE INTO fork_settings (key, value) VALUES (?1, ?2)",
                [SETTING, if enabled { "1" } else { "0" }],
            )?;
            Ok(())
        })
        .map_err(|e| e.to_string())?;
    lock(&STATE).shown.enabled = enabled;
    publish(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_users_lines_go_where_they_were_said_without_the_echo() {
        let phrase = |start_ms: i64, text: &str| SpeakerSegment {
            start_ms,
            end_ms: start_ms + 4000,
            speaker: 0,
            text: text.into(),
        };
        let line = |start_ms, text: &str, own| LiveLine {
            start_ms,
            text: text.into(),
            own,
        };
        let mut shown = lock(&STATE).shown.clone();
        shown.lines = vec![line(30_000, "Combinado então.", false)];
        let mut inner = Inner {
            recording: 1,
            shown,
            computer: Vec::new(),
            own: vec![
                phrase(1000, "Vamos começar a reunião de hoje agora."),
                phrase(9000, "Podem me ouvir?"),
            ],
        };
        let texts = |inner: &Inner| -> Vec<String> {
            inner.shown.lines.iter().map(|l| l.text.clone()).collect()
        };
        inner.place_own();
        assert_eq!(
            texts(&inner),
            [
                "Vamos começar a reunião de hoje agora.",
                "Podem me ouvir?",
                "Combinado então."
            ]
        );

        // The computer's words come later and show that the first was an echo.
        inner.computer = vec![phrase(1200, "Vamos começar a reunião de hoje agora.")];
        inner.shown.lines = vec![line(1200, "Vamos começar a reunião de hoje agora.", false)];
        inner.place_own();
        assert_eq!(
            texts(&inner),
            ["Vamos começar a reunião de hoje agora.", "Podem me ouvir?"]
        );
    }
}
