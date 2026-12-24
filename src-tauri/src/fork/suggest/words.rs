//! Custom words worth adding, because a name comes out spelled in more than
//! one way, and worth removing, because they repeat another or never come up.

use std::collections::{HashMap, HashSet};

use strsim::normalized_levenshtein;

use crate::fork::due;

/// Shorter words are too easily close to another one.
const MIN_CHARS: usize = 5;
/// A name the user typed can be a little shorter.
const MIN_TYPED_CHARS: usize = 4;
/// From 0 to 1, how alike two spellings of one name are.
const ALIKE: f64 = 0.7;
/// A spelling only heard counts as the right one from here on.
const MIN_TIMES: usize = 3;
const MIN_TEXTS: usize = 2;
/// It has to be this many times more common than the other spelling.
const MORE_COMMON: usize = 2;
/// Other spellings shown.
const SHOWN: usize = 3;
/// How many words to suggest at once.
const MOST: usize = 8;
/// A word that didn't come up in this many days and texts isn't needed.
pub const UNUSED_DAYS: i64 = 30;
const UNUSED_TEXTS: usize = 20;

/// First names that look like another first name, folded: two people, not two
/// spellings of one.
const FIRST_NAMES: &str = "adriana adriano alana alan alexandra alexandre alice aline amanda ana \
    andre andrea andreia angela antonia antonio arthur artur beatriz bernardo bianca breno bruna \
    bruno caio camila carla carlos carol carolina caroline cassia cassio catarina cecilia celia \
    celio claudia claudio cristiane cristiano cristina daiane daniel daniela danielle danilo debora \
    denis denise diana diego diogo douglas edson eduarda eduardo elaine eliana eliane elisa emilia \
    emilio erica erico evandro fabiana fabiano fabio fabiola felipe fernanda fernando flavia flavio \
    francisca francisco gabriel gabriela gilberto giovana giovanna giovanni gisele guilherme gustavo \
    heitor helena helio henrique hugo igor isabel isabela isadora ivan jaqueline joana joao jonas \
    jorge jose josiane joyce julia juliana juliane juliano julio karen karina katia larissa laura \
    leandro leonardo leticia lidia livia lorena luana luan lucas lucia luciana luciano luis luisa \
    luiz luiza marcela marcelo marcia marcio marco marcos maria mariana mariane marina mario marisa \
    marta mateus matheus mauricio mauro mayara melissa michel michele miguel milena monica murilo \
    natalia nathalia nicolas olivia otavio pablo patricia paula paulo pedro priscila rafael rafaela \
    raquel raul rebeca regina renan renata renato ricardo roberta roberto rodrigo rogerio romulo \
    rosana rosangela samara samuel sandra sandro sara sergio silvana silvia silvio simone sofia \
    sonia suelen tais tania tatiana tatiane thais thiago tiago valentina valeria vanessa vera \
    veronica vicente victor vitor vitoria viviane wagner wesley willian yasmin yuri";

