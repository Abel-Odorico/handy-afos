//! Decides when a call starts and ends from which apps are using audio, and
//! which of them show a meeting window.
//! Pure logic: the readings come from `macos.rs`.

use std::time::{Duration, Instant};

/// Microphone and speakers together: a call, once it lasts this long.
const START_AFTER: Duration = Duration::from_secs(4);
/// Microphone alone may be a voice message, so it takes longer. Catches calls
/// whose sound this app doesn't report as its own, and empty meeting rooms.
const START_AFTER_MIC_ONLY: Duration = Duration::from_secs(45);
/// The same, in apps that have no voice messages.
const START_AFTER_MIC_ONLY_IN_MEETINGS: Duration = Duration::from_secs(12);
/// Apps let go of the microphone briefly when the user changes headsets.
const END_AFTER: Duration = Duration::from_secs(15);
/// Some apps let go of the microphone while the user is muted. The meeting's
/// window tells the call is still on, until the user looks at another tab;
/// then only the sound does, so it's trusted this long.
const END_AFTER_WHILE_PLAYING: Duration = Duration::from_secs(5 * 60);
/// How long a meeting goes on without the microphone to believe that.
const MUTED_FOR: Duration = Duration::from_secs(10);
/// An app this code doesn't know, using both this long, is worth telling.
const UNKNOWN_AFTER: Duration = Duration::from_secs(30);

/// An app people make calls with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallApp {
    /// Stable id, kept in the settings.
    pub id: &'static str,
    pub name: &'static str,
}

/// Bundle id prefixes, lowercase. Helper processes (`com.google.Chrome.helper`)
/// share their app's prefix. Browsers stand for Google Meet and other web calls.
const APPS: &[(&str, CallApp)] = &[
    ("us.zoom.", app("zoom", "Zoom")),
    ("com.microsoft.teams", app("teams", "Microsoft Teams")),
    ("net.whatsapp.", app("whatsapp", "WhatsApp")),
    ("com.apple.facetime", app("facetime", "FaceTime")),
    // FaceTime and iPhone calls run their audio in this system process.
    ("com.apple.avconferenced", app("facetime", "FaceTime")),
    ("com.tinyspeck.slackmacgap", app("slack", "Slack")),
    ("com.hnc.discord", app("discord", "Discord")),
    ("ru.keepcoder.telegram", app("telegram", "Telegram")),
    ("org.telegram.desktop", app("telegram", "Telegram")),
    ("com.tdesktop.telegram", app("telegram", "Telegram")),
    ("org.whispersystems.signal-desktop", app("signal", "Signal")),
    ("com.skype.", app("skype", "Skype")),
    ("com.cisco.webex", app("webex", "Webex")),
    ("com.webex.", app("webex", "Webex")),
    ("cisco-systems.spark", app("webex", "Webex")),
    ("com.google.chrome", app("chrome", "Google Chrome")),
    ("com.apple.safari", app("safari", "Safari")),
    ("com.apple.webkit.gpu", app("safari", "Safari")),
    ("com.microsoft.edgemac", app("edge", "Microsoft Edge")),
    ("org.mozilla.", app("firefox", "Firefox")),
    ("com.brave.browser", app("brave", "Brave")),
    ("company.thebrowser.", app("arc", "Arc")),
    ("com.operasoftware.opera", app("opera", "Opera")),
    ("com.vivaldi.", app("vivaldi", "Vivaldi")),
    ("org.chromium.", app("chromium", "Chromium")),
    ("com.openai.atlas", app("atlas", "ChatGPT Atlas")),
    ("ai.perplexity.comet", app("comet", "Comet")),
    ("app.zen-browser.", app("zen", "Zen")),
    ("com.duckduckgo.", app("duckduckgo", "DuckDuckGo")),
    ("com.kagi.kagimacos", app("orion", "Orion")),
];

const fn app(id: &'static str, name: &'static str) -> CallApp {
    CallApp { id, name }
}

pub fn identify(bundle_id: &str) -> Option<CallApp> {
    let bundle_id = bundle_id.to_lowercase();
    APPS.iter()
        .find(|(prefix, _)| bundle_id.starts_with(prefix))
        .map(|(_, app)| *app)
}

/// Whether a window with this title is a meeting going on (or its waiting
/// room). Browsers show the title of the page in front. Titles only add to
/// what the audio says: a meeting named otherwise is still found by its
/// microphone.
pub fn is_meeting_window(app: CallApp, title: &str) -> bool {
    let title = title.trim().to_lowercase();
    let teams = title.contains("microsoft teams")
        && ["meeting", "reunião", "call with", "chamada com"]
            .iter()
            .any(|start| title.starts_with(start));
    match app.id {
        "zoom" => ["meeting", "reunião", "webinar"]
            .iter()
            .any(|word| title.contains(word)),
        "teams" => teams,
        "slack" => title.starts_with("huddle"),
        "whatsapp" | "facetime" | "discord" | "telegram" | "signal" | "skype" | "webex" => false,
        _ => {
            teams
                || ["meet - ", "meet – ", "meet — "]
                    .iter()
                    .any(|start| title.starts_with(start))
                || title.contains("zoom meeting")
                || title.contains("jitsi meet")
        }
    }
}

