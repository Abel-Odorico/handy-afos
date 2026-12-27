//! The user's side of a call, transcribed apart from the computer's sound,
//! put back into the conversation. Pure logic; the audio comes from
//! `calls::tracks`.

use transcribe_cpp::Transcript;

use super::speakers::SpeakerSegment;
use crate::audio_toolkit::chunking::join_transcripts;

/// Phrases closer than this are one line.
const PAUSE_MS: i64 = 2000;
/// A line this long ends at its next phrase.
const LONG_LINE_MS: i64 = 45_000;
/// How far the times of the same words can be apart in the two transcripts.
const LOOSE_MS: i64 = 1500;
/// A phrase with this much of the computer's words, in order, is its echo.
const ECHO_SHARE: f64 = 0.6;

/// Silence kept around speech, and shorter silences aren't cut.
const MARGIN: usize = 16 * 300;
const SHORT_SILENCE: usize = 16_000;

/// Audio with its long silences cut out. The user is silent through most of a
/// call, and Whisper fills silence with words nobody said.
pub struct Speech {
    pub samples: Vec<f32>,
    /// Each stretch kept: where it is in `samples`, where it was, its length.
    stretches: Vec<(usize, usize, usize)>,
}

impl Speech {
    /// `speaks` tells, for every `frame` samples, whether there's speech.
    pub fn of(audio: &[f32], speaks: &[bool], frame: usize) -> Self {
        let mut found: Vec<(usize, usize)> = Vec::new();
        for (i, _) in speaks.iter().enumerate().filter(|(_, speaks)| **speaks) {
            let from = (i * frame).saturating_sub(MARGIN);
            let to = ((i + 1) * frame + MARGIN).min(audio.len());
            match found.last_mut() {
                Some(last) if from <= last.1 + SHORT_SILENCE => last.1 = to,
                _ => found.push((from, to)),
            }
        }
        let mut speech = Self {
            samples: Vec::new(),
            stretches: Vec::new(),
        };
        for (from, to) in found {
            speech
                .stretches
                .push((speech.samples.len(), from, to - from));
            speech.samples.extend_from_slice(&audio[from..to]);
        }
        speech
    }

    /// When something at `ms` in `samples` really was.
    fn moment(&self, ms: i64) -> i64 {
        let at = ms.max(0) as usize * 16;
        self.stretches
            .iter()
            .rev()
            .find(|(start, ..)| *start <= at)
            .map_or(ms, |(start, was, len)| {
                ((was + (at - start).min(*len)) / 16) as i64
            })
    }

    /// Puts a transcript of `samples` back in the time of the whole audio.
    pub fn restore(&self, transcript: &mut Transcript) {
        for s in &mut transcript.segments {
            (s.t0_ms, s.t1_ms) = (self.moment(s.t0_ms), self.moment(s.t1_ms));
        }
        for w in &mut transcript.words {
            (w.t0_ms, w.t1_ms) = (self.moment(w.t0_ms), self.moment(w.t1_ms));
        }
    }
}

/// A transcript as one line per phrase, by the model's own times.
pub fn phrases(
    transcript: &Transcript,
    start_ms: i64,
    end_ms: i64,
    speaker: i32,
) -> Vec<SpeakerSegment> {
    let line = |start_ms, end_ms, text: &str| SpeakerSegment {
        start_ms,
        end_ms,
        speaker,
        text: text.trim().to_string(),
    };
    let lines = if transcript.segments.is_empty() {
        vec![line(start_ms, end_ms, &transcript.text)]
    } else {
        transcript
            .segments
            .iter()
            .map(|s| {
                let from = (start_ms + s.t0_ms).min(end_ms);
                line(from, (start_ms + s.t1_ms).clamp(from, end_ms), &s.text)
            })
            .collect()
    };
    lines.into_iter().filter(|l| !l.text.is_empty()).collect()
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric())
                .collect::<String>()
                .to_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect()
}

/// The words of `lines` said around `from_ms`..`to_ms`, spreading each line's
/// words evenly over its time.
fn words_around(lines: &[SpeakerSegment], from_ms: i64, to_ms: i64) -> Vec<String> {
    let (from_ms, to_ms) = (from_ms - LOOSE_MS, to_ms + LOOSE_MS);
    let mut around = Vec::new();
    for line in lines
        .iter()
        .filter(|l| l.start_ms < to_ms && l.end_ms > from_ms)
    {
        let words = words(&line.text);
        let count = words.len() as i64;
        for (i, word) in words.into_iter().enumerate() {
            let at =
                line.start_ms + (line.end_ms - line.start_ms) * (2 * i as i64 + 1) / (2 * count);
            if (from_ms..to_ms).contains(&at) {
                around.push(word);
            }
        }
    }
    around
}

/// How many words `a` and `b` have in common, in the same order.
fn in_common(a: &[String], b: &[String]) -> usize {
    let mut row = vec![0; b.len() + 1];
    for a in a {
        let mut diagonal = 0;
        for (j, b) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = if a == b {
                diagonal + 1
            } else {
                above.max(row[j])
            };
            diagonal = above;
        }
    }
    row[b.len()]
}

/// The user's phrases without the ones that only repeat what the computer was
/// saying at that moment: its sound, heard by the microphone.
pub fn without_echo(own: Vec<SpeakerSegment>, computer: &[SpeakerSegment]) -> Vec<SpeakerSegment> {
    own.into_iter()
        .filter(|phrase| {
            let said = words(&phrase.text);
            let around = words_around(computer, phrase.start_ms, phrase.end_ms);
            !said.is_empty() && (in_common(&said, &around) as f64) < ECHO_SHARE * said.len() as f64
        })
        .collect()
}

