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

use super::minimized::{self, MinimizedCall};
use super::{db, live, speakers};
use crate::managers::history::HistoryManager;
use crate::tray::tray_enabled_for;

mod echo;
#[cfg(target_os = "macos")]
mod macos;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod mixer;
#[cfg(target_os = "macos")]
mod mute_macos;
mod recorder;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod tracker;
pub mod tracks;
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
/// An unanswered offer then leaves the screen for the menu bar, where it stays
/// until the call ends.
const OFFER_FOR: Duration = Duration::from_secs(30);
/// How long the example offer stays up.
const EXAMPLE_FOR: Duration = Duration::from_secs(15);
/// How many declined meetings are remembered, so rejoining one doesn't ask
/// again.
const DECLINED: usize = 8;
/// How many calls the "latest" list remembers.
const NOTICES: usize = 8;
/// How long "it's ready" stays up.
const DONE_FOR: Duration = Duration::from_secs(30);
/// Chrome takes some seconds to describe a page. After that, not knowing the
/// call's mute is something the user should hear about.
const UNSURE_AFTER: Duration = Duration::from_secs(10);
/// Failures the card has words for (`CallCard.tsx`).
const NO_SPEECH: &str = "no_speech";
const TOO_SHORT: &str = "too_short";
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
    /// Not recorded yet: looking for the call's mute.
    Checking,
    /// Not recorded: the call's mute can't be read.
    Unknown,
    /// Not recorded: the user turned it off.
    Off,
}

fn voice_state(mute: Mute, choice: Choice, unsure: bool) -> VoiceState {
    match (choice, mute) {
        (Choice::Off, _) => VoiceState::Off,
        (_, Mute::Muted) => VoiceState::Muted,
        (_, Mute::Open) => VoiceState::Recording,
        (Choice::On, Mute::Unknown) => VoiceState::RecordingUnchecked,
        (Choice::Follow, Mute::Unknown) if unsure => VoiceState::Unknown,
        (Choice::Follow, Mute::Unknown) => VoiceState::Checking,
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
    /// The card is away; the menu bar brings it back.
    pub minimized: bool,
    /// Whether there is a menu bar icon to minimize the card to.
    pub can_minimize: bool,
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
    /// The user's own voice was left out: the call's mute couldn't be read.
    pub voice_lost: bool,
    /// `no_speech`, `too_short` or, for the rest, what went wrong.
    pub error: Option<String>,
}

/// What a recording is missing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Heard {
    mic_only: bool,
    voice_lost: bool,
}

struct Inner {
    enabled: bool,
    sound: bool,
    ignored: Vec<CallApp>,
    /// Newest first.
    notices: Vec<CallNotice>,
    phase: CallPhase,
    minimized: bool,
    example: bool,
    app: Option<CallApp>,
    /// The code of the meeting on offer.
    meeting: Option<String>,
    declined: Vec<String>,
    /// A call that started while another was being recorded, with its code.
    waiting: Option<(CallApp, Option<String>)>,
    /// Calls going on, oldest first.
    current: Vec<CallApp>,
    started_at: Option<i64>,
    choice: Choice,
    mute: Mute,
    /// The mute has been unreadable for a while.
    unsure: bool,
    /// It was, at some point of this recording.
    was_unsure: bool,
    entry_id: Option<i64>,
    separated: bool,
    heard: Heard,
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
        minimized: false,
        example: false,
        app: None,
        meeting: None,
        declined: Vec::new(),
        waiting: None,
        current: Vec::new(),
        started_at: None,
        choice: Choice::Follow,
        mute: Mute::Unknown,
        unsure: false,
        was_unsure: false,
        entry_id: None,
        separated: false,
        heard: Heard::default(),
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
        self.minimized = false;
        self.meeting = None;
        self.example = false;
        self.started_at = None;
        self.choice = Choice::Follow;
        self.mute = Mute::Unknown;
        self.unsure = false;
        self.was_unsure = false;
        self.entry_id = None;
        self.separated = false;
        self.heard = Heard::default();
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

    fn snapshot(&self, can_minimize: bool) -> CallState {
        CallState {
            supported: supported(),
            enabled: self.enabled,
            sound: self.sound,
            notices: self.notices.clone(),
            minimized: self.minimized,
            can_minimize,
            example: self.example,
            ignored: self.ignored.iter().map(|a| (*a).into()).collect(),
            phase: self.phase,
            app: self.app.map(Into::into),
            current: self.current.first().map(|a| (*a).into()),
            started_at: self.started_at,
            voice: (self.phase == CallPhase::Recording)
                .then(|| voice_state(self.mute, self.choice, self.unsure)),
            entry_id: self.entry_id,
            separated: self.separated,
            mic_only: self.heard.mic_only,
            voice_lost: self.heard.voice_lost,
            error: self.error.clone(),
        }
    }

