//! From "who spoke when" and a timestamped transcript to lines of
//! conversation. Pure logic: the models run in `speakers` and `timed`.

use transcribe_cpp::Transcript;

use super::speakers::SpeakerSegment;
use super::voices;
use crate::audio_toolkit::chunking::join_transcripts;

/// Stretches shorter than this are folded into their neighbours.
const MIN_TURN_MS: i64 = 300;
/// Two stretches of the same voice closer than this become one turn.
const MERGE_GAP_MS: i64 = 1200;
/// A line this long ends at its next full stop, so a monologue stays readable.
const LONG_LINE_MS: i64 = 45_000;
/// How many words a change of voice may move to meet punctuation.
const SNAP_WORDS: usize = 3;
/// Two voices this alike are one person the model split in two. In test
/// recordings one person scored 0.91+ and two people at most 0.24.
const SAME_VOICE: f32 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    pub start_ms: i64,
    pub end_ms: i64,
    /// 0-based voice number.
    pub speaker: i32,
}

impl Turn {
    fn ms(&self) -> i64 {
        self.end_ms - self.start_ms
    }
}

/// Raw model output as one voice at a time: a voice's nearby stretches joined,
/// blips folded, overlaps resolved, voices numbered by first appearance.
pub fn tidy(mut raw: Vec<Turn>, total_ms: i64) -> Vec<Turn> {
    for t in &mut raw {
        t.start_ms = t.start_ms.max(0);
        t.end_ms = t.end_ms.min(total_ms);
    }
    raw.retain(|t| t.ms() > 0);
    raw.sort_by_key(|t| (t.start_ms, t.end_ms));

    let mut merged: Vec<Turn> = Vec::new();
    for t in raw {
        match merged.last_mut() {
            Some(last) if last.speaker == t.speaker && t.start_ms - last.end_ms <= MERGE_GAP_MS => {
                last.end_ms = last.end_ms.max(t.end_ms)
            }
            _ => merged.push(t),
        }
    }

    let mut turns: Vec<Turn> = Vec::new();
    for mut t in merged {
        if let Some(last) = turns.last_mut() {
            // Said entirely over someone else ("uhum"): the transcript follows
            // the voice that has the floor.
            if t.end_ms <= last.end_ms {
                continue;
            }
            if t.start_ms < last.end_ms {
                let middle = (t.start_ms + last.end_ms) / 2;
                last.end_ms = middle;
                t.start_ms = middle;
            }
        }
        if t.ms() < MIN_TURN_MS {
            if let Some(last) = turns.last_mut() {
                last.end_ms = t.end_ms;
            }
            continue;
        }
        match turns.last_mut() {
            Some(last) if last.speaker == t.speaker && t.start_ms - last.end_ms <= MERGE_GAP_MS => {
                last.end_ms = t.end_ms
            }
            _ => turns.push(t),
        }
    }
    renumber(&mut turns);
    turns
}

/// Numbers voices 0, 1, 2… by first appearance. Returns the old numbers in
/// their new order.
fn renumber(turns: &mut [Turn]) -> Vec<i32> {
    let mut order: Vec<i32> = Vec::new();
    for t in turns {
        let new = order
            .iter()
            .position(|v| *v == t.speaker)
            .unwrap_or_else(|| {
                order.push(t.speaker);
                order.len() - 1
            });
        t.speaker = new as i32;
    }
    order
}

pub type Prints = Vec<(i32, Vec<f32>)>;