#[derive(Debug, PartialEq)]
pub struct Add {
    pub word: String,
    /// The other ways it was written, the most common first.
    pub spellings: Vec<String>,
    /// How many times it was written in those ways.
    pub times: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unneeded<'a> {
    /// The same as this other custom word.
    Repeats(&'a str),
    /// Not said since the date it was first seen in the list.
    Unused,
}

#[derive(Default)]
struct Seen {
    times: usize,
    /// Without a capital.
    plain: usize,
    /// With a capital in the middle of a sentence.
    named: usize,
    texts: HashSet<usize>,
    forms: HashMap<String, usize>,
}

fn count(texts: &[String]) -> HashMap<String, Seen> {
    let mut seen: HashMap<String, Seen> = HashMap::new();
    for (n, text) in texts.iter().enumerate() {
        let mut start = true;
        for raw in text.split_whitespace() {
            let word = raw.trim_matches(|c: char| !c.is_alphanumeric());
            if word.is_empty() {
                continue;
            }
            let entry = seen.entry(word.to_lowercase()).or_default();
            let capital = word.chars().next().is_some_and(char::is_uppercase);
            entry.times += 1;
            entry.plain += usize::from(!capital);
            entry.named += usize::from(capital && !start);
            entry.texts.insert(n);
            *entry.forms.entry(word.to_string()).or_default() += 1;
            start = raw.ends_with(['.', '!', '?', '…', ':']);
        }
    }
    seen
}

/// Two spellings of one name, rather than two names.
fn same_name(a: &str, b: &str) -> bool {
    // Too different in length to be alike, and quick to tell.
    if a.chars().count().abs_diff(b.chars().count()) > 4 {
        return false;
    }
    let (a, b) = (due::fold(a), due::fold(b));
    if a == b {
        return true;
    }
    // "Daniel" and "Daniela", or a plural.
    if a.starts_with(&b) || b.starts_with(&a) {
        return false;
    }
    let first_name = |w: &str| FIRST_NAMES.split_whitespace().any(|n| n == w);
    if first_name(&a) && first_name(&b) {
        return false;
    }
    normalized_levenshtein(&a, &b) >= ALIKE
}

/// Names in `texts` that come out in more than one way. `typed` are the names
/// of people and tags, which the user wrote and so are right.
pub fn to_add(texts: &[String], typed: &[String], custom: &[String]) -> Vec<Add> {
    let seen = count(texts);
    let names: Vec<(&String, &Seen)> = seen
        .iter()
        .filter(|(key, s)| {
            s.named > 0
                && s.plain == 0
                && key.chars().count() >= MIN_TYPED_CHARS
                && key.chars().all(char::is_alphabetic)
        })
        .collect();
    let have: HashSet<String> = custom.iter().flat_map(|w| due::words(w)).collect();

    // The right spellings: typed ones first, then the common ones.
    let mut right: Vec<(String, String, Option<usize>)> = typed
        .iter()
        .flat_map(|t| t.split_whitespace())
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| {
            w.chars().count() >= MIN_TYPED_CHARS
                && w.chars().next().is_some_and(char::is_uppercase)
                && w.chars().all(char::is_alphabetic)
        })
        .map(|w| (w.to_lowercase(), w.to_string(), None))
        .collect();
    let typed_keys: HashSet<String> = right.iter().map(|r| r.0.clone()).collect();
    let mut common: Vec<_> = names
        .iter()
        .filter(|(key, s)| {
            key.chars().count() >= MIN_CHARS
                && s.times >= MIN_TIMES
                && s.texts.len() >= MIN_TEXTS
                && !typed_keys.contains(*key)
        })
        .collect();
    common.sort_by(|a, b| b.1.times.cmp(&a.1.times).then(a.0.cmp(b.0)));
    for (key, s) in common {
        let mut forms: Vec<_> = s.forms.iter().collect();
        forms.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        right.push(((*key).clone(), forms[0].0.clone(), Some(s.times)));
    }

    let mut out: Vec<Add> = Vec::new();
    let mut used: HashSet<&str> = HashSet::new();
    let mut done: HashSet<String> = HashSet::new();
    for (key, word, times) in &right {
        if have.contains(&due::fold(key))
            || used.contains(key.as_str())
            || !done.insert(key.clone())
        {
            continue;
        }
        let mut others: Vec<_> = names
            .iter()
            .filter(|(other, s)| {
                *other != key
                    && !typed_keys.contains(*other)
                    && !have.contains(&due::fold(other))
                    && times.is_none_or(|t| t >= s.times * MORE_COMMON)
                    && same_name(key, other)
            })
            .collect();
        if others.is_empty() {
            continue;
        }
        others.sort_by(|a, b| b.1.times.cmp(&a.1.times).then(a.0.cmp(b.0)));
        used.extend(others.iter().map(|(other, _)| other.as_str()));
        out.push(Add {
            word: word.clone(),
            times: others.iter().map(|(_, s)| s.times).sum(),
            spellings: others
                .iter()
                .take(SHOWN)
                .filter_map(|(_, s)| s.forms.iter().max_by_key(|(f, n)| (**n, *f)))
                .map(|(form, _)| form.clone())
                .collect(),
        });
    }
    out.sort_by(|a, b| b.times.cmp(&a.times).then(a.word.cmp(&b.word)));
    out.truncate(MOST);
    out
}