    /// The card's height, or `None` to hide it. Matches `CallCard.tsx`.
    fn card_height(&self) -> Option<f64> {
        if self.dismissed || self.minimized {
            return None;
        }
        match self.phase {
            CallPhase::Idle => None,
            CallPhase::Offer => Some(220.0),
            CallPhase::Processing => Some(64.0),
            CallPhase::Recording => Some(148.0),
            CallPhase::Done | CallPhase::Failed => Some(120.0),
        }
    }
}

/// Tell the windows about the state, and show or hide the card.
fn publish(app: &AppHandle) {
    let (snapshot, height) = {
        let s = state();
        (s.snapshot(tray_enabled_for(app)), s.card_height())
    };
    let _ = app.emit(STATE_EVENT, snapshot);
    window::update(app, height);
    minimized::refresh(app);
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

/// Send an unanswered offer to the menu bar after a while.
fn put_away(app: &AppHandle, generation: u64) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(OFFER_FOR);
        {
            let mut s = state();
            if s.generation != generation {
                return;
            }
            s.minimized = true;
        }
        publish(&app);
    });
}

/// What the card would show, while it's minimized.
pub fn minimized_card() -> Option<MinimizedCall> {
    let s = state();
    if !s.minimized {
        return None;
    }
    let app = s.app.map(|a| a.name);
    match s.phase {
        CallPhase::Offer => Some(MinimizedCall::Offer(app)),
        CallPhase::Recording => Some(MinimizedCall::Recording(app)),
        _ => None,
    }
}