/// Joins voices that are the same person by their voice prints and, with
/// `max`, the most alike ones until at most that many are left.
pub fn join_voices(turns: &mut Vec<Turn>, prints: &mut Prints, max: Option<usize>) {
    loop {
        let mut voices: Vec<i32> = turns.iter().map(|t| t.speaker).collect();
        voices.sort_unstable();
        voices.dedup();
        let too_many = max.is_some_and(|max| voices.len() > max.max(1));

        let mut best: Option<(f32, usize, usize)> = None;
        for i in 0..prints.len() {
            for j in i + 1..prints.len() {
                let score = voices::cosine(&prints[i].1, &prints[j].1);
                if best.is_none_or(|(s, _, _)| score > s) {
                    best = Some((score, i, j));
                }
            }
        }
        let (keep, gone) = match best {
            Some((score, i, j)) if score >= SAME_VOICE || too_many => {
                let gone = prints.remove(j);
                let weight = |v: i32| talk_ms(turns, v) as f32;
                let (a, b) = (weight(prints[i].0), weight(gone.0));
                prints[i].1 = voices::blend(&prints[i].1, a, &gone.1, b);
                (prints[i].0, gone.0)
            }
            // No prints to compare: the voice that spoke least joins whoever
            // spoke right before it (or after, for the first turn).
            _ if too_many => {
                let Some(gone) = voices.iter().copied().min_by_key(|v| talk_ms(turns, *v)) else {
                    break;
                };
                let at = turns.iter().position(|t| t.speaker == gone).unwrap_or(0);
                let neighbour = turns[..at]
                    .last()
                    .or_else(|| turns[at..].iter().find(|t| t.speaker != gone));
                let Some(neighbour) = neighbour else { break };
                prints.retain(|p| p.0 != gone);
                (neighbour.speaker, gone)
            }
            _ => break,
        };
        for t in turns.iter_mut().filter(|t| t.speaker == gone) {
            t.speaker = keep;
        }
    }

    let mut joined: Vec<Turn> = Vec::new();
    for t in turns.drain(..) {
        match joined.last_mut() {
            Some(last) if last.speaker == t.speaker && t.start_ms - last.end_ms <= MERGE_GAP_MS => {
                last.end_ms = t.end_ms
            }
            _ => joined.push(t),
        }
    }
    let order = renumber(&mut joined);
    prints.retain_mut(|p| match order.iter().position(|v| *v == p.0) {
        Some(new) => {
            p.0 = new as i32;
            true
        }
        None => false,
    });
    prints.sort_by_key(|p| p.0);
    *turns = joined;
}

fn talk_ms(turns: &[Turn], speaker: i32) -> i64 {
    turns
        .iter()
        .filter(|t| t.speaker == speaker)
        .map(Turn::ms)
        .sum()
}

struct Word<'a> {
    text: &'a str,
    start_ms: i64,
    end_ms: i64,
    speaker: i32,
}

/// Whoever has the floor at `ms`, or spoke closest to it.
fn speaker_at(turns: &[Turn], ms: i64) -> i32 {
    turns
        .iter()
        .min_by_key(|t| (t.start_ms - ms).max(ms - t.end_ms).max(0))
        .map_or(0, |t| t.speaker)
}

/// The transcript of a chunk from `offset_ms` to `end_ms` as lines, each by one
/// voice. The transcript's own times count from `offset_ms`. `turns` must be
/// `tidy`. A line ends at its next full stop after each of `interruptions`.
pub fn lines(
    transcript: &Transcript,
    offset_ms: i64,
    end_ms: i64,
    turns: &[Turn],
    interruptions: &[i64],
) -> Vec<SpeakerSegment> {
    let mut words: Vec<Word> = Vec::new();
    if !transcript.words.is_empty() {
        for w in transcript
            .words
            .iter()
            .filter(|w| !w.text.trim().is_empty())
        {
            let (start_ms, end_ms) = (w.t0_ms + offset_ms, w.t1_ms.max(w.t0_ms) + offset_ms);
            words.push(Word {
                text: w.text.trim(),
                start_ms,
                end_ms,
                speaker: speaker_at(turns, (start_ms + end_ms) / 2),
            });
        }
    } else if transcript.segments.is_empty() {
        words = spread(&transcript.text, offset_ms, end_ms, turns);
    } else {
        for s in &transcript.segments {
            words.extend(spread(
                &s.text,
                s.t0_ms + offset_ms,
                s.t1_ms.max(s.t0_ms + 1) + offset_ms,
                turns,
            ));
        }
    }

    let mut lines: Vec<(SpeakerSegment, Vec<&str>)> = Vec::new();
    for w in &words {
        match lines.last_mut() {
            Some((line, texts))
                if line.speaker == w.speaker
                    && !is_full(line, texts.last(), w.start_ms, interruptions) =>
            {
                line.end_ms = line.end_ms.max(w.end_ms);
                texts.push(w.text);
            }
            _ => lines.push((
                SpeakerSegment {
                    start_ms: w.start_ms,
                    end_ms: w.end_ms,
                    speaker: w.speaker,
                    text: String::new(),
                },
                vec![w.text],
            )),
        }
    }
    lines
        .into_iter()
        .map(|(mut line, texts)| {
            line.text = join_transcripts(&texts);
            line
        })
        .collect()
}

