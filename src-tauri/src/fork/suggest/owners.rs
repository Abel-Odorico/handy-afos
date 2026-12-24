//! Who a task without an owner may belong to: whoever said they'd do it, was
//! asked to and took it, or was named for it in the conversation.

use std::collections::{HashMap, HashSet};

use super::speech::{quote, People, Sentence};
use crate::fork::{due, recall};

/// How much of the task the sentence has to mention, from 0 to 1.
const ABOUT_IT: f64 = 0.5;
/// And how many of its words, so that one shared word isn't enough.
const WORDS_SHARED: usize = 2;
/// Two people this close and there's no telling who it is.
const TOO_CLOSE: f64 = 0.15;
/// An answer this short is about what was just asked.
const SHORT_ANSWER: usize = 8;

/// Taking what was just asked, folded.
const TAKES_IT: &[&str] = &[
    "deixa comigo",
    "pode deixar",
    "fica comigo",
    "deixa que eu",
    "eu faco",
    "eu mando",
    "eu envio",
    "eu cuido",
    "eu resolvo",
    "eu vejo isso",
    "eu fico com",
    "faco sim",
    "mando sim",
    "envio sim",
    "mando hoje",
    "mando amanha",
    "envio hoje",
    "envio amanha",
    "claro",
    "combinado",
    "i'll do it",
    "i will do it",
    "leave it to me",
    "i can do",
    "on it",
    "will do",
];
const REFUSES: &[&str] = &[
    "nao consigo",
    "nao posso",
    "nao vou",
    "nao da",
    "nao sei",
    "i can't",
    "i cannot",
    "i won't",
];
/// "Eu acho que..." says nothing about doing it.
const NOT_DOING: &[&str] = &[
    "acho", "tenho", "quero", "penso", "entendo", "concordo", "gosto", "digo", "lembro", "vejo",
    "nao", "como", "quando", "isso", "ja", "queria", "acredito", "espero", "to", "mesmo",
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Why {
    /// They said they'd do it.
    Offered,
    /// Someone asked them to.
    Asked,
    /// Someone said they would.
    Named,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Guess {
    pub owner: String,
    pub why: Why,
    pub quote: String,
    pub start_ms: Option<i64>,
}

/// Folded and in single spaces, so that phrases can be looked for.
fn plain(text: &str) -> String {
    let kept: String = due::fold(text)
        .replace('’', "'")
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '\'' {
                c
            } else {
                ' '
            }
        })
        .collect();
    format!(
        " {} ",
        kept.split_whitespace().collect::<Vec<_>>().join(" ")
    )
}

fn has(plain: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|p| plain.contains(&format!(" {p} ")))
}

/// "Vou mandar", "eu preparo", "I'll send".
fn offers(plain: &str) -> bool {
    if has(plain, REFUSES) || has(plain, &["se eu", "if i"]) {
        return false;
    }
    let words: Vec<&str> = plain.split_whitespace().collect();
    let infinitive =
        |w: &str| w.len() > 3 && (w.ends_with("ar") || w.ends_with("er") || w.ends_with("ir"));
    words.windows(2).any(|w| match w {
        ["vou" | "posso" | "consigo", next] => infinitive(next),
        ["eu", verb] => verb.len() > 3 && verb.ends_with('o') && !NOT_DOING.contains(verb),
        ["i'll", _] => true,
        ["i", "will" | "can"] => true,
        _ => false,
    })
}

fn asks(plain: &str) -> bool {
    has(
        plain,
        &[
            "voce", "vc", "pode", "consegue", "poderia", "manda", "envia", "faz", "ve", "cuida",
            "prepara", "you", "please",
        ],
    )
}

struct Read {
    plain: String,
    stems: HashSet<String>,
}

/// A conversation, ready for its tasks to be looked for.
pub struct Conversation<'a> {
    sentences: &'a [Sentence],
    read: Vec<Read>,
    people: &'a People,
    named: &'a HashMap<i64, String>,
}

impl<'a> Conversation<'a> {
    pub fn new(
        sentences: &'a [Sentence],
        people: &'a People,
        named: &'a HashMap<i64, String>,
    ) -> Self {
        let read = sentences
            .iter()
            .map(|s| Read {
                plain: plain(&s.text),
                stems: recall::content(&s.text),
            })
            .collect();
        Self {
            sentences,
            read,
            people,
            named,
        }
    }

    /// The first sentence of the next turn, if someone answers.
    fn answer_to(&self, at: usize) -> Option<usize> {
        let turn = self.sentences[at].turn;
        (at + 1..self.sentences.len()).find(|j| self.sentences[*j].turn != turn)
    }

    /// Who the sentence at `at` gives its subject to. `None` in the first
    /// place stands for a voice nobody has named yet.
    fn doer(&self, at: usize) -> Option<(Option<String>, Why, usize)> {
        let sentence = &self.sentences[at];
        let said = &self.read[at].plain;
        let answer = self.answer_to(at);
        let answer_plain = answer.map_or("", |j| self.read[j].plain.as_str());
        let refused = has(answer_plain, REFUSES);
        if asks(said) {
            if let Some((name, _)) = self.people.called(&sentence.text).into_iter().next() {
                return (!refused).then_some((Some(name), Why::Asked, at));
            }
        }
        if let Some(name) = self.people.assigned(&sentence.text) {
            return (!has(said, &["nao"])).then_some((Some(name), Why::Named, at));
        }
        let speaker = sentence.speaker?;
        if offers(said) {
            return Some((self.named.get(&speaker).cloned(), Why::Offered, at));
        }
        // "Você manda o contrato?" "Pode deixar."
        let taken = answer.filter(|j| {
            asks(said)
                && !refused
                && has(&self.read[*j].plain, TAKES_IT)
                && self.read[*j].plain.split_whitespace().count() <= SHORT_ANSWER
        })?;
        let taker = self.sentences[taken].speaker?;
        Some((self.named.get(&taker).cloned(), Why::Offered, taken))
    }