/// The custom words that could go. `texts` come with their time, and `since`
/// says when each word was first seen in the list, both in Unix seconds.
pub fn to_remove<'a>(
    custom: &'a [String],
    texts: &[(i64, String)],
    since: &HashMap<String, i64>,
    now: i64,
) -> Vec<(&'a str, Unneeded<'a>)> {
    // "Whats App" is "WhatsApp".
    let bare = |w: &str| -> String {
        w.to_lowercase()
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .collect()
    };
    let mut out = Vec::new();
    let mut kept: HashMap<String, &str> = HashMap::new();
    for word in custom {
        if let Some(first) = kept.get(&bare(word)) {
            out.push((word.as_str(), Unneeded::Repeats(first)));
            continue;
        }
        kept.insert(bare(word), word);
        let Some(&added) = since.get(word) else {
            continue;
        };
        if now - added < UNUSED_DAYS * 86_400 {
            continue;
        }
        let later: Vec<&String> = texts
            .iter()
            .filter(|(at, _)| *at >= added)
            .map(|(_, text)| text)
            .collect();
        // Looked for without accents or spaces: finding too much only means
        // that the word stays.
        let bare_folded = |w: &str| -> String { due::words(w).concat() };
        let wanted = bare_folded(word);
        if later.len() >= UNUSED_TEXTS
            && !wanted.is_empty()
            && !later.iter().any(|text| bare_folded(text).contains(&wanted))
        {
            out.push((word.as_str(), Unneeded::Unused));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(all: &[&str]) -> Vec<String> {
        all.iter().map(|t| t.to_string()).collect()
    }

    #[test]
    fn a_name_spelled_in_more_than_one_way() {
        let said = texts(&[
            "Abri o Vozerio hoje. O Vozerio travou.",
            "Testei o Vazeril e depois o Vozerio.",
            "Gostei do Vozerio, menos do Voserio.",
        ]);
        let found = to_add(&said, &[], &[]);
        assert_eq!(
            found,
            [Add {
                word: "Vozerio".into(),
                spellings: vec!["Vazeril".into(), "Voserio".into()],
                times: 2,
            }]
        );
        assert_eq!(to_add(&said, &[], &texts(&["vozerio"])), []);
    }

    #[test]
    fn a_name_the_user_typed_is_right_even_if_rarer() {
        let said = texts(&["Falei com a Tainah. A Tainah vem.", "E a Tainah também."]);
        let found = to_add(&said, &texts(&["Thaynah Reis"]), &[]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].word, "Thaynah");
        assert_eq!(found[0].spellings, ["Tainah"]);
    }

    #[test]
    fn different_names_are_not_spellings() {
        let said = texts(&[
            "Vi a Mariana, a Mariana e a Marina no Brasil.",
            "Falei com a Mariana e com o Daniel no Brasil.",
            "Vi a Mariana, o Daniel, o Daniel e a Daniela. Fui do Brasil a Brasília.",
            "O preço e o prazo do contato e do contrato.",
        ]);
        assert_eq!(to_add(&said, &[], &[]), []);
    }

    #[test]
    fn words_that_could_go() {
        let custom = texts(&[
            "Vozerio",
            "WhatsApp",
            "Whats app",
            "Zylker",
            "Nova",
            "Recente",
        ]);
        let day = 86_400;
        let said: Vec<(i64, String)> = (0..25)
            .map(|i| (i * day, "abri o vozerio, coisa nova".to_string()))
            .collect();
        let mut since: HashMap<String, i64> = custom.iter().map(|w| (w.clone(), 0)).collect();
        since.insert("Recente".into(), 30 * day);
        since.remove("WhatsApp");
        assert_eq!(
            to_remove(&custom, &said, &since, 40 * day),
            [
                ("Whats app", Unneeded::Repeats("WhatsApp")),
                ("Zylker", Unneeded::Unused),
            ]
        );
        // Too little said to tell.
        assert_eq!(to_remove(&custom, &said[..5], &since, 40 * day).len(), 1);
    }
}