/// Bring the card back, on the screen the user is on.
pub fn restore(app: &AppHandle) {
    let offer = {
        let mut s = state();
        s.minimized = false;
        // Its old timer is not for this second look.
        (s.phase == CallPhase::Offer).then(|| {
            s.generation += 1;
            s.generation
        })
    };
    window::move_to_user();
    publish(app);
    if let Some(generation) = offer {
        put_away(app, generation);
    }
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
            on_event(&handle, tracker::CallEvent::Started(call, None));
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
            let mut meetings: Vec<tracker::Meeting> = Vec::new();
            let mut looked = Vec::new();
            for call in uses.iter().filter_map(|u| tracker::identify(&u.bundle_id)) {
                if !looked.contains(&call) {
                    looked.push(call);
                    meetings.extend(mute_macos::meeting_window(call));
                }
            }
            // For the log: what the decision was made from, when it changes.
            let now: Vec<String> = uses
                .iter()
                .map(|u| format!("{} mic={} sound={}", u.bundle_id, u.input, u.output))
                .chain(
                    meetings
                        .iter()
                        .map(|m| format!("{} meeting window", m.app.id)),
                )
                .collect();
            if now != seen {
                debug!("Using audio: [{}]", now.join(", "));
                seen = now;
            }
            let recording = state().phase == CallPhase::Recording;
            for event in tracker.tick(Instant::now(), &uses, &meetings, recording) {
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
    // Without the meeting's code: the log may be shared.
    match &event {
        tracker::CallEvent::Started(call, _) => info!("Call: Started({})", call.id),
        tracker::CallEvent::Ended(call) => info!("Call: Ended({})", call.id),
    }
    let offer = apply_event(&mut state(), event);
    save_notices(app);
    match offer {
        Some(generation) => show_offer(app, generation),
        None => publish(app),
    }
}

fn show_offer(app: &AppHandle, generation: u64) {
    window::move_to_user();
    publish(app);
    if state().sound {
        window::chime(app);
    }
    put_away(app, generation);
}

/// Offer the call that started while another was being recorded.
fn offer_waiting(app: &AppHandle) {
    let offer = {
        let mut s = state();
        let waiting = s.waiting.take();
        waiting
            .filter(|(call, _)| s.current.contains(call))
            .and_then(|(call, code)| offer(&mut s, call, code))
    };
    if let Some(generation) = offer {
        save_notices(app);
        show_offer(app, generation);
    }
}

/// Ask about this call, if the user wants to be asked.
fn offer(s: &mut Inner, call: CallApp, code: Option<String>) -> Option<u64> {
    if !s.enabled || s.ignored.contains(&call) {
        s.note(call.name, CallOutcome::NotAsked);
        return None;
    }
    // Back in a meeting the user already said no to.
    if code.as_ref().is_some_and(|c| s.declined.contains(c)) {
        return None;
    }
    // A newer call takes the place of an offer nobody answered.
    s.settle(CallOutcome::Unanswered);
    s.note(call.name, CallOutcome::Waiting);
    let generation = s.enter(CallPhase::Offer, Some(call));
    s.meeting = code;
    Some(generation)
}

/// Returns the offer's generation when the event calls for one.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn apply_event(s: &mut Inner, event: tracker::CallEvent) -> Option<u64> {
    match event {
        tracker::CallEvent::Started(call, code) => {
            s.current.push(call);
            if s.phase == CallPhase::Recording {
                s.waiting = Some((call, code));
                return None;
            }
            offer(s, call, code)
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
    let mut unknown_since: Option<Instant> = None;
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
        unknown_since = (mute == Mute::Unknown).then(|| unknown_since.unwrap_or_else(Instant::now));
        let unsure = unknown_since.is_some_and(|since| since.elapsed() >= UNSURE_AFTER);
        let open = voice::may_record(mute, state().choice);
        if let Some(verdict) = judge.reading(began, Instant::now(), open) {
            if verdicts.send(verdict).is_err() {
                return;
            }
        }
        let (changed, doubt, chime) = {
            let mut s = state();
            // The recording just ended: the card is about something else now.
            if s.phase != CallPhase::Recording {
                drop(s);
                std::thread::sleep(MUTE_POLL);
                continue;
            }
            let changed = std::mem::replace(&mut s.mute, mute) != mute;
            let was = std::mem::replace(&mut s.unsure, unsure);
            let doubt = unsure && !was;
            // The user has to know that their voice is being left out.
            let left_out = unsure && s.choice == Choice::Follow;
            let tell = left_out && !s.was_unsure;
            if tell {
                s.minimized = false;
            }
            s.was_unsure |= left_out;
            (changed || tell, doubt, tell && s.sound)
        };
        if changed {
            info!("The user's side of the call: {mute:?}");
        }
        if doubt {
            #[cfg(target_os = "macos")]
            if let Some(reader) = &reader {
                warn!("Can't tell if the user is muted: {}", reader.report());
            }
        }
        if changed || doubt {
            publish(app);
        }
        if chime {
            window::chime(app);
        }
        std::thread::sleep(MUTE_POLL);
    }
}

/// Record until stopped, then hand the recording to the history. Runs on its
/// own thread for the whole call.
fn run_call(app: &AppHandle, title: String, stop: &AtomicBool) {
    let mut following = None;
    let result = (|| -> Result<(i64, Heard)> {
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
        let recorded = recorder::record(
            &path,
            mic.as_deref(),
            stop,
            &verdicts,
            &mut |mic, computer| {
                if let Some(live) = &live {
                    live.heard(mic, computer);
                }
            },
        );
        following = live::call_stopped(app, live);
        let recorded = match recorded {
            Ok(r) => r,
            Err(e) => {
                forget(app, &file_name)?;
                return Err(e);
            }
        };
        let entry_id = keep(app, &file_name, &title)?;
        let heard = Heard {
            mic_only: !recorded.system_heard,
            voice_lost: state().was_unsure && !recorded.mic_heard,
        };
        Ok((entry_id, heard))
    })();
    match result {
        Ok((entry_id, heard)) => {
            {
                let mut s = state();
                let call = s.app;
                let minimized = s.minimized;
                s.stop = None;
                s.enter(CallPhase::Processing, call);
                // Out of the way until the text is ready.
                s.minimized = minimized;
                s.entry_id = Some(entry_id);
                s.heard = heard;
            }
            publish(app);
            offer_waiting(app);
            finish(app, entry_id, heard);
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
            offer_waiting(app);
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
        bail!(TOO_SHORT);
    }
    let hm = Arc::clone(&app.state::<Arc<HistoryManager>>());
    let entry = hm.save_file_entry(file_name.into(), title.into())?;
    forget(app, file_name)?;
    Ok(entry.id)
}

/// Separate and transcribe a kept call, then say it's ready.
fn finish(app: &AppHandle, entry_id: i64, heard: Heard) {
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
                    s.heard = heard;
                    Some(generation)
                }
                Err(e) => {
                    warn!("Transcribing the call failed: {e}");
                    s.enter(CallPhase::Failed, call);
                    s.entry_id = Some(entry_id);
                    s.heard = heard;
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
        bail!(NO_SPEECH);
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
            Ok(entry_id) => finish(app, entry_id, Heard::default()),
            Err(e) => warn!("Could not recover {file_name}: {e}"),
        }
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn fork_call_state(app: AppHandle) -> CallState {
    state().snapshot(tray_enabled_for(&app))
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

/// Put the card away; the menu bar brings it back.
#[tauri::command]
#[specta::specta]
pub fn fork_call_minimize(app: AppHandle) {
    state().minimized = true;
    publish(&app);
}

/// Close the card. An offer is declined for this call; a recording's card can
/// only be minimized, so recording is always visible.
#[tauri::command]
#[specta::specta]
pub fn fork_call_dismiss(app: AppHandle) {
    {
        let mut s = state();
        match s.phase {
            CallPhase::Recording => return,
            CallPhase::Processing => s.dismissed = true,
            _ => {
                if let Some(code) = s.meeting.take() {
                    s.declined.insert(0, code);
                    s.declined.truncate(DECLINED);
                }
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
            minimized: false,
            example: false,
            app: None,
            meeting: None,
            declined: Vec::new(),
            waiting: None,
            current: Vec::new(),
            started_at: None,
            choice: Choice::Follow,
            mute: Mute::Unknown,
            entry_id: None,
            separated: false,
            unsure: false,
            was_unsure: false,
            heard: Heard::default(),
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
        assert!(apply_event(&mut s, CallEvent::Started(zoom, None)).is_some());
        assert_eq!(s.phase, CallPhase::Offer);
        // Never records on its own.
        assert!(s.stop.is_none());
        apply_event(&mut s, CallEvent::Ended(zoom));
        assert_eq!(s.phase, CallPhase::Idle);

        s.ignored.push(zoom);
        assert!(apply_event(&mut s, CallEvent::Started(zoom, None)).is_none());
        assert_eq!(s.phase, CallPhase::Idle);
        assert_eq!(s.current, vec![zoom]);

        let mut off = idle();
        off.enabled = false;
        assert!(apply_event(&mut off, CallEvent::Started(zoom, None)).is_none());
        assert_eq!(off.notices[0].outcome, CallOutcome::NotAsked);
    }

    #[test]
    fn a_new_call_replaces_an_unanswered_offer_and_the_list_tells_both() {
        let (zoom, teams) = (by_id("zoom").unwrap(), by_id("teams").unwrap());
        let mut s = idle();
        let first = apply_event(&mut s, CallEvent::Started(zoom, None));
        s.minimized = true;
        let second = apply_event(&mut s, CallEvent::Started(teams, None));
        assert!(second > first);
        assert_eq!(s.app, Some(teams));
        assert!(!s.minimized);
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
        apply_event(&mut s, CallEvent::Started(zoom, None));
        let stop = Arc::new(AtomicBool::new(false));
        s.enter(CallPhase::Recording, Some(zoom));
        s.stop = Some(Arc::clone(&stop));

        assert!(apply_event(&mut s, CallEvent::Started(teams, None)).is_none());
        apply_event(&mut s, CallEvent::Ended(teams));
        assert!(!stop.load(Ordering::Acquire));
        assert_eq!(s.phase, CallPhase::Recording);
        apply_event(&mut s, CallEvent::Ended(zoom));
        assert!(stop.load(Ordering::Acquire));
    }

    #[test]
    fn a_declined_meeting_is_not_offered_again_but_the_next_is() {
        let chrome = by_id("chrome").unwrap();
        let join = |code: &str| CallEvent::Started(chrome, Some(code.into()));
        let mut s = idle();
        s.declined.push("abc-defg-hij".into());
        assert!(apply_event(&mut s, join("abc-defg-hij")).is_none());
        assert_eq!(s.phase, CallPhase::Idle);
        apply_event(&mut s, CallEvent::Ended(chrome));
        assert!(apply_event(&mut s, join("klm-nopq-rst")).is_some());
        assert_eq!(s.meeting.as_deref(), Some("klm-nopq-rst"));
    }

    #[test]
    fn a_call_joined_while_another_is_recorded_waits_its_turn() {
        let zoom = by_id("zoom").unwrap();
        let mut s = idle();
        s.enter(CallPhase::Recording, None);
        assert!(apply_event(&mut s, CallEvent::Started(zoom, None)).is_none());
        assert_eq!(s.phase, CallPhase::Recording);
        assert_eq!(s.waiting, Some((zoom, None)));
    }

    #[test]
    fn only_a_lasting_doubt_is_shown_as_one() {
        let state = |mute, unsure| voice_state(mute, Choice::Follow, unsure);
        assert_eq!(state(Mute::Unknown, false), VoiceState::Checking);
        assert_eq!(state(Mute::Unknown, true), VoiceState::Unknown);
        assert_eq!(state(Mute::Open, false), VoiceState::Recording);
        assert_eq!(
            voice_state(Mute::Unknown, Choice::On, true),
            VoiceState::RecordingUnchecked
        );
    }
}
