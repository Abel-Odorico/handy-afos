//! Calls: notices when a call starts, offers to transcribe it, and records
//! only after the user accepts. When the call ends the recording joins Handy's
//! history as a file, separated by voice (see `speakers.rs`).
//!
//! `tracker.rs` decides what is a call, `recorder.rs` and `mixer.rs` record,
//! `macos.rs` talks to CoreAudio, and `window.rs` shows the card.

use anyhow::{anyhow, bail, Result};
#[cfg(target_os = "macos")]
use log::debug;
use log::{info, warn};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, LazyLock, Mutex, MutexGuard};
use std::time::Duration;
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager};

use super::{db, live, speakers};
use crate::managers::history::HistoryManager;

#[cfg(target_os = "macos")]
mod macos;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod mixer;
#[cfg(target_os = "macos")]
mod mute_macos;
mod recorder;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod tracker;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod voice;
mod window;

use tracker::CallApp;
use voice::{Choice, Judge, Mute, Verdict};

/// Carries a [`CallState`] whenever it changes.
const STATE_EVENT: &str = "fork-call-state";
/// Asks the main window to show a finished call.
const OPEN_EVENT: &str = "fork-open-entry";

#[cfg(target_os = "macos")]
const POLL: Duration = Duration::from_secs(2);
/// How often the call's mute is read while recording.
const MUTE_POLL: Duration = Duration::from_millis(250);
/// An unanswered offer then shrinks to a reminder, up until the call ends.
const OFFER_FOR: Duration = Duration::from_secs(60);
/// How long the example offer stays up.
const EXAMPLE_FOR: Duration = Duration::from_secs(15);
/// How many calls the "latest" list remembers.
const NOTICES: usize = 8;
/// How long "it's ready" stays up.
const DONE_FOR: Duration = Duration::from_secs(30);
/// Shorter recordings are a misclick, not a call.
const MIN_RECORDING_MS: i64 = 1500;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum CallPhase {
    Idle,
    /// A call started and the user hasn't answered.
    Offer,
    Recording,
    /// Separating voices and transcribing.
    Processing,
    Done,
    Failed,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct CallAppInfo {
    pub id: String,
    pub name: String,
}

impl From<CallApp> for CallAppInfo {
    fn from(app: CallApp) -> Self {
        Self {
            id: app.id.into(),
            name: app.name.into(),
        }
    }
}

/// Whether the user's own voice is being recorded, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum VoiceState {
    /// Recorded: the call isn't muted.
    Recording,
    /// Recorded because the user said so; the call's mute can't be read.
    RecordingUnchecked,
    /// Not recorded: muted in the call.
    Muted,
    /// Not recorded: the call's mute can't be read.
    Unknown,
    /// Not recorded: the user turned it off.
    Off,
}

fn voice_state(mute: Mute, choice: Choice) -> VoiceState {
    match (choice, mute) {
        (Choice::Off, _) => VoiceState::Off,
        (_, Mute::Muted) => VoiceState::Muted,
        (_, Mute::Open) => VoiceState::Recording,
        (Choice::On, Mute::Unknown) => VoiceState::RecordingUnchecked,
        (Choice::Follow, Mute::Unknown) => VoiceState::Unknown,
    }
}

/// What became of a call Handy noticed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum CallOutcome {
    /// The offer is on the screen.
    Waiting,
    Accepted,
    Declined,
    /// The call ended without an answer.
    Unanswered,
    /// Offers are off, or off for this app.
    NotAsked,
    /// Not an app Handy knows makes calls, so it didn't offer.
    UnknownApp,
}

/// One line of "latest calls", so the user can tell a call Handy missed from
/// an offer they didn't see.
#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct CallNotice {
    /// Unix milliseconds.
    pub at: i64,
    pub app: String,
    pub outcome: CallOutcome,
}

