//! Who an unnamed voice may be: they said their name, others called them by
//! it, or they sound like someone the user named in another recording.

use std::collections::HashMap;

use super::speech::{quote, People, Sentence};

/// Below what names a voice by itself (`voices::MATCH_THRESHOLD`), but well
/// above two different people, who scored at most 0.24 in test recordings.
const ALIKE: f32 = 0.4;
/// The second most alike person has to be this much further.
const CLEARLY: f32 = 0.1;

const INTRODUCED: f64 = 3.0;
const SOUNDS_LIKE: f64 = 3.0;
const CALLED: f64 = 1.0;
/// With two voices, whoever is called is the other one.
const CALLED_THE_OTHER: f64 = 2.0;
/// Nobody calls themselves.
const CALLED_SOMEONE_ELSE: f64 = -2.0;
/// Being called once among several people says too little.
const ENOUGH: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Why {
    Introduced,
    Called,
    SoundsLike,
}

#[derive(Debug, PartialEq)]
pub struct Guess {
    pub speaker: i64,
    pub name: String,
    pub why: Why,
    pub quote: Option<String>,
    pub start_ms: Option<i64>,
}

struct Clue {
    score: f64,
    /// The strongest reason so far, with its weight.
    best: Option<(f64, Why, Option<String>, Option<i64>)>,
}

/// The remembered person each voice print sounds like.
pub fn sounds_like(prints: &[(i64, Vec<f32>)], known: &[(String, Vec<f32>)]) -> Vec<(i64, String)> {
    prints
        .iter()
        .filter_map(|(speaker, print)| {
            let mut alike: Vec<(f32, &String)> = known
                .iter()
                .filter(|(_, k)| k.len() == print.len())
                .map(|(name, k)| (crate::fork::voices::cosine(print, k), name))
                .collect();
            alike.sort_by(|a, b| b.0.total_cmp(&a.0));
            let (score, name) = alike.first()?;
            let clear = alike.get(1).is_none_or(|next| score - next.0 >= CLEARLY);
            (*score >= ALIKE && clear).then(|| (*speaker, (*name).clone()))
        })
        .collect()
}

/// Names for the voices in `sentences` that aren't in `named` yet.
pub fn guess(
    sentences: &[Sentence],
    people: &People,
    named: &HashMap<i64, String>,
    alike: &[(i64, String)],
) -> Vec<Guess> {
    let mut voices: Vec<i64> = sentences.iter().filter_map(|s| s.speaker).collect();
    voices.sort_unstable();
    voices.dedup();
    if voices.iter().all(|v| named.contains_key(v)) {
        return Vec::new();
    }
    let mut clues: HashMap<(i64, String), Clue> = HashMap::new();
    let mut add = |speaker: i64, name: &str, score: f64, why: Why, said: Option<&Sentence>| {
        let clue = clues.entry((speaker, name.to_string())).or_insert(Clue {
            score: 0.0,
            best: None,
        });
        clue.score += score;
        if score > 0.0 && clue.best.as_ref().is_none_or(|b| score > b.0) {
            clue.best = Some((
                score,
                why,
                said.map(|s| quote(&s.text)),
                said.and_then(|s| s.start_ms),
            ));
        }
    };

    for (i, sentence) in sentences.iter().enumerate() {
        let Some(speaker) = sentence.speaker else {
            continue;
        };
        if let Some(name) = people.introduced(&sentence.text) {
            add(speaker, &name, INTRODUCED, Why::Introduced, Some(sentence));
            continue;
        }
        for (name, answering) in people.called(&sentence.text) {
            add(speaker, &name, CALLED_SOMEONE_ELSE, Why::Called, None);
            if let [a, b] = voices[..] {
                let other = if speaker == a { b } else { a };
                add(other, &name, CALLED_THE_OTHER, Why::Called, Some(sentence));
                continue;
            }
            // Who spoke just before, or who answers.
            let near = if answering {
                sentences[..i]
                    .iter()
                    .rev()
                    .find(|s| s.turn != sentence.turn)
            } else {
                sentences[i..].iter().find(|s| s.turn != sentence.turn)
            };
            if let Some(other) = near.and_then(|s| s.speaker) {
                add(other, &name, CALLED, Why::Called, Some(sentence));
            }
        }
    }
    for (speaker, name) in alike {
        add(*speaker, name, SOUNDS_LIKE, Why::SoundsLike, None);
    }

    let score_of = |speaker: i64, name: &str| {
        clues
            .get(&(speaker, name.to_string()))
            .map_or(0.0, |c| c.score)
    };
    let mut out: Vec<Guess> = Vec::new();
    for ((speaker, name), clue) in &clues {
        let taken = named.contains_key(speaker) || named.values().any(|n| n == name);
        if taken || clue.score < ENOUGH {
            continue;
        }
        // A clear winner, both among this voice's names and this name's voices.
        let rival = clues
            .keys()
            .filter(|(s, n)| (s == speaker) != (n == name))
            .map(|(s, n)| score_of(*s, n))
            .fold(0.0, f64::max);
        if clue.score < rival * 2.0 {
            continue;
        }
        let Some((_, why, quote, start_ms)) = clue.best.clone() else {
            continue;
        };
        out.push(Guess {
            speaker: *speaker,
            name: name.clone(),
            why,
            quote,
            start_ms,
        });
    }
    out.sort_by_key(|g| g.speaker);
    out
}

