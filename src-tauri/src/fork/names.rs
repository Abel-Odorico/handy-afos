//! Puts back the names that post-processing misspelled.
//!
//! A small model sometimes rewrites a name it doesn't know as something close
//! to it, or takes one misheard spelling to every place the name appears. Where
//! a name went missing and a word close to it was gained, the name goes back.
//! Names are the user's custom words and the words written with a capital in
//! the middle of a sentence.

use std::collections::{HashMap, HashSet};

use log::info;
use strsim::normalized_levenshtein;

/// Shorter names are too easily close to an ordinary word.
const MIN_CHARS: usize = 4;
/// From 0 to 1, how close the made-up word has to be.
const MIN_SIMILARITY: f64 = 0.6;
/// Below this share of words in common, the text was translated or rewritten,
/// and a different spelling may be meant ("Lisboa", "Lisbon").
const MIN_WORDS_KEPT: f64 = 0.6;

/// `word` without the punctuation around it.
fn bare(word: &str) -> &str {
    word.trim_matches(|c: char| !c.is_alphanumeric())
}

fn keys(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split_whitespace()
        .map(|word| bare(word).to_lowercase())
        .filter(|key| !key.is_empty())
}

fn count(text: &str) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for key in keys(text) {
        *counts.entry(key).or_default() += 1;
    }
    counts
}

/// The names in `text`, by their lowercase form.
fn names(text: &str, custom_words: &[String]) -> HashMap<String, String> {
    let custom: HashSet<String> = custom_words.iter().flat_map(|word| keys(word)).collect();
    let mut names = HashMap::new();
    let mut sentence_start = true;
    for word in text.split_whitespace() {
        let name = bare(word);
        let key = name.to_lowercase();
        let capital = name.chars().next().is_some_and(char::is_uppercase);
        if name.chars().count() >= MIN_CHARS
            && (custom.contains(&key) || (capital && !sentence_start))
        {
            names.entry(key).or_insert_with(|| name.to_string());
        }
        sentence_start = word.ends_with(['.', '!', '?', '…', ':']);
    }
    names
}

/// `result`, with the names of `source` it misspelled written as they were.
pub fn restore(source: &str, result: &str, custom_words: &[String]) -> String {
    let before = count(source);
    let after = count(result);
    let total: usize = after.values().sum();
    let kept: usize = after
        .iter()
        .filter(|(key, _)| before.contains_key(*key))
        .map(|(_, n)| n)
        .sum();
    if total == 0 || (kept as f64) < total as f64 * MIN_WORDS_KEPT {
        return result.to_string();
    }

    let extra = |key: &str| {
        let had = before.get(key).copied().unwrap_or(0);
        after.get(key).copied().unwrap_or(0).saturating_sub(had)
    };
    let mut words: Vec<String> = result
        .split_inclusive(char::is_whitespace)
        .map(str::to_string)
        .collect();
    let mut restored = 0;
    for (key, name) in names(source, custom_words) {
        let gone = before[&key].saturating_sub(after.get(&key).copied().unwrap_or(0));
        if gone == 0 {
            continue;
        }
        let closest = after
            .keys()
            .filter(|other| extra(other) > 0)
            .map(|other| (normalized_levenshtein(&key, other), other))
            .filter(|(similarity, _)| *similarity >= MIN_SIMILARITY)
            .max_by(|(a, x), (b, y)| a.total_cmp(b).then(y.cmp(x)));
        let Some((_, wrong)) = closest else { continue };
        for at in misspelled(source, &words, &key, wrong, gone.min(extra(wrong))) {
            let made_up = bare(&words[at]).to_string();
            words[at] = words[at].replacen(&made_up, &name, 1);
            restored += 1;
        }
    }
    if restored > 0 {
        info!("Put back {restored} name(s) that post-processing misspelled");
    }
    words.concat()
}

/// Which of `words` are `wrong` where the source had `name`. When both texts
/// mention the two equally often, they pair up in order; otherwise the last
/// `count` are taken.
fn misspelled(source: &str, words: &[String], name: &str, wrong: &str, count: usize) -> Vec<usize> {
    let mentions: Vec<String> = keys(source)
        .filter(|key| key == name || key == wrong)
        .collect();
    let found: Vec<(usize, String)> = words
        .iter()
        .enumerate()
        .map(|(at, word)| (at, bare(word).to_lowercase()))
        .filter(|(_, key)| key == name || key == wrong)
        .collect();
    if mentions.len() == found.len() {
        return mentions
            .iter()
            .zip(&found)
            .filter(|(was, (_, is))| *was == name && is == wrong)
            .map(|(_, (at, _))| *at)
            .collect();
    }
    let mut last: Vec<usize> = found
        .iter()
        .rev()
        .filter(|(_, key)| key == wrong)
        .map(|(at, _)| *at)
        .take(count)
        .collect();
    last.reverse();
    last
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(source: &str, result: &str, custom: &[&str], expected: &str) {
        let custom: Vec<String> = custom.iter().map(|w| w.to_string()).collect();
        assert_eq!(restore(source, result, &custom), expected);
    }

    #[test]
    fn a_misspelled_name_is_put_back_with_its_punctuation() {
        check(
            "hum, eu abri o Vozerio, e o Vozerio travou",
            "Eu abri o Vazeril, e o Vozerio travou.",
            &[],
            "Eu abri o Vozerio, e o Vozerio travou.",
        );
    }

    #[test]
    fn one_misheard_spelling_does_not_spread() {
        check(
            "abri o Vazeril hoje e gostei do Vozerio porque o Vozerio é rápido",
            "Abri o Vazeril hoje e gostei do Vazeril porque o Vazeril é rápido.",
            &[],
            "Abri o Vazeril hoje e gostei do Vozerio porque o Vozerio é rápido.",
        );
    }

    #[test]
    fn a_custom_word_counts_as_a_name_anywhere() {
        let source = "vozerio abriu bem hoje de manhã";
        let result = "Vazeril abriu bem hoje de manhã.";
        check(source, result, &[], result);
        check(
            source,
            result,
            &["Vozerio"],
            "vozerio abriu bem hoje de manhã.",
        );
    }

    #[test]
    fn a_name_the_speaker_corrected_stays_corrected() {
        let result = "Fala com a Mariana amanhã.";
        check(
            "fala com a Marina, não, com a Mariana amanhã",
            result,
            &[],
            result,
        );
    }

    #[test]
    fn ordinary_changes_are_left_alone() {
        for (source, result) in [
            ("a gente tava no Rio de Janeiro", "A gente estava no Rio."),
            ("manda pro João hoje", "Manda para o João hoje."),
            (
                "eu vi o Pedro ontem de noite",
                "Eu vi o Rafael ontem de noite.",
            ),
        ] {
            check(source, result, &[], result);
        }
    }

    #[test]
    fn a_translation_keeps_its_own_spelling() {
        let result = "We are going to Lisbon in January with everyone.";
        check(
            "a gente vai pra Lisboa em janeiro com todo mundo",
            result,
            &["Lisboa"],
            result,
        );
    }

    #[test]
    fn line_breaks_survive() {
        check(
            "traz caneta, papel e o livro do Saramago",
            "Traz:\n- caneta\n- papel\n- o livro do Saramargo",
            &[],
            "Traz:\n- caneta\n- papel\n- o livro do Saramago",
        );
    }
}