/// What the card and the Participants tab show.
#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct CallState {
    /// Whether this computer can detect calls and record its own sound.
    pub supported: bool,
    /// Whether to offer when a call starts.
    pub enabled: bool,
    /// Whether the offer plays a sound.
    pub sound: bool,
    /// Apps never to ask about.
    pub ignored: Vec<CallAppInfo>,
    /// The latest calls noticed, newest first.
    pub notices: Vec<CallNotice>,
    pub phase: CallPhase,
    /// The offer went unanswered for a while and is now a small reminder.
    pub reminder: bool,
    /// The offer only shows what one looks like.
    pub example: bool,
    /// The call `phase` is about; `None` when started by hand.
    pub app: Option<CallAppInfo>,
    /// The call going on now, answered or not.
    pub current: Option<CallAppInfo>,
    /// Unix milliseconds, while recording.
    pub started_at: Option<i64>,
    /// The user's own voice, while recording.
    pub voice: Option<VoiceState>,
    /// The call's history entry, once recorded.
    pub entry_id: Option<i64>,
    /// Done, with who said what; otherwise only the text.
    pub separated: bool,
    /// Done, but only the microphone was heard.
    pub mic_only: bool,
    pub error: Option<String>,
}

struct Inner {
    enabled: bool,
    sound: bool,
    ignored: Vec<CallApp>,
    /// Newest first.
    notices: Vec<CallNotice>,
    phase: CallPhase,
    reminder: bool,
    example: bool,
    app: Option<CallApp>,
    /// Calls going on, oldest first.
    current: Vec<CallApp>,
    started_at: Option<i64>,
    choice: Choice,
    mute: Mute,
    entry_id: Option<i64>,
    separated: bool,
    mic_only: bool,
    error: Option<String>,
    /// The user closed the card for this phase.
    dismissed: bool,
    /// Ends the recording under way.
    stop: Option<Arc<AtomicBool>>,
    /// Bumped on every phase change, so a timeout only ends its own phase.
    generation: u64,
}

static STATE: LazyLock<Mutex<Inner>> = LazyLock::new(|| {
    Mutex::new(Inner {
        enabled: true,
        sound: true,
        ignored: Vec::new(),
        notices: Vec::new(),
        phase: CallPhase::Idle,
        reminder: false,
        example: false,
        app: None,
        current: Vec::new(),
        started_at: None,
        choice: Choice::Follow,
        mute: Mute::Unknown,
        entry_id: None,
        separated: false,
        mic_only: false,
        error: None,
        dismissed: false,
        stop: None,
        generation: 0,
    })
});

fn state() -> MutexGuard<'static, Inner> {
    STATE.lock().unwrap_or_else(|p| p.into_inner())
}

fn supported() -> bool {
    #[cfg(target_os = "macos")]
    return macos::supported();
    #[cfg(not(target_os = "macos"))]
    false
}

impl Inner {
    fn enter(&mut self, phase: CallPhase, app: Option<CallApp>) -> u64 {
        self.phase = phase;
        self.app = app;
        self.reminder = false;
        self.example = false;
        self.started_at = None;
        self.choice = Choice::Follow;
        self.mute = Mute::Unknown;
        self.entry_id = None;
        self.separated = false;
        self.mic_only = false;
        self.error = None;
        self.dismissed = false;
        self.generation += 1;
        self.generation
    }

    fn note(&mut self, app: &str, outcome: CallOutcome) {
        self.notices.insert(
            0,
            CallNotice {
                at: chrono::Utc::now().timestamp_millis(),
                app: app.into(),
                outcome,
            },
        );
        self.notices.truncate(NOTICES);
    }

    /// Says how the offer on the screen ended, if there is one.
    fn settle(&mut self, outcome: CallOutcome) {
        for notice in &mut self.notices {
            if notice.outcome == CallOutcome::Waiting {
                notice.outcome = outcome;
            }
        }
    }