#[cfg(test)]
mod tests {
    use super::super::speech::spoken;
    use super::*;

    fn talk(lines: &[(i64, &str)]) -> Vec<Sentence> {
        let lines: Vec<_> = lines
            .iter()
            .enumerate()
            .map(|(i, (v, text))| (i as i64 * 1000, i as i64 * 1000 + 900, *v, text.to_string()))
            .collect();
        spoken(&lines)
    }

    fn names(lines: &[(i64, &str)], named: &[(i64, &str)]) -> Vec<(i64, String, Why)> {
        let said = talk(lines);
        let named: HashMap<i64, String> = named.iter().map(|(v, n)| (*v, n.to_string())).collect();
        let known: Vec<String> = named.values().cloned().collect();
        guess(&said, &People::new(&said, &known), &named, &[])
            .into_iter()
            .map(|g| (g.speaker, g.name, g.why))
            .collect()
    }

    #[test]
    fn someone_who_says_their_name() {
        let found = names(
            &[
                (0, "Bom dia, aqui é a Marina."),
                (1, "Oi, tudo bem?"),
                (2, "Vamos começar."),
            ],
            &[],
        );
        assert_eq!(found, [(0, "Marina".to_string(), Why::Introduced)]);
    }

    #[test]
    fn someone_called_by_name() {
        // Two voices: once is enough.
        let two = [(0, "E o contrato, Marina?"), (1, "Mando hoje.")];
        assert_eq!(names(&two, &[]), [(1, "Marina".to_string(), Why::Called)]);
        // Three: once isn't, twice is.
        let three = [
            (0, "E o contrato, Marina?"),
            (1, "Mando hoje."),
            (2, "Ótimo."),
        ];
        assert_eq!(names(&three, &[]), []);
        let twice = [
            &three[..],
            &[(1, "Já está pronto."), (0, "Obrigado, Marina.")],
        ]
        .concat();
        assert_eq!(names(&twice, &[]), [(1, "Marina".to_string(), Why::Called)]);
    }

    #[test]
    fn no_name_when_it_could_be_two_people() {
        let found = names(
            &[
                (0, "E o contrato, Marina?"),
                (1, "Mando hoje."),
                (0, "E a arte, Marina?"),
                (2, "Está pronta."),
                (0, "Tudo certo, Marina?"),
                (1, "Sim."),
                (0, "Fechado, Marina?"),
                (2, "Fechado."),
            ],
            &[],
        );
        assert_eq!(found, []);
    }

    #[test]
    fn names_already_given_are_not_suggested() {
        let two = [(0, "E o contrato, Marina?"), (1, "Mando hoje.")];
        assert_eq!(names(&two, &[(1, "Bia")]), []);
        assert_eq!(names(&two, &[(0, "Marina")]), []);
    }

    #[test]
    fn a_voice_like_someone_named_before() {
        let known = [
            ("Ana".to_string(), vec![1.0, 0.0]),
            ("Bia".to_string(), vec![0.0, 1.0]),
        ];
        let prints = [
            (0, vec![0.9, 0.2]),
            (1, vec![0.7, 0.7]), // as much one as the other
            (2, vec![-1.0, -1.0]),
        ];
        let alike = sounds_like(&prints, &known);
        assert_eq!(alike, [(0, "Ana".to_string())]);
        let said = talk(&[(0, "Oi."), (1, "Oi."), (2, "Oi.")]);
        let found = guess(&said, &People::new(&said, &[]), &HashMap::new(), &alike);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].speaker, found[0].why), (0, Why::SoundsLike));
    }
}