/// A text without times as lines, spread over the time someone was speaking.
pub fn whole(text: &str, total_ms: i64, turns: &[Turn]) -> Vec<SpeakerSegment> {
    let mut transcript = Transcript::default();
    transcript.text.push_str(text);
    lines(&transcript, 0, total_ms, turns, &[])
}

/// Adds a chunk's lines to the conversation, carrying on its last line when
/// the same voice does.
pub fn append(
    conversation: &mut Vec<SpeakerSegment>,
    lines: Vec<SpeakerSegment>,
    interruptions: &[i64],
) {
    for line in lines.into_iter().filter(|l| !l.text.trim().is_empty()) {
        match conversation.last_mut() {
            Some(last)
                if last.speaker == line.speaker
                    && !is_full(
                        last,
                        Some(&last.text.as_str()),
                        line.start_ms,
                        interruptions,
                    ) =>
            {
                last.text = join_transcripts(&[last.text.as_str(), line.text.as_str()]);
                last.end_ms = last.end_ms.max(line.end_ms);
            }
            _ => conversation.push(line),
        }
    }
}

/// Whether what is said at `next_ms` goes in a new line: this one is long, or
/// the user spoke in the meantime.
fn is_full(
    line: &SpeakerSegment,
    last_text: Option<&&str>,
    next_ms: i64,
    interruptions: &[i64],
) -> bool {
    let interrupted = interruptions
        .iter()
        .any(|at| line.start_ms < *at && *at <= next_ms);
    (interrupted || line.end_ms - line.start_ms >= LONG_LINE_MS)
        && last_text.is_some_and(|t| ends_sentence(t))
}

fn ends_sentence(text: &str) -> bool {
    text.ends_with(['.', '!', '?', '…', '。', '！', '？'])
}

/// A segment with only a start and an end (Whisper), word by word: its text is
/// spread over the time someone was speaking in it, and changes of voice move
/// to the nearest punctuation.
fn spread<'a>(text: &'a str, start_ms: i64, end_ms: i64, turns: &[Turn]) -> Vec<Word<'a>> {
    let texts: Vec<&str> = text.split_whitespace().collect();
    let mut voiced: Vec<Turn> = turns
        .iter()
        .filter(|t| t.start_ms < end_ms && t.end_ms > start_ms)
        .map(|t| Turn {
            start_ms: t.start_ms.max(start_ms),
            end_ms: t.end_ms.min(end_ms),
            speaker: t.speaker,
        })
        .collect();
    if voiced.is_empty() {
        voiced.push(Turn {
            start_ms,
            end_ms,
            speaker: speaker_at(turns, (start_ms + end_ms) / 2),
        });
    }
    let spoken: i64 = voiced.iter().map(Turn::ms).sum();
    let chars = |t: &str| t.chars().count() as i64;
    let total: i64 = texts.iter().map(|t| chars(t)).sum::<i64>().max(1);
    // The moment `at` of `total` characters in, skipping the silences.
    let moment = |at: i64| -> (i64, i32) {
        let mut left = spoken * at / total;
        for v in &voiced {
            if left <= v.ms() {
                return (v.start_ms + left, v.speaker);
            }
            left -= v.ms();
        }
        voiced.last().map_or((end_ms, 0), |v| (v.end_ms, v.speaker))
    };

    let mut at = 0;
    let mut words: Vec<Word> = Vec::new();
    for text in texts {
        let len = chars(text);
        words.push(Word {
            text,
            start_ms: moment(at).0,
            end_ms: moment(at + len).0,
            speaker: moment(at + len / 2).1,
        });
        at += len;
    }
    snap(&mut words);
    words
}