    /// Who `task` may belong to.
    pub fn owner_of(&self, task: &str) -> Option<Guess> {
        if let Some(name) = self.people.assigned(task) {
            return Some(Guess {
                owner: name,
                why: Why::Named,
                quote: quote(task),
                start_ms: None,
            });
        }
        let about = recall::content(task);
        let mut found: Vec<(f64, Option<String>, Why, usize)> = Vec::new();
        for at in 0..self.sentences.len() {
            let shared = about.intersection(&self.read[at].stems).count();
            let score = shared as f64 / about.len().max(1) as f64;
            if shared < WORDS_SHARED || score < ABOUT_IT {
                continue;
            }
            if let Some((name, why, shown)) = self.doer(at) {
                found.push((score, name, why, shown));
            }
        }
        // Said twice as well, the last time is what was settled.
        found.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.3.cmp(&a.3)));
        let (score, name, why, shown) = found.first()?;
        let disputed = found
            .iter()
            .any(|(other, who, _, _)| who != name && score - other < TOO_CLOSE);
        if disputed {
            return None;
        }
        Some(Guess {
            owner: name.clone()?,
            why: *why,
            quote: quote(&self.sentences[*shown].text),
            start_ms: self.sentences[*shown].start_ms,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::speech::{spoken, written};
    use super::*;

    fn owner(lines: &[(i64, &str)], task: &str) -> Option<(String, Why)> {
        let lines: Vec<_> = lines
            .iter()
            .enumerate()
            .map(|(i, (v, text))| (i as i64 * 1000, i as i64 * 1000 + 900, *v, text.to_string()))
            .collect();
        let said = spoken(&lines);
        // Voice 2 has no name yet.
        let named = HashMap::from([(0, "Ana Souza".to_string()), (1, "Bruno".to_string())]);
        let known: Vec<String> = named.values().cloned().collect();
        let people = People::new(&said, &known);
        Conversation::new(&said, &people, &named)
            .owner_of(task)
            .map(|g| (g.owner, g.why))
    }

    #[test]
    fn whoever_offers_to_do_it() {
        let task = "Enviar o contrato para o cliente até sexta";
        let ana = Some(("Ana Souza".to_string(), Why::Offered));
        for said in [
            "Eu envio o contrato do cliente na sexta.",
            "Vou enviar o contrato para o cliente sexta.",
        ] {
            assert_eq!(owner(&[(1, "Certo."), (0, said)], task), ana, "{said}");
        }
        for said in [
            "Eu acho que o contrato do cliente vai na sexta.",
            "Não vou enviar o contrato do cliente na sexta.",
            "Vou enviar a arte amanhã.",
        ] {
            assert_eq!(owner(&[(1, "Certo."), (0, said)], task), None, "{said}");
        }
    }

    #[test]
    fn whoever_is_asked_and_does_not_refuse() {
        let task = "Enviar o contrato para o cliente";
        let ask = (0, "Bruno, você envia o contrato para o cliente?");
        let bruno = |why| Some(("Bruno".to_string(), why));
        assert_eq!(owner(&[ask, (1, "Envio.")], task), bruno(Why::Asked));
        assert_eq!(owner(&[ask, (1, "Hoje não consigo.")], task), None);
        // Without a name, whoever takes it.
        let ask = (0, "Você envia o contrato para o cliente?");
        assert_eq!(
            owner(&[ask, (1, "Pode deixar.")], task),
            bruno(Why::Offered)
        );
        assert_eq!(owner(&[ask, (1, "Que contrato?")], task), None);
        // A voice without a name can't be suggested, nor can anyone else.
        assert_eq!(owner(&[ask, (2, "Pode deixar.")], task), None);
    }

    #[test]
    fn whoever_is_named_for_it() {
        let task = "Revisar o orçamento da campanha";
        let said = [(2, "O Bruno vai revisar o orçamento da campanha.")];
        assert_eq!(owner(&said, task), Some(("Bruno".into(), Why::Named)));
        assert_eq!(
            owner(&[(2, "Oi.")], "O orçamento fica com a Ana"),
            Some(("Ana Souza".into(), Why::Named))
        );
        // The one it's for isn't the one who does it.
        assert_eq!(
            owner(&[(2, "Oi.")], "Enviar o orçamento para o Bruno"),
            None
        );
    }

    #[test]
    fn nobody_when_two_people_offer() {
        let said = [
            (0, "Eu reviso o orçamento da campanha."),
            (1, "Vou revisar o orçamento da campanha."),
        ];
        assert_eq!(owner(&said, "Revisar o orçamento da campanha"), None);
    }

    #[test]
    fn a_dictated_note_names_people_too() {
        let said = written("Reunião boa com a Carla. A Carla vai revisar o orçamento da campanha.");
        let people = People::new(&said, &[]);
        let named = HashMap::new();
        let guess = Conversation::new(&said, &people, &named)
            .owner_of("Revisar o orçamento da campanha")
            .unwrap();
        assert_eq!((guess.owner.as_str(), guess.why), ("Carla", Why::Named));
    }
}
