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
/// People do say the same few words at once ("tá bom"), but not this many.
const TOO_MANY: usize = 6;

/// Silence kept around speech, and shorter silences aren't cut.
const MARGIN: usize = 16 * 300;
const SHORT_SILENCE: usize = 16_000;
/// Two margins: a phrase this little into a stretch isn't in it.
const GRAZED_MS: i64 = 600;
/// How many words a cut inside a phrase may move to meet a full stop.
const SNAP_WORDS: usize = 4;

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

    /// Puts a transcript of `samples` back in the time of the whole audio. A
    /// phrase over a cut becomes one for each stretch: together, they would
    /// cover the whole silence between them.
    pub fn restore(&self, transcript: &mut Transcript) {
        let segments = std::mem::take(&mut transcript.segments);
        for segment in segments {
            let parts = self.stretches_of(segment.t0_ms, segment.t1_ms);
            let spoken: i64 = parts.iter().map(|p| p.1 - p.0).sum();
            let words: Vec<&str> = segment.text.split_whitespace().collect();
            let (mut done, mut taken) = (0, 0);
            for (i, (from, to)) in parts.iter().enumerate() {
                done += to - from;
                let until = if i + 1 == parts.len() {
                    words.len()
                } else {
                    let about = words.len() as i64 * done / spoken.max(1);
                    sentence_end(&words, about as usize).max(taken)
                };
                let mut part = segment.clone();
                (part.t0_ms, part.t1_ms) = (*from, *to);
                part.text = words[taken..until].join(" ");
                taken = until;
                transcript.segments.push(part);
            }
        }
        for w in &mut transcript.words {
            if let Some((from, to)) = self.stretches_of(w.t0_ms, w.t1_ms).first() {
                (w.t0_ms, w.t1_ms) = (*from, *to);
            }
        }
    }

    /// Where `from_ms`..`to_ms` in `samples` really was. The model's times are
    /// loose, so a stretch that is only grazed doesn't count.
    fn stretches_of(&self, from_ms: i64, to_ms: i64) -> Vec<(i64, i64)> {
        let mut parts: Vec<(i64, i64)> = self
            .stretches
            .iter()
            .filter_map(|(start, was, len)| {
                let (start, was) = ((start / 16) as i64, (was / 16) as i64);
                let from = from_ms.max(start);
                let to = to_ms.min(start + (len / 16) as i64);
                (from <= to).then_some((from - start + was, to - start + was))
            })
            .collect();
        let longest = parts.iter().map(|p| p.1 - p.0).max().unwrap_or(0);
        parts.retain(|p| p.1 - p.0 >= GRAZED_MS.min(longest));
        if longest == 0 {
            parts.truncate(1);
        }
        parts
    }
}

/// The end of a sentence near the first `at` words, or `at`.
fn sentence_end(words: &[&str], at: usize) -> usize {
    (at.saturating_sub(SNAP_WORDS).max(1)..=(at + SNAP_WORDS).min(words.len()))
        .filter(|i| words[i - 1].ends_with(['.', '!', '?', '…', '。', '！', '？']))
        .min_by_key(|i| i.abs_diff(at))
        .unwrap_or(at)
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
/// saying at that moment: its sound, heard by the microphone. `in_doubt` tells
/// whether a short one is an echo, from its sound.
pub fn without_echo(
    own: Vec<SpeakerSegment>,
    computer: &[SpeakerSegment],
    in_doubt: impl Fn(&SpeakerSegment) -> bool,
) -> Vec<SpeakerSegment> {
    own.into_iter()
        .filter(|phrase| {
            let said = words(&phrase.text);
            let around = words_around(computer, phrase.start_ms, phrase.end_ms);
            let repeated = in_common(&said, &around) as f64 >= ECHO_SHARE * said.len() as f64;
            !said.is_empty() && !(repeated && (said.len() >= TOO_MANY || in_doubt(phrase)))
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
            texts(&without_echo(own, &video(), |_| false)),
            ["A alimentação na Roma antiga não incluía mantimentos da América."]
        );
    }

    #[test]
    fn a_short_answer_is_an_echo_only_if_it_sounds_like_one() {
        let computer = [line(0, 3000, 0, "Podemos seguir, tá bom?")];
        let own = vec![line(3200, 3900, 1, "Tá bom.")];
        assert_eq!(without_echo(own.clone(), &computer, |_| false).len(), 1);
        assert!(without_echo(own, &computer, |_| true).is_empty());
    }

    #[test]
    fn keeps_the_user_repeating_what_was_said_earlier() {
        let own = vec![line(
            20_000,
            24_000,
            1,
            "Policiais preparados com equipamento antimotim entraram no pátio?",
        )];
        assert_eq!(without_echo(own, &video(), |_| false).len(), 1);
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

        let restored = |segments: &[(i64, i64, &str)]| -> Vec<(i64, i64, String)> {
            let mut t = Transcript::default();
            for (t0_ms, t1_ms, text) in segments {
                let mut segment = transcribe_cpp::Segment::default();
                (segment.t0_ms, segment.t1_ms) = (*t0_ms, *t1_ms);
                segment.text = text.to_string();
                t.segments.push(segment);
            }
            speech.restore(&mut t);
            let segments = t.segments.into_iter();
            segments.map(|s| (s.t0_ms, s.t1_ms, s.text)).collect()
        };
        let row = |from, to, text: &str| (from, to, text.to_string());
        // One ends where the other starts, a little before or after the cut.
        assert_eq!(
            restored(&[(300, 2300, "Bom dia."), (2300, 9000, "Sim.")]),
            [row(5000, 7000, "Bom dia."), row(19_700, 21_300, "Sim.")]
        );
        assert_eq!(
            restored(&[(0, 2900, "Bom dia."), (2900, 4200, "Sim.")]),
            [row(4700, 7300, "Bom dia."), row(20_000, 21_300, "Sim.")]
        );
        // One phrase for both.
        assert_eq!(
            restored(&[(1000, 4200, "Bom dia. Sim.")]),
            [row(5700, 7300, "Bom dia."), row(19_700, 21_300, "Sim.")]
        );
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