/// Moves each change of voice to the nearest punctuation, or edge of the
/// segment, within reach: people rarely swap mid-sentence, and the spread
/// times are only estimates.
fn snap(words: &mut [Word]) {
    let changes: Vec<usize> = (1..words.len())
        .filter(|&i| words[i].speaker != words[i - 1].speaker)
        .collect();
    let mut from = 0;
    for (n, &at) in changes.iter().enumerate() {
        let to = changes.get(n + 1).copied().unwrap_or(words.len());
        let (before, after) = (words[at - 1].speaker, words[at].speaker);
        let natural = |i: usize| {
            i == 0
                || i == words.len()
                || words[i - 1]
                    .text
                    .ends_with(['.', '!', '?', '…', ',', ';', ':', '。', '！', '？', '，'])
        };
        let target = (from..=to)
            .filter(|&i| i.abs_diff(at) <= SNAP_WORDS && natural(i))
            .min_by_key(|&i| i.abs_diff(at));
        let Some(target) = target else {
            from = at;
            continue;
        };
        for w in &mut words[target.min(at)..at] {
            w.speaker = after;
        }
        for w in &mut words[at..target.max(at)] {
            w.speaker = before;
        }
        from = target;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use transcribe_cpp::{Segment, Word as TimedWord};

    fn turn(start_ms: i64, end_ms: i64, speaker: i32) -> Turn {
        Turn {
            start_ms,
            end_ms,
            speaker,
        }
    }

    fn segments(rows: &[(i64, i64, &str)]) -> Transcript {
        let mut t = Transcript::default();
        t.segments = rows
            .iter()
            .map(|(t0, t1, text)| {
                let mut s = Segment::default();
                (s.t0_ms, s.t1_ms, s.text) = (*t0, *t1, text.to_string());
                s
            })
            .collect();
        t
    }

    fn said(lines: &[SpeakerSegment]) -> Vec<(i32, &str)> {
        lines.iter().map(|l| (l.speaker, l.text.as_str())).collect()
    }

    #[test]
    fn tidy_joins_a_voice_drops_blips_and_renumbers() {
        let raw = vec![
            turn(0, 2000, 3),
            turn(2500, 4000, 3), // same voice, short gap
            turn(4100, 4300, 1), // short, but joins the same voice's next one
            turn(5000, 9000, 1),
            turn(9050, 9150, 2), // blip of another voice
            turn(9200, 12_000, 3),
        ];
        assert_eq!(
            tidy(raw, 11_000),
            vec![turn(0, 4000, 0), turn(4100, 9150, 1), turn(9200, 11_000, 0)]
        );
    }

    #[test]
    fn tidy_gives_overlaps_to_one_voice_at_a_time() {
        let raw = vec![
            turn(0, 10_000, 0),
            turn(4000, 4600, 1), // "uhum" over the other's speech
            turn(9000, 15_000, 1),
        ];
        assert_eq!(
            tidy(raw, 20_000),
            vec![turn(0, 9500, 0), turn(9500, 15_000, 1)]
        );
    }

    #[test]
    fn voices_that_sound_the_same_are_one_person() {
        let mut turns = vec![turn(0, 5000, 0), turn(5000, 9000, 1), turn(9000, 12_000, 2)];
        let mut prints = vec![
            (0, vec![1.0, 0.0]),
            (1, vec![0.0, 1.0]),
            (2, vec![0.95, 0.1]),
        ];
        join_voices(&mut turns, &mut prints, None);
        assert_eq!(
            turns,
            vec![turn(0, 5000, 0), turn(5000, 9000, 1), turn(9000, 12_000, 0)]
        );
        assert_eq!(prints.iter().map(|p| p.0).collect::<Vec<_>>(), vec![0, 1]);
    }

    #[test]
    fn a_maximum_joins_the_most_alike_with_or_without_prints() {
        let all = vec![turn(0, 5000, 0), turn(5000, 9000, 1), turn(9000, 10_000, 2)];
        let mut turns = all.clone();
        let mut prints = vec![
            (0, vec![1.0, 0.0, 0.0]),
            (1, vec![0.0, 1.0, 0.0]),
            (2, vec![0.5, 0.1, 0.8]),
        ];
        join_voices(&mut turns, &mut prints, Some(2));
        assert_eq!(turns[2].speaker, 0);

        let mut turns = all;
        join_voices(&mut turns, &mut Vec::new(), Some(2));
        assert_eq!(turns, vec![turn(0, 5000, 0), turn(5000, 10_000, 1)]);
        join_voices(&mut turns, &mut Vec::new(), Some(1));
        assert_eq!(turns, vec![turn(0, 10_000, 0)]);
    }

    #[test]
    fn a_segment_with_two_voices_splits_at_the_question_mark() {
        let turns = [turn(10_000, 12_100, 0), turn(12_300, 14_000, 1)];
        let t = segments(&[(0, 4000, "Você vem na reunião amanhã? Vou sim, às nove.")]);
        assert_eq!(
            said(&lines(&t, 10_000, 14_000, &turns, &[])),
            vec![(0, "Você vem na reunião amanhã?"), (1, "Vou sim, às nove.")]
        );
    }

    #[test]
    fn a_known_text_keeps_every_word_and_skips_the_silence() {
        let text = "Uma frase com seis palavras aqui. ".repeat(40);
        let turns = [turn(1000, 40_000, 0), turn(60_000, 100_000, 0)];
        let got = whole(&text, 120_000, &turns);
        assert!(got.len() > 1, "a long text takes several lines");
        assert_eq!(
            (got[0].start_ms, got[got.len() - 1].end_ms),
            (1000, 100_000)
        );
        let words = got.iter().flat_map(|l| l.text.split_whitespace());
        assert!(words.eq(text.split_whitespace()));
    }

    #[test]
    fn a_turn_grazing_a_segment_does_not_steal_its_first_word() {
        let turns = [turn(0, 5200, 0), turn(5200, 9000, 1)];
        let t = segments(&[
            (0, 5000, "Primeira pessoa falando."),
            (5000, 9000, "Agora a segunda pessoa responde."),
        ]);
        assert_eq!(
            said(&lines(&t, 0, 9000, &turns, &[])),
            vec![
                (0, "Primeira pessoa falando."),
                (1, "Agora a segunda pessoa responde.")
            ]
        );
    }

    #[test]
    fn word_times_are_used_as_they_are() {
        let turns = [turn(0, 1000, 0), turn(1500, 3000, 1)];
        let mut t = Transcript::default();
        t.words = [(0, 400, "oi"), (500, 900, "Ana"), (1600, 2000, " olá")]
            .iter()
            .map(|(t0, t1, text)| {
                let mut w = TimedWord::default();
                (w.t0_ms, w.t1_ms, w.text) = (*t0, *t1, text.to_string());
                w
            })
            .collect();
        let got = lines(&t, 0, 9000, &turns, &[]);
        assert_eq!(said(&got), vec![(0, "oi Ana"), (1, "olá")]);
        assert_eq!((got[1].start_ms, got[1].end_ms), (1600, 2000));
    }

    #[test]
    fn a_line_ends_soon_after_the_user_speaks() {
        let t = segments(&[
            (0, 2000, "Vamos fechar."),
            (2000, 5000, "Então até logo."),
            (5000, 6000, "Tchau."),
        ]);
        let turns = [turn(0, 6000, 0)];
        let got = |interruptions: &[i64]| -> Vec<String> {
            let lines = lines(&t, 0, 6000, &turns, interruptions);
            lines.into_iter().map(|l| l.text).collect()
        };
        assert_eq!(got(&[]), ["Vamos fechar. Então até logo. Tchau."]);
        // In the middle of a sentence, which still ends in its own line.
        assert_eq!(got(&[2500]), ["Vamos fechar. Então até logo.", "Tchau."]);

        let line = |start_ms, end_ms, text: &str| SpeakerSegment {
            start_ms,
            end_ms,
            speaker: 0,
            text: text.into(),
        };
        let mut all = vec![line(0, 5000, "Sim.")];
        append(&mut all, vec![line(7000, 8000, "Não.")], &[6000]);
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn a_chunk_carries_on_the_same_voice_until_the_line_is_long() {
        let line = |start_ms, end_ms, text: &str| SpeakerSegment {
            start_ms,
            end_ms,
            speaker: 0,
            text: text.into(),
        };
        let mut all = Vec::new();
        append(&mut all, vec![line(0, 30_000, "Uma frase")], &[]);
        append(&mut all, vec![line(30_000, 50_000, "que continua.")], &[]);
        append(
            &mut all,
            vec![line(50_000, 60_000, "Outra."), line(0, 0, " ")],
            &[],
        );
        assert_eq!(
            said(&all),
            vec![(0, "Uma frase que continua."), (0, "Outra.")]
        );
    }
}
