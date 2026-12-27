//! Whether the user's own voice may be recorded. Being recorded while muted
//! in the call is the worst outcome, so the microphone is written only for
//! stretches known to be unmuted; anything else, doubt included, is silence.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Audio arrives this long after it was spoken, at most.
const ARRIVAL_DELAY: Duration = Duration::from_millis(150);
/// Audio nobody vouched for by then is dropped. Longer than the slowest
/// reading (`SCAN_FOR` in `mute_macos.rs`) plus the wait before it.
const UNDECIDED_FOR: Duration = Duration::from_millis(1800);

/// The call app's own mute, as far as it can be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mute {
    Open,
    Muted,
    Unknown,
}

/// What the user chose on the card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Choice {
    /// Follow the call: record only when it's known to be unmuted.
    #[default]
    Follow,
    /// Record even when the call's mute can't be read.
    On,
    Off,
}

pub fn may_record(mute: Mute, choice: Choice) -> bool {
    match (choice, mute) {
        (Choice::Off, _) | (_, Mute::Muted) => false,
        (_, Mute::Open) => true,
        (choice, Mute::Unknown) => choice == Choice::On,
    }
}

/// Button labels, without accents or shortcuts, that say what pressing them
/// does. Only wordings that can't be about another participant or about
/// notifications: a bare "Mute" is left out on purpose.
const PRESS_TO_MUTE: &[&str] = &[
    // Zoom's Meeting menu
    "mute audio",
    "mute my audio",
    "desativar audio",
    "desativar meu audio",
    "desligar audio",
    "silenciar audio",
    // Google Meet
    "turn off microphone",
    "desativar microfone",
    "desativar o microfone",
    "desligar microfone",
    // Teams, Slack
    "mute mic",
    "mute microphone",
    "ativar mudo do microfone",
    "silenciar microfone",
];
const PRESS_TO_UNMUTE: &[&str] = &[
    "unmute audio",
    "unmute my audio",
    "ativar audio",
    "ativar meu audio",
    "ligar audio",
    "reativar audio",
    "turn on microphone",
    "ativar microfone",
    "ativar o microfone",
    "ligar microfone",
    "reativar microfone",
    "unmute mic",
    "unmute microphone",
    "desativar mudo do microfone",
];