    fn snapshot(&self) -> CallState {
        CallState {
            supported: supported(),
            enabled: self.enabled,
            sound: self.sound,
            notices: self.notices.clone(),
            reminder: self.reminder,
            example: self.example,
            ignored: self.ignored.iter().map(|a| (*a).into()).collect(),
            phase: self.phase,
            app: self.app.map(Into::into),
            current: self.current.first().map(|a| (*a).into()),
            started_at: self.started_at,
            voice: (self.phase == CallPhase::Recording)
                .then(|| voice_state(self.mute, self.choice)),
            entry_id: self.entry_id,
            separated: self.separated,
            mic_only: self.mic_only,
            error: self.error.clone(),
        }
    }

    /// The card's height, or `None` to hide it. Matches `CallCard.tsx`.
    fn card_height(&self) -> Option<f64> {
        if self.dismissed {
            return None;
        }
        match self.phase {
            CallPhase::Idle => None,
            CallPhase::Offer if self.reminder => Some(84.0),
            CallPhase::Offer => Some(196.0),
            CallPhase::Processing => Some(64.0),
            CallPhase::Recording => Some(116.0),
            CallPhase::Done | CallPhase::Failed => Some(120.0),
        }
    }
}

/// Tell the windows about the state, and show or hide the card.
fn publish(app: &AppHandle) {
    let (snapshot, height) = {
        let s = state();
        (s.snapshot(), s.card_height())
    };
    let _ = app.emit(STATE_EVENT, snapshot);
    window::update(app, height);
}

/// Keep the latest calls for the next time Handy opens.
fn save_notices(app: &AppHandle) {
    let notices = state().notices.clone();
    let saved = serde_json::to_string(&notices)
        .map_err(anyhow::Error::from)
        .and_then(|json| write_setting(app, "calls_notices", &json));
    if let Err(e) = saved {
        warn!("Could not save the latest calls: {e}");
    }
}

/// Shrink an unanswered offer to a reminder after a while.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn shrink(app: &AppHandle, generation: u64) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(OFFER_FOR);
        {
            let mut s = state();
            if s.generation != generation {
                return;
            }
            s.reminder = true;
        }
        publish(&app);
    });
}

/// Go back to idle after `delay` if nothing else happened meanwhile.
fn expire(app: &AppHandle, generation: u64, delay: Duration) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(delay);
        {
            let mut s = state();
            if s.generation != generation {
                return;
            }
            s.enter(CallPhase::Idle, None);
        }
        publish(&app);
    });
}

fn read_setting(app: &AppHandle, key: &str) -> Result<Option<String>> {
    use rusqlite::OptionalExtension;
    Ok(db::open(&db::path(app)?)?
        .query_row(
            "SELECT value FROM fork_settings WHERE key = ?1",
            [key],
            |r| r.get(0),
        )
        .optional()?)
}

fn write_setting(app: &AppHandle, key: &str, value: &str) -> Result<()> {
    db::open(&db::path(app)?)?.execute(
        "INSERT OR REPLACE INTO fork_settings (key, value) VALUES (?1, ?2)",
        [key, value],
    )?;
    Ok(())
}

/// Load the settings, finish what a sudden quit left behind, and start
/// watching for calls. Call once, after the history manager is set up.
pub fn init(app: &AppHandle) {
    {
        let mut s = state();
        if let Ok(Some(enabled)) = read_setting(app, "calls_enabled") {
            s.enabled = enabled == "1";
        }
        if let Ok(Some(ignored)) = read_setting(app, "calls_ignored") {
            s.ignored = ignored.split(',').filter_map(tracker::by_id).collect();
        }
        if let Ok(Some(sound)) = read_setting(app, "calls_sound") {
            s.sound = sound == "1";
        }
        if let Ok(Some(notices)) = read_setting(app, "calls_notices") {
            s.notices = serde_json::from_str(&notices).unwrap_or_default();
            // Handy quit with the offer up.
            s.settle(CallOutcome::Unanswered);
        }
    }
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(10));
        if let Err(e) = recover(&handle) {
            warn!("Could not recover interrupted calls: {e}");
        }
    });
    // Development only: pretend a call started, to see the card.
    #[cfg(debug_assertions)]
    if let Some(call) = std::env::var("HANDY_FORK_FAKE_CALL")
        .ok()
        .and_then(|id| tracker::by_id(&id))
    {
        let handle = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(5));
            on_event(&handle, tracker::CallEvent::Started(call));
        });
    }
    #[cfg(target_os = "macos")]
    if supported() {
        // Ready before the first call, like the recording overlay.
        window::prepare(app);
        let handle = app.clone();
        std::thread::spawn(move || watch(&handle));
    } else {
        warn!("Noticing calls needs macOS 14.2 or newer");
    }
}