/// The app with this id, from the settings.
pub fn by_id(id: &str) -> Option<CallApp> {
    APPS.iter().map(|(_, app)| *app).find(|app| app.id == id)
}

/// One process' use of audio right now.
#[derive(Clone, Debug)]
pub struct AudioUse {
    pub bundle_id: String,
    pub input: bool,
    pub output: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallEvent {
    Started(CallApp),
    Ended(CallApp),
}

/// Notices apps that look like they're in a call but aren't in [`APPS`], so
/// the user can see why no offer came. Each app once.
#[derive(Default)]
pub struct UnknownApps {
    since: std::collections::HashMap<String, Option<Instant>>,
}

impl UnknownApps {
    pub fn tick(&mut self, now: Instant, uses: &[AudioUse]) -> Vec<String> {
        let candidates: Vec<&str> = uses
            .iter()
            .filter(|u| u.input && u.output && identify(&u.bundle_id).is_none())
            .map(|u| u.bundle_id.as_str())
            .collect();
        // Told apps (`None`) are kept, so they aren't told again.
        self.since
            .retain(|id, since| since.is_none() || candidates.contains(&id.as_str()));
        let mut told = Vec::new();
        for id in candidates {
            let since = self.since.entry(id.to_string()).or_insert(Some(now));
            if since.is_some_and(|since| now - since >= UNKNOWN_AFTER) {
                *since = None;
                told.push(id.to_string());
            }
        }
        told
    }
}

struct Watched {
    app: CallApp,
    since: Instant,
    /// Since when it's surely a call: two of microphone, sound and window.
    sure_since: Option<Instant>,
    /// When the microphone or the meeting's window was last seen.
    last_seen: Instant,
    /// Since when the meeting goes on without the microphone.
    without_mic: Option<Instant>,
    started: bool,
}

#[derive(Default)]
pub struct CallTracker {
    watched: Vec<Watched>,
}

impl CallTracker {
    /// `meetings`: the apps showing a meeting window.
    pub fn tick(
        &mut self,
        now: Instant,
        uses: &[AudioUse],
        meetings: &[CallApp],
    ) -> Vec<CallEvent> {
        // An app's processes count together: (app, microphone, speakers).
        let mut apps: Vec<(CallApp, bool, bool)> = Vec::new();
        for u in uses {
            let Some(app) = identify(&u.bundle_id) else {
                continue;
            };
            match apps.iter_mut().find(|(a, ..)| *a == app) {
                Some((_, input, output)) => {
                    *input |= u.input;
                    *output |= u.output;
                }
                None => apps.push((app, u.input, u.output)),
            }
        }

        let mut events = Vec::new();
        for &(app, input, output) in &apps {
            // A meeting's page left open after the call is silent.
            let meeting = meetings.contains(&app);
            if !(input || meeting && output) {
                continue;
            }
            let index = match self.watched.iter().position(|w| w.app == app) {
                Some(i) => i,
                None => {
                    self.watched.push(Watched {
                        app,
                        since: now,
                        sure_since: None,
                        last_seen: now,
                        without_mic: None,
                        started: false,
                    });
                    self.watched.len() - 1
                }
            };
            let w = &mut self.watched[index];
            w.last_seen = now;
            w.without_mic = (!input).then(|| w.without_mic.unwrap_or(now));
            let sure = [input, output, meeting].iter().filter(|x| **x).count() >= 2;
            w.sure_since = sure.then(|| w.sure_since.unwrap_or(now));
            let mic_only = if matches!(app.id, "zoom" | "teams" | "webex" | "facetime") {
                START_AFTER_MIC_ONLY_IN_MEETINGS
            } else {
                START_AFTER_MIC_ONLY
            };
            let long_enough = w.sure_since.is_some_and(|since| now - since >= START_AFTER)
                || now - w.since >= mic_only;
            if !w.started && long_enough {
                w.started = true;
                events.push(CallEvent::Started(app));
            }
        }
        self.watched.retain(|w| {
            let playing = apps.iter().any(|(app, _, output)| *app == w.app && *output);
            // Not the last seconds of a call, when its page is still up.
            let frees_mic = w
                .without_mic
                .is_some_and(|since| w.last_seen - since >= MUTED_FOR);
            let patience = match (w.started, frees_mic && playing) {
                (false, _) => START_AFTER,
                (true, false) => END_AFTER,
                (true, true) => END_AFTER_WHILE_PLAYING,
            };
            if now - w.last_seen < patience {
                return true;
            }
            if w.started {
                events.push(CallEvent::Ended(w.app));
            }
            false
        });
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn using(bundle_id: &str, input: bool, output: bool) -> AudioUse {
        AudioUse {
            bundle_id: bundle_id.into(),
            input,
            output,
        }
    }

    /// Feeds `uses` every 2 s from `from` to `to` (seconds).
    fn run(
        t: &mut CallTracker,
        start: Instant,
        from: u64,
        to: u64,
        uses: &[AudioUse],
    ) -> Vec<(u64, CallEvent)> {
        run_with(t, start, from, to, uses, &[])
    }

    fn run_with(
        t: &mut CallTracker,
        start: Instant,
        from: u64,
        to: u64,
        uses: &[AudioUse],
        meetings: &[CallApp],
    ) -> Vec<(u64, CallEvent)> {
        (from..to)
            .step_by(2)
            .flat_map(|s| {
                t.tick(start + Duration::from_secs(s), uses, meetings)
                    .into_iter()
                    .map(move |e| (s, e))
            })
            .collect()
    }

    #[test]
    fn a_call_starts_once_and_ends_after_the_microphone_is_released() {
        let (mut t, start) = (CallTracker::default(), Instant::now());
        let zoom = by_id("zoom").unwrap();
        let call = [using("us.zoom.xos", true, true)];
        assert_eq!(
            run(&mut t, start, 0, 100, &call),
            vec![(4, CallEvent::Started(zoom))]
        );
        // A headset change: too short to end it.
        assert!(run(&mut t, start, 100, 110, &[]).is_empty());
        assert!(run(&mut t, start, 110, 120, &call).is_empty());
        assert_eq!(
            run(
                &mut t,
                start,
                120,
                160,
                &[using("us.zoom.xos", false, true)]
            ),
            vec![(134, CallEvent::Ended(zoom))]
        );
        assert_eq!(run(&mut t, start, 160, 170, &call).len(), 1);
    }

    #[test]
    fn a_voice_message_is_not_a_call_but_a_long_open_microphone_is() {
        let (mut t, start) = (CallTracker::default(), Instant::now());
        let mic = [using("net.whatsapp.WhatsApp", true, false)];
        assert!(run(&mut t, start, 0, 30, &mic).is_empty());
        assert!(run(&mut t, start, 30, 60, &[]).is_empty());
        let events = run(&mut t, start, 60, 120, &mic);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].0, 106);
    }