/// Lowercase, without accents, shortcut or odd spaces.
fn plain(label: &str) -> String {
    let words = label
        .split(['(', '⌘', ',', '.'])
        .next()
        .unwrap_or_default()
        .replace(['\u{200b}', '\u{200e}', '\u{200f}'], "");
    words
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// A label for the log, keeping only words that the known labels have: the
/// others may be someone's name.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn without_names(label: &str) -> String {
    plain(label)
        .split(' ')
        .map(|word| {
            let known = PRESS_TO_MUTE
                .iter()
                .chain(PRESS_TO_UNMUTE)
                .any(|l| l.split(' ').any(|w| w == word));
            if known {
                word
            } else {
                "…"
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Reads one label: "Turn off microphone (⌘ + d)" means the call is open.
pub fn read_label(label: &str) -> Mute {
    let label = plain(label);
    if PRESS_TO_UNMUTE.contains(&label.as_str()) {
        Mute::Muted
    } else if PRESS_TO_MUTE.contains(&label.as_str()) {
        Mute::Open
    } else {
        Mute::Unknown
    }
}

/// A stretch of time and whether it may be recorded.
#[derive(Clone, Copy, Debug)]
pub struct Verdict {
    pub from: Instant,
    pub upto: Instant,
    pub open: bool,
}

/// Turns readings into verdicts: a stretch is open only between two readings
/// that both say so.
#[derive(Default)]
pub struct Judge {
    last: Option<(Instant, bool)>,
    open_upto: Option<Instant>,
}

impl Judge {
    /// `began` and `ended` time the reading itself, which may be slow.
    pub fn reading(&mut self, began: Instant, ended: Instant, open: bool) -> Option<Verdict> {
        let verdict = self.last.map(|(last_ended, last_open)| {
            let open = open && last_open;
            Verdict {
                // While it stays open, readings leave no hole behind them.
                // When it opens, what still arrives was said while muted.
                from: self
                    .open_upto
                    .filter(|_| open)
                    .unwrap_or(last_ended + ARRIVAL_DELAY),
                upto: began,
                open,
            }
        });
        self.open_upto = verdict.filter(|v| v.open).map(|v| v.upto);
        self.last = Some((ended, open));
        verdict
    }
}

/// Holds the microphone until there is a verdict on it.
#[derive(Default)]
pub struct VoiceGate {
    pending: VecDeque<(Instant, Vec<f32>)>,
    verdicts: VecDeque<Verdict>,
}

impl VoiceGate {
    pub fn push(&mut self, arrived: Instant, samples: Vec<f32>) {
        self.pending.push_back((arrived, samples));
    }

    pub fn verdict(&mut self, verdict: Verdict) {
        self.verdicts.push_back(verdict);
    }

    /// Samples not decided yet.
    pub fn held(&self) -> usize {
        self.pending.iter().map(|(_, samples)| samples.len()).sum()
    }

    /// The microphone decided so far, with silence where it may not be kept.
    pub fn drain(&mut self, now: Instant) -> Vec<f32> {
        let mut out = Vec::new();
        while let Some((arrived, _)) = self.pending.front() {
            let arrived = *arrived;
            while self.verdicts.front().is_some_and(|v| v.upto < arrived) {
                self.verdicts.pop_front();
            }
            let open = match self.verdicts.front() {
                Some(v) => v.open && arrived >= v.from,
                None if now - arrived > UNDECIDED_FOR => false,
                None => break,
            };
            let Some((_, samples)) = self.pending.pop_front() else {
                break;
            };
            if open {
                out.extend(samples);
            } else {
                out.resize(out.len() + samples.len(), 0.0);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_button_would_do_and_doubts_the_rest() {
        for open in [
            "Mute Audio",
            "Turn off microphone (⌘ + d)",
            "Desativar microfone (⌘ + d)",
            "Desativar\u{a0}microfone ⌘D",
            "Mute mic",
        ] {
            assert_eq!(read_label(open), Mute::Open, "{open}");
        }
        for muted in [
            "Unmute audio",
            "Turn on microphone",
            "Ativar áudio",
            "Unmute mic (⌘+Shift+M)",
        ] {
            assert_eq!(read_label(muted), Mute::Muted, "{muted}");
        }
        for unknown in [
            "Mute",
            "Silenciar",
            "Mute Ana's microphone",
            "Mute site",
            "",
        ] {
            assert_eq!(read_label(unknown), Mute::Unknown, "{unknown}");
        }
    }

    #[test]
    fn the_log_gets_no_names() {
        assert_eq!(
            without_names("Desativar o microfone de Ana Lima"),
            "desativar o microfone … … …"
        );
    }

    #[test]
    fn doubt_never_records_unless_the_user_says_so_and_mute_always_wins() {
        assert!(may_record(Mute::Open, Choice::Follow));
        assert!(!may_record(Mute::Unknown, Choice::Follow));
        assert!(may_record(Mute::Unknown, Choice::On));
        assert!(!may_record(Mute::Muted, Choice::On));
        assert!(!may_record(Mute::Open, Choice::Off));
    }

    /// A reading and a 50 ms microphone chunk of 1.0 every 50 ms / 250 ms;
    /// returns, for each chunk, whether it was kept.
    fn simulate(open_at: impl Fn(u64) -> bool, last_reading: u64, until: u64) -> Vec<(u64, bool)> {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let (mut judge, mut gate) = (Judge::default(), VoiceGate::default());
        let mut kept = Vec::new();
        let mut decided = 0;
        for ms in (0..until).step_by(50) {
            gate.push(at(ms), vec![1.0]);
            if ms % 250 == 0 && ms <= last_reading {
                if let Some(v) = judge.reading(at(ms), at(ms + 20), open_at(ms)) {
                    gate.verdict(v);
                }
            }
            for s in gate.drain(at(ms)) {
                kept.push((decided * 50, s == 1.0));
                decided += 1;
            }
        }
        kept
    }

    #[test]
    fn nothing_said_while_muted_is_kept() {
        let muted = |ms: u64| (1100..2600).contains(&ms);
        let kept = simulate(|ms| !muted(ms), 5000, 5000);
        assert!(kept.iter().filter(|(ms, _)| muted(*ms)).all(|(_, k)| !k));
        // Without cutting much around it, or leaving holes while open.
        let kept_at = |ms| kept.iter().any(|&(m, k)| m == ms && k);
        assert!((300..=1000).step_by(50).all(kept_at));
        assert!((3000..=4500).step_by(50).all(kept_at));
    }

    #[test]
    fn when_readings_stop_the_voice_becomes_silence() {
        let kept = simulate(|_| true, 1000, 5000);
        assert!(kept.iter().any(|(ms, _)| *ms > 3000));
        assert!(kept.iter().filter(|(ms, _)| *ms > 1000).all(|(_, k)| !k));
    }
}