#[cfg(target_os = "macos")]
fn watch(app: &AppHandle) {
    let mut tracker = tracker::CallTracker::default();
    let mut unknown = tracker::UnknownApps::default();
    let mut warned = false;
    let mut seen = Vec::new();
    loop {
        std::thread::sleep(POLL);
        // This thread never ends, so nothing else would free what macOS hands
        // over in each round.
        objc2::rc::autoreleasepool(|_| {
            let uses = match macos::audio_uses() {
                Ok(uses) => uses,
                Err(e) => {
                    if !std::mem::replace(&mut warned, true) {
                        warn!("Can't tell which apps are in a call: {e}");
                    }
                    return;
                }
            };
            let mut meetings: Vec<CallApp> = Vec::new();
            for call in uses.iter().filter_map(|u| tracker::identify(&u.bundle_id)) {
                if !meetings.contains(&call) && mute_macos::shows_meeting(call) {
                    meetings.push(call);
                }
            }
            // For the log: what the decision was made from, when it changes.
            let now: Vec<String> = uses
                .iter()
                .map(|u| format!("{} mic={} sound={}", u.bundle_id, u.input, u.output))
                .chain(meetings.iter().map(|m| format!("{} meeting window", m.id)))
                .collect();
            if now != seen {
                debug!("Using audio: [{}]", now.join(", "));
                seen = now;
            }
            for event in tracker.tick(Instant::now(), &uses, &meetings) {
                on_event(app, event);
            }
            for bundle_id in unknown.tick(Instant::now(), &uses) {
                info!("Call: {bundle_id} may be in one, but isn't a known call app");
                state().note(&bundle_id, CallOutcome::UnknownApp);
                save_notices(app);
                publish(app);
            }
        });
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn on_event(app: &AppHandle, event: tracker::CallEvent) {
    info!("Call: {event:?}");
    let offer = apply_event(&mut state(), event);
    save_notices(app);
    if offer.is_some() {
        window::move_to_user();
    }
    publish(app);
    if let Some(generation) = offer {
        if state().sound {
            window::chime(app);
        }
        shrink(app, generation);
    }
}

/// Returns the offer's generation when the event calls for one.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn apply_event(s: &mut Inner, event: tracker::CallEvent) -> Option<u64> {
    match event {
        tracker::CallEvent::Started(call) => {
            s.current.push(call);
            if s.phase == CallPhase::Recording {
                return None;
            }
            // A newer call takes the place of an offer nobody answered.
            if !s.enabled || s.ignored.contains(&call) {
                s.note(call.name, CallOutcome::NotAsked);
                return None;
            }
            s.settle(CallOutcome::Unanswered);
            s.note(call.name, CallOutcome::Waiting);
            Some(s.enter(CallPhase::Offer, Some(call)))
        }
        tracker::CallEvent::Ended(call) => {
            s.current.retain(|c| *c != call);
            if s.app == Some(call) {
                match s.phase {
                    CallPhase::Offer => {
                        s.settle(CallOutcome::Unanswered);
                        s.enter(CallPhase::Idle, None);
                    }
                    CallPhase::Recording => {
                        if let Some(stop) = &s.stop {
                            stop.store(true, Ordering::Release);
                        }
                    }
                    _ => {}
                }
            }
            None
        }
    }
}

/// Tells the recorder when the user's voice may be kept, until it stops
/// listening.
fn follow_mute(app: &AppHandle, call: Option<CallApp>, verdicts: &mpsc::Sender<Verdict>) {
    #[cfg(target_os = "macos")]
    let mut reader = call.map(mute_macos::MuteReader::new);
    let mut judge = Judge::default();
    loop {
        let began = Instant::now();
        let mute = match call {
            // Started by hand with no call around: there is no mute to respect.
            None => Mute::Open,
            #[cfg(target_os = "macos")]
            Some(call) => {
                let listening = macos::audio_uses().is_ok_and(|uses| {
                    uses.iter()
                        .any(|u| u.input && tracker::identify(&u.bundle_id) == Some(call))
                });
                match reader.as_mut() {
                    // An app that let go of the microphone hears nothing.
                    _ if !listening => Mute::Muted,
                    Some(reader) => reader.read(),
                    None => Mute::Unknown,
                }
            }
            #[cfg(not(target_os = "macos"))]
            Some(_) => Mute::Unknown,
        };
        let (open, changed) = {
            let mut s = state();
            let changed = std::mem::replace(&mut s.mute, mute) != mute;
            (voice::may_record(mute, s.choice), changed)
        };
        if changed {
            info!("The user's side of the call: {mute:?}");
            publish(app);
        }
        if let Some(verdict) = judge.reading(began, Instant::now(), open) {
            if verdicts.send(verdict).is_err() {
                return;
            }
        }
        std::thread::sleep(MUTE_POLL);
    }
}

/// Record until stopped, then hand the recording to the history. Runs on its
/// own thread for the whole call.
fn run_call(app: &AppHandle, title: String, stop: &AtomicBool) {
    let mut following = None;
    let result = (|| -> Result<(i64, bool)> {
        let (_, recordings) = db::history_paths(app)?;
        let file_name = format!("call-{}.wav", chrono::Utc::now().timestamp_millis());
        let path = recordings.join(&file_name);
        db::open(&db::path(app)?)?.execute(
            "INSERT INTO call_recordings (file_name, title) VALUES (?1, ?2)",
            [&file_name, &title],
        )?;
        let mic = crate::settings::get_settings(app).selected_microphone;
        let (sender, verdicts) = mpsc::channel();
        let call = state().app;
        let handle = app.clone();
        std::thread::spawn(move || follow_mute(&handle, call, &sender));
        let live = live::call_started(app, &file_name);
        let recorded = recorder::record(&path, mic.as_deref(), stop, &verdicts, &mut |audio| {
            if let Some(live) = &live {
                live.heard(audio);
            }
        });
        following = live::call_stopped(app, live);
        let recorded = match recorded {
            Ok(r) => r,
            Err(e) => {
                forget(app, &file_name)?;
                return Err(e);
            }
        };
        let entry_id = keep(app, &file_name, &title)?;
        Ok((entry_id, !recorded.system_heard))
    })();
    match result {
        Ok((entry_id, mic_only)) => {
            {
                let mut s = state();
                let call = s.app;
                s.stop = None;
                s.enter(CallPhase::Processing, call);
                s.entry_id = Some(entry_id);
                s.mic_only = mic_only;
            }
            publish(app);
            finish(app, entry_id, mic_only);
            live::call_over(app, following.as_ref(), Some(entry_id));
        }
        Err(e) => {
            warn!("Recording the call failed: {e}");
            live::call_over(app, following.as_ref(), None);
            {
                let mut s = state();
                let call = s.app;
                s.stop = None;
                s.enter(CallPhase::Failed, call);
                s.error = Some(e.to_string());
            }
            publish(app);
        }
    }
}

fn forget(app: &AppHandle, file_name: &str) -> Result<()> {
    db::open(&db::path(app)?)?.execute(
        "DELETE FROM call_recordings WHERE file_name = ?1",
        [file_name],
    )?;
    Ok(())
}

/// Move a finished recording into Handy's history, where it stays until the
/// user deletes it, even if transcribing it fails.
fn keep(app: &AppHandle, file_name: &str, title: &str) -> Result<i64> {
    let (_, recordings) = db::history_paths(app)?;
    let path = recordings.join(file_name);
    if super::dashboard::audio_duration_ms(&path).unwrap_or(0) < MIN_RECORDING_MS {
        let _ = std::fs::remove_file(&path);
        forget(app, file_name)?;
        bail!("The recording was too short");
    }
    let hm = Arc::clone(&app.state::<Arc<HistoryManager>>());
    let entry = hm.save_file_entry(file_name.into(), title.into())?;
    forget(app, file_name)?;
    Ok(entry.id)
}

/// Separate and transcribe a kept call, then say it's ready.
fn finish(app: &AppHandle, entry_id: i64, mic_only: bool) {
    let result = transcribe(app, entry_id);
    let done = {
        let mut s = state();
        // Another call may own the card by now; this one is in the history.
        let mine = s.phase == CallPhase::Processing && s.entry_id == Some(entry_id);
        if !mine && !(s.phase == CallPhase::Idle && result.is_ok()) {
            None
        } else {
            let call = s.app;
            match result {
                Ok(separated) => {
                    let generation = s.enter(CallPhase::Done, call);
                    s.entry_id = Some(entry_id);
                    s.separated = separated;
                    s.mic_only = mic_only;
                    Some(generation)
                }
                Err(e) => {
                    warn!("Transcribing the call failed: {e}");
                    s.enter(CallPhase::Failed, call);
                    s.entry_id = Some(entry_id);
                    s.error = Some(e.to_string());
                    None
                }
            }
        }
    };
    publish(app);
    if let Some(generation) = done {
        expire(app, generation, DONE_FOR);
    }
}

/// Returns whether the voices were separated.
fn transcribe(app: &AppHandle, entry_id: i64) -> Result<bool> {
    let hm = Arc::clone(&app.state::<Arc<HistoryManager>>());
    let entry = tauri::async_runtime::block_on(hm.get_entry_by_id(entry_id))?
        .ok_or_else(|| anyhow!("The recording was deleted"))?;
    // Transcribed while it was recorded: the text can be read right away, and
    // the voices only have to be told apart.
    let settling = live::settling(entry_id);
    let mut heard_language = None;
    match live::call_text(app, &entry.file_name) {
        Ok(Some((t, recording))) if !t.text.trim().is_empty() => {
            heard_language = t.language.clone();
            hm.update_transcription(entry_id, t.text, None, None, t.language)?;
            live::call_over(app, Some(&recording), Some(entry_id));
        }
        Ok(_) => {}
        Err(e) => warn!("The call's live text was lost: {e}"),
    }
    let (text, language, separated) = match speakers::run_when_free(app, entry_id, None) {
        Ok(result) if !result.segments.is_empty() => {
            let lines: Vec<_> = result.segments.into_iter().map(|s| s.text).collect();
            (lines.join("\n"), heard_language, true)
        }
        other => {
            // The text is worth having even without who said it.
            if let Err(e) = other {
                warn!("Could not separate the call's voices: {e}");
            }
            let transcription = live::transcribe_file(app, &entry.file_name)?;
            (transcription.text, transcription.language, false)
        }
    };
    if text.trim().is_empty() {
        bail!("No speech was found in the recording");
    }
    drop(settling);
    hm.update_transcription(entry_id, text, None, None, language)?;
    Ok(separated)
}

/// Finish calls that were being recorded when Handy quit.
fn recover(app: &AppHandle) -> Result<()> {
    let (_, recordings) = db::history_paths(app)?;
    let rows = {
        let conn = db::open(&db::path(app)?)?;
        let mut stmt = conn.prepare("SELECT file_name, title FROM call_recordings")?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows
    };
    for (file_name, title) in rows {
        // A call accepted in these first seconds is not a leftover.
        if state().stop.is_some() {
            return Ok(());
        }
        if !recordings.join(&file_name).is_file() {
            forget(app, &file_name)?;
            continue;
        }
        info!("Recovering the interrupted call {file_name}");
        match keep(app, &file_name, &title) {
            Ok(entry_id) => finish(app, entry_id, false),
            Err(e) => warn!("Could not recover {file_name}: {e}"),
        }
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn fork_call_state() -> CallState {
    state().snapshot()
}

/// Start recording: the call on offer or going on, or whatever is playing.
/// `title` names it in the history, in the user's language.
#[tauri::command]
#[specta::specta]
pub fn fork_call_start(app: AppHandle, title: String) -> Result<(), String> {
    if !supported() {
        return Err("Recording calls needs macOS 14.2 or newer".into());
    }
    let stop = Arc::new(AtomicBool::new(false));
    {
        let mut s = state();
        if s.stop.is_some() {
            return Err("A call is already being recorded".into());
        }
        s.settle(CallOutcome::Accepted);
        let call = match s.phase {
            CallPhase::Offer => s.app,
            _ => s.current.first().copied(),
        };
        s.enter(CallPhase::Recording, call);
        s.started_at = Some(chrono::Utc::now().timestamp_millis());
        s.stop = Some(Arc::clone(&stop));
    }
    publish(&app);
    save_notices(&app);
    std::thread::spawn(move || run_call(&app, title, &stop));
    Ok(())
}

/// Stop recording and transcribe.
#[tauri::command]
#[specta::specta]
pub fn fork_call_stop() {
    if let Some(stop) = &state().stop {
        stop.store(true, Ordering::Release);
    }
}

/// Record the user's own voice, or not, for the rest of this recording. Even
/// when on, a call known to be muted isn't recorded.
#[tauri::command]
#[specta::specta]
pub fn fork_call_set_voice(app: AppHandle, on: bool) {
    state().choice = if on { Choice::On } else { Choice::Off };
    publish(&app);
}

/// Close the card. An offer is declined for this call; a recording's card
/// stays, so recording is always visible.
#[tauri::command]
#[specta::specta]
pub fn fork_call_dismiss(app: AppHandle) {
    {
        let mut s = state();
        match s.phase {
            CallPhase::Recording => return,
            CallPhase::Processing => s.dismissed = true,
            _ => {
                s.settle(CallOutcome::Declined);
                s.enter(CallPhase::Idle, None);
            }
        }
    }
    publish(&app);
    save_notices(&app);
}

/// Show what an offer looks like, where it would show up.
#[tauri::command]
#[specta::specta]
pub fn fork_call_example(app: AppHandle) {
    let generation = {
        let mut s = state();
        if !matches!(
            s.phase,
            CallPhase::Idle | CallPhase::Done | CallPhase::Failed
        ) {
            return;
        }
        let generation = s.enter(CallPhase::Offer, None);
        s.example = true;
        generation
    };
    window::move_to_user();
    publish(&app);
    if state().sound {
        window::chime(&app);
    }
    expire(&app, generation, EXAMPLE_FOR);
}

/// Whether the offer plays a sound.
#[tauri::command]
#[specta::specta]
pub fn fork_call_set_sound(app: AppHandle, on: bool) -> Result<(), String> {
    write_setting(&app, "calls_sound", if on { "1" } else { "0" }).map_err(|e| e.to_string())?;
    state().sound = on;
    publish(&app);
    Ok(())
}

/// Show the finished call in the main window.
#[tauri::command]
#[specta::specta]
pub fn fork_call_open(app: AppHandle) {
    let (entry_id, separated) = {
        let s = state();
        (s.entry_id, s.separated)
    };
    crate::show_main_window(&app);
    if let Some(entry_id) = entry_id {
        let _ = app.emit_to("main", OPEN_EVENT, (entry_id, separated));
    }
    fork_call_dismiss(app);
}

/// Whether to offer when a call starts.
#[tauri::command]
#[specta::specta]
pub fn fork_call_set_enabled(app: AppHandle, enabled: bool) -> Result<(), String> {
    write_setting(&app, "calls_enabled", if enabled { "1" } else { "0" })
        .map_err(|e| e.to_string())?;
    {
        let mut s = state();
        s.enabled = enabled;
        if !enabled && s.phase == CallPhase::Offer {
            s.settle(CallOutcome::Declined);
            s.enter(CallPhase::Idle, None);
        }
    }
    publish(&app);
    Ok(())
}

/// Stop asking about an app, or ask again.
#[tauri::command]
#[specta::specta]
pub fn fork_call_set_ignored(app: AppHandle, app_id: String, ignored: bool) -> Result<(), String> {
    let call = tracker::by_id(&app_id).ok_or("Unknown app")?;
    let ids = {
        let mut s = state();
        s.ignored.retain(|a| *a != call);
        if ignored {
            s.ignored.push(call);
            if s.phase == CallPhase::Offer && s.app == Some(call) {
                s.settle(CallOutcome::Declined);
                s.enter(CallPhase::Idle, None);
            }
        }
        s.ignored.iter().map(|a| a.id).collect::<Vec<_>>().join(",")
    };
    publish(&app);
    write_setting(&app, "calls_ignored", &ids).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracker::{by_id, CallEvent};

    fn idle() -> Inner {
        Inner {
            enabled: true,
            sound: true,
            ignored: Vec::new(),
            notices: Vec::new(),
            phase: CallPhase::Idle,
            reminder: false,
            example: false,
            app: None,
            current: Vec::new(),
            started_at: None,
            choice: Choice::Follow,
            mute: Mute::Unknown,
            entry_id: None,
            separated: false,
            mic_only: false,
            error: None,
            dismissed: false,
            stop: None,
            generation: 0,
        }
    }

    #[test]
    fn offers_only_when_on_and_not_ignored() {
        let zoom = by_id("zoom").unwrap();
        let mut s = idle();
        assert!(apply_event(&mut s, CallEvent::Started(zoom)).is_some());
        assert_eq!(s.phase, CallPhase::Offer);
        // Never records on its own.
        assert!(s.stop.is_none());
        apply_event(&mut s, CallEvent::Ended(zoom));
        assert_eq!(s.phase, CallPhase::Idle);

        s.ignored.push(zoom);
        assert!(apply_event(&mut s, CallEvent::Started(zoom)).is_none());
        assert_eq!(s.phase, CallPhase::Idle);
        assert_eq!(s.current, vec![zoom]);

        let mut off = idle();
        off.enabled = false;
        assert!(apply_event(&mut off, CallEvent::Started(zoom)).is_none());
        assert_eq!(off.notices[0].outcome, CallOutcome::NotAsked);
    }

    #[test]
    fn a_new_call_replaces_an_unanswered_offer_and_the_list_tells_both() {
        let (zoom, teams) = (by_id("zoom").unwrap(), by_id("teams").unwrap());
        let mut s = idle();
        let first = apply_event(&mut s, CallEvent::Started(zoom));
        s.reminder = true;
        let second = apply_event(&mut s, CallEvent::Started(teams));
        assert!(second > first);
        assert_eq!(s.app, Some(teams));
        assert!(!s.reminder);
        let outcomes = |s: &Inner| s.notices.iter().map(|n| n.outcome).collect::<Vec<_>>();
        assert_eq!(
            outcomes(&s),
            [CallOutcome::Waiting, CallOutcome::Unanswered]
        );
        apply_event(&mut s, CallEvent::Ended(teams));
        assert_eq!(s.phase, CallPhase::Idle);
        assert_eq!(outcomes(&s)[0], CallOutcome::Unanswered);
    }

    #[test]
    fn a_recording_stops_with_its_own_call_and_ignores_others() {
        let (zoom, teams) = (by_id("zoom").unwrap(), by_id("teams").unwrap());
        let mut s = idle();
        apply_event(&mut s, CallEvent::Started(zoom));
        let stop = Arc::new(AtomicBool::new(false));
        s.enter(CallPhase::Recording, Some(zoom));
        s.stop = Some(Arc::clone(&stop));

        assert!(apply_event(&mut s, CallEvent::Started(teams)).is_none());
        apply_event(&mut s, CallEvent::Ended(teams));
        assert!(!stop.load(Ordering::Acquire));
        assert_eq!(s.phase, CallPhase::Recording);
        apply_event(&mut s, CallEvent::Ended(zoom));
        assert!(stop.load(Ordering::Acquire));
    }
}
