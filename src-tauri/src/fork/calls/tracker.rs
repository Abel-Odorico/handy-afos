//! Decides when a call starts and ends from which apps are using audio.
//! Pure logic: the readings come from `macos.rs`.

use std::time::{Duration, Instant};

/// Microphone and speakers together: a call, once it lasts this long.
const START_AFTER: Duration = Duration::from_secs(4);
/// Microphone alone may be a voice message, so it takes longer. Catches calls
/// whose sound this app doesn't report as its own, and empty meeting rooms.
const START_AFTER_MIC_ONLY: Duration = Duration::from_secs(45);
/// Apps let go of the microphone briefly when the user changes headsets.
const END_AFTER: Duration = Duration::from_secs(15);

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

struct Watched {
    app: CallApp,
    mic_since: Instant,
    /// Since when microphone and speakers are both in use.
    both_since: Option<Instant>,
    last_mic: Instant,
    started: bool,
}

#[derive(Default)]
pub struct CallTracker {
    watched: Vec<Watched>,
}

impl CallTracker {
    pub fn tick(&mut self, now: Instant, uses: &[AudioUse]) -> Vec<CallEvent> {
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
        for &(app, input, output) in apps.iter().filter(|(_, input, _)| *input) {
            let index = match self.watched.iter().position(|w| w.app == app) {
                Some(i) => i,
                None => {
                    self.watched.push(Watched {
                        app,
                        mic_since: now,
                        both_since: None,
                        last_mic: now,
                        started: false,
                    });
                    self.watched.len() - 1
                }
            };
            let w = &mut self.watched[index];
            w.last_mic = now;
            w.both_since = (input && output).then(|| w.both_since.unwrap_or(now));
            let long_enough = w.both_since.is_some_and(|since| now - since >= START_AFTER)
                || now - w.mic_since >= START_AFTER_MIC_ONLY;
            if !w.started && long_enough {
                w.started = true;
                events.push(CallEvent::Started(app));
            }
        }
        self.watched.retain(|w| {
            if now - w.last_mic < if w.started { END_AFTER } else { START_AFTER } {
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
        (from..to)
            .step_by(2)
            .flat_map(|s| {
                t.tick(start + Duration::from_secs(s), uses)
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
}