/// Phrases said one after the other as one line.
pub fn into_lines(phrases: Vec<SpeakerSegment>) -> Vec<SpeakerSegment> {
    let mut lines: Vec<SpeakerSegment> = Vec::new();
    for phrase in phrases {
        match lines.last_mut() {
            Some(last)
                if phrase.start_ms - last.end_ms <= PAUSE_MS
                    && last.end_ms - last.start_ms < LONG_LINE_MS =>
            {
                last.text = join_transcripts(&[last.text.as_str(), phrase.text.as_str()]);
                last.end_ms = last.end_ms.max(phrase.end_ms);
            }
            _ => lines.push(phrase),
        }
    }
    lines
}

/// Both sides as one conversation, by when each line starts.
pub fn together(computer: &[SpeakerSegment], own: &[SpeakerSegment]) -> Vec<SpeakerSegment> {
    let mut all = [computer, own].concat();
    all.sort_by_key(|l| l.start_ms);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(start_ms: i64, end_ms: i64, speaker: i32, text: &str) -> SpeakerSegment {
        SpeakerSegment {
            start_ms,
            end_ms,
            speaker,
            text: text.into(),
        }
    }

    fn texts(lines: &[SpeakerSegment]) -> Vec<&str> {
        lines.iter().map(|l| l.text.as_str()).collect()
    }

    fn video() -> Vec<SpeakerSegment> {
        vec![
            line(0, 7000, 0, "Em estradas com gelo e neve, a fricção é baixa, e você não pode dirigir como se estivesse no asfalto limpo."),
            line(7000, 14_000, 0, "Logo, policiais preparados com equipamento antimotim entraram no pátio."),
        ]
    }

    #[test]
    fn drops_the_computers_sound_even_misheard() {
        let own = vec![
            line(200, 7100, 1, "Em estradas com gelo e neve, a fruição é baixa e você não pode dirigir como se estivesse na sua casa."),
            line(8000, 12_000, 1, "A alimentação na Roma antiga não incluía mantimentos da América."),
        ];
        assert_eq!(
            texts(&without_echo(own, &video())),
            ["A alimentação na Roma antiga não incluía mantimentos da América."]
        );
    }

    #[test]
    fn keeps_the_user_repeating_what_was_said_earlier() {
        let own = vec![line(
            20_000,
            24_000,
            1,
            "Policiais preparados com equipamento antimotim entraram no pátio?",
        )];
        assert_eq!(without_echo(own, &video()).len(), 1);
    }

    #[test]
    fn puts_each_line_where_it_was_said() {
        let own = into_lines(vec![
            line(8000, 9000, 1, "Espera."),
            line(9500, 11_000, 1, "Pode repetir?"),
            line(20_000, 21_000, 1, "Entendi."),
        ]);
        assert_eq!(texts(&own), ["Espera. Pode repetir?", "Entendi."]);
        let all = together(&video(), &own);
        let order: Vec<i32> = all.iter().map(|l| l.speaker).collect();
        assert_eq!(order, [0, 0, 1, 1]);
    }

    #[test]
    fn cuts_long_silences_and_puts_the_times_back() {
        // Speech at 5-6 s, 6.5-7 s and 20-21 s of 30 s.
        let frame = 1600;
        let speaks: Vec<bool> = (0..300)
            .map(|i| (50..60).contains(&i) || (65..70).contains(&i) || (200..210).contains(&i))
            .collect();
        let audio: Vec<f32> = (0..480_000).map(|i| i as f32).collect();
        let speech = Speech::of(&audio, &speaks, frame);
        // 4.7-7.3 s and 19.7-21.3 s.
        assert_eq!(speech.samples.len(), 16 * (2600 + 1600));
        assert_eq!(speech.samples[0], 16.0 * 4700.0);

        let mut t = Transcript::default();
        for (t0_ms, t1_ms) in [(300, 1300), (2900, 9000)] {
            let mut segment = transcribe_cpp::Segment::default();
            (segment.t0_ms, segment.t1_ms) = (t0_ms, t1_ms);
            t.segments.push(segment);
        }
        speech.restore(&mut t);
        let times: Vec<_> = t.segments.iter().map(|s| (s.t0_ms, s.t1_ms)).collect();
        assert_eq!(times, [(5000, 6000), (20_000, 21_300)]);
    }

    #[test]
    fn a_transcript_becomes_phrases_at_their_own_times() {
        let mut t = Transcript::default();
        t.text.push_str("Oi. Tudo bem?");
        assert_eq!(phrases(&t, 5000, 9000, 1)[0].start_ms, 5000);
        for (t0_ms, t1_ms, text) in [(1000, 1500, " Oi."), (3000, 9000, " Tudo bem?")] {
            let mut segment = transcribe_cpp::Segment::default();
            segment.t0_ms = t0_ms;
            segment.t1_ms = t1_ms;
            segment.text = text.into();
            t.segments.push(segment);
        }
        let got = phrases(&t, 5000, 9000, 1);
        assert_eq!(texts(&got), ["Oi.", "Tudo bem?"]);
        assert_eq!((got[1].start_ms, got[1].end_ms), (8000, 9000));
    }
}