    #[test]
    fn helper_processes_count_as_their_app_and_unknown_apps_are_ignored() {
        let (mut t, start) = (CallTracker::default(), Instant::now());
        let uses = [
            using("com.google.Chrome.helper", true, false),
            using("com.google.Chrome", false, true),
            using("com.apple.garageband10", true, true),
        ];
        assert_eq!(
            run(&mut t, start, 0, 10, &uses),
            vec![(4, CallEvent::Started(by_id("chrome").unwrap()))]
        );
    }

    #[test]
    fn joining_muted_is_a_call_when_the_window_says_so() {
        let (mut t, start) = (CallTracker::default(), Instant::now());
        let chrome = by_id("chrome").unwrap();
        let sound = [using("com.google.Chrome.helper", false, true)];
        // A video: sound alone is nothing.
        assert!(run(&mut t, start, 0, 100, &sound).is_empty());
        assert_eq!(
            run_with(&mut t, start, 100, 120, &sound, &[chrome]),
            vec![(104, CallEvent::Started(chrome))]
        );
        // Muted and in another tab, with the call still playing.
        assert!(run(&mut t, start, 120, 400, &sound).is_empty());
        assert!(run_with(&mut t, start, 400, 410, &sound, &[chrome]).is_empty());
        // The page stays open after leaving, but goes silent.
        assert_eq!(
            run_with(&mut t, start, 410, 440, &[], &[chrome]),
            vec![(424, CallEvent::Ended(chrome))]
        );
    }

    #[test]
    fn a_microphone_alone_in_a_meeting_app_starts_sooner() {
        let (mut t, start) = (CallTracker::default(), Instant::now());
        let events = run(&mut t, start, 0, 40, &[using("us.zoom.xos", true, false)]);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].0, 12);
    }

    #[test]
    fn meeting_windows_are_told_by_their_title() {
        let is = |id, title| is_meeting_window(by_id(id).unwrap(), title);
        assert!(is("chrome", "Meet - abc-defg-hij - Google Chrome - Ana"));
        assert!(is("safari", "Meet – Semanal do time"));
        assert!(is("edge", "Reunião com Ana | Microsoft Teams - Edge"));
        assert!(is("zoom", "Zoom Meeting"));
        assert!(is("zoom", "Reunião Zoom"));
        assert!(is("teams", "Meeting with Ana | Microsoft Teams"));
        assert!(!is("chrome", "Google Meet - Google Chrome"));
        assert!(!is("chrome", "Reunião de pauta - YouTube - Google Chrome"));
        assert!(!is("zoom", "Zoom Workplace"));
        assert!(!is("teams", "Calendar | Microsoft Teams"));
    }

    #[test]
    fn an_unknown_app_in_a_call_is_told_once() {
        let (mut unknown, start) = (UnknownApps::default(), Instant::now());
        let uses = [
            using("com.example.calls", true, true),
            using("us.zoom.xos", true, true),
            using("com.apple.VoiceMemos", true, false),
        ];
        let told: Vec<_> = (0..200)
            .step_by(2)
            .flat_map(|s| unknown.tick(start + Duration::from_secs(s), &uses))
            .collect();
        assert_eq!(told, vec!["com.example.calls"]);
    }
}
