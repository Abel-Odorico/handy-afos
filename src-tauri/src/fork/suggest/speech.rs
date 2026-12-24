//! What the suggestions read from a conversation: who said each sentence,
//! which words in it are people's names, and who is being spoken to.

use std::collections::HashSet;

use crate::fork::due;

/// Words written with a capital that aren't people, folded.
const NOT_PEOPLE: &str = "brasil brazil portugal deus god google meet zoom teams slack whatsapp \
    excel word outlook gmail drive chrome apple mac iphone android windows microsoft openai chatgpt \
    claude gemini siri alexa handy vozerio pix cpf cnpj monday tuesday wednesday thursday friday \
    saturday sunday january february march april june july august september october november december \
    segunda terca quarta quinta sexta sabado domingo janeiro fevereiro marco abril maio junho julho \
    agosto setembro outubro novembro dezembro natal english portuguese brazilian american okay \
    gente pessoal galera cara mano senhor senhora doutor doutora obrigado obrigada valeu beleza \
    mae pai amor filho filha mum mom dad honey sir reverend america canada estados unidos europa \
    then well yes yeah hello thanks sorry please everyone guys";

/// Said right before a name when calling someone, folded.
const GREETING: &[&str] = &[
    "oi", "ola", "fala", "opa", "dia", "tarde", "noite", "hi", "hey", "hello", "morning",
];
/// The same, but for something that person has just said or done.
const THANKING: &[&str] = &[
    "obrigado", "obrigada", "valeu", "perfeito", "otimo", "isso", "exato", "concordo", "thanks",
    "exactly", "perfect",
];

/// A word of a sentence.
#[derive(Debug)]
struct Token {
    /// As written, without the punctuation around it.
    word: String,
    key: String,
    capital: bool,
    /// The punctuation after it.
    after: String,
}

fn tokens(sentence: &str) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::new();
    for raw in sentence.split_whitespace() {
        let word = raw.trim_matches(|c: char| !c.is_alphanumeric());
        if word.is_empty() {
            // A dash on its own belongs to what came before.
            if let Some(last) = out.last_mut() {
                last.after.push_str(raw);
            }
            continue;
        }
        let end = raw.rfind(word).map_or(raw.len(), |at| at + word.len());
        out.push(Token {
            word: word.to_string(),
            key: due::fold(word),
            capital: word.chars().next().is_some_and(char::is_uppercase),
            after: raw[end..].to_string(),
        });
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sentence {
    /// `None` when the voices weren't separated.
    pub speaker: Option<i64>,
    pub start_ms: Option<i64>,
    pub text: String,
    /// Which turn it's in: a voice's lines in a row are one.
    pub turn: usize,
}

/// `text` cut after each full stop.
fn cut(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let ends = matches!(c, '.' | '!' | '?' | '…' | '\n')
            && chars.peek().is_none_or(|(_, next)| next.is_whitespace());
        if ends {
            out.push(text[start..at + c.len_utf8()].trim());
            start = at + c.len_utf8();
        }
    }
    out.push(text[start..].trim());
    out.retain(|s| !s.is_empty());
    out
}

/// A conversation with separated voices, from its lines: start, end, voice
/// and text. Times inside a line are estimated from how much was said before.
pub fn spoken(lines: &[(i64, i64, i64, String)]) -> Vec<Sentence> {
    let mut out = Vec::new();
    let mut turn = 0;
    let mut last = None;
    for (start, end, speaker, text) in lines {
        if last.is_some_and(|l| l != *speaker) {
            turn += 1;
        }
        last = Some(*speaker);
        let total = text.chars().count().max(1) as i64;
        let mut before = 0;
        for sentence in cut(text) {
            out.push(Sentence {
                speaker: Some(*speaker),
                start_ms: Some(start + (end - start) * before / total),
                text: sentence.to_string(),
                turn,
            });
            before += sentence.chars().count() as i64 + 1;
        }
    }
    out
}

/// A text whose voices weren't separated.
pub fn written(text: &str) -> Vec<Sentence> {
    cut(text)
        .into_iter()
        .map(|sentence| Sentence {
            speaker: None,
            start_ms: None,
            text: sentence.to_string(),
            turn: 0,
        })
        .collect()
}

/// A person's name in a sentence: its first word, how many words, and the name.
#[derive(Debug, PartialEq)]
pub struct Mention {
    pub at: usize,
    pub len: usize,
    pub name: String,
}

/// Tells people's names from other words in one conversation.
pub struct People {
    /// Keys written as names here: with a capital in the middle of a
    /// sentence, and never without one.
    names: HashSet<String>,
    /// The names the user gave to voices, in any conversation.
    known: Vec<String>,
}

impl People {
    pub fn new(sentences: &[Sentence], known: &[String]) -> Self {
        let mut names = HashSet::new();
        let mut plain = HashSet::new();
        for sentence in sentences {
            for (i, token) in tokens(&sentence.text).into_iter().enumerate() {
                if !token.capital {
                    plain.insert(token.key);
                } else if i > 0 {
                    names.insert(token.key);
                }
            }
        }
        names.retain(|key| {
            key.chars().count() >= 3
                && !plain.contains(key)
                && key.chars().all(char::is_alphabetic)
                && !NOT_PEOPLE.split_whitespace().any(|w| w == key)
        });
        Self {
            names,
            known: known.to_vec(),
        }
    }

    /// `name` as the user writes it: "marina" is "Marina Souza" if she is the
    /// only Marina among the people they named.
    pub fn as_known(&self, name: &str) -> String {
        let said = due::words(name);
        if let Some(same) = self.known.iter().find(|k| due::words(k) == said) {
            return same.clone();
        }
        let mut longer = self
            .known
            .iter()
            .filter(|k| due::words(k).starts_with(&said));
        match (longer.next(), longer.next()) {
            (Some(one), None) => one.clone(),
            _ => name.to_string(),
        }
    }

    fn is_name(&self, token: &Token) -> bool {
        token.capital
            && (self.names.contains(&token.key)
                || self
                    .known
                    .iter()
                    .any(|k| due::words(k).first() == Some(&token.key)))
    }

    fn mentions_in(&self, tokens: &[Token]) -> Vec<Mention> {
        let mut out = Vec::new();
        let mut at = 0;
        while at < tokens.len() {
            if !self.is_name(&tokens[at]) {
                at += 1;
                continue;
            }
            // "Marina Souza"
            let len = match tokens.get(at + 1) {
                Some(next)
                    if tokens[at].after.is_empty() && next.capital && {
                        self.names.contains(&next.key)
                    } =>
                {
                    2
                }
                _ => 1,
            };
            let said: Vec<&str> = tokens[at..at + len]
                .iter()
                .map(|t| t.word.as_str())
                .collect();
            out.push(Mention {
                at,
                len,
                name: self.as_known(&said.join(" ")),
            });
            at += len;
        }
        out
    }

    /// The people a sentence speaks to: "Marina, você manda?". The flag says
    /// whether it answers what they have just said: "Obrigado, Marina".
    pub fn called(&self, sentence: &str) -> Vec<(String, bool)> {
        let tokens = tokens(sentence);
        let mentions = self.mentions_in(&tokens);
        let mut out = Vec::new();
        for (i, m) in mentions.iter().enumerate() {
            let before = m.at.checked_sub(1).map(|b| &tokens[b]);
            let after = &tokens[m.at + m.len - 1].after;
            // "Marina, Bruno e Carla vão": people talked about.
            let in_a_list = i
                .checked_sub(1)
                .is_some_and(|p| mentions[p].at + mentions[p].len == m.at)
                || mentions
                    .get(i + 1)
                    .is_some_and(|next| next.at == m.at + m.len)
                || tokens
                    .get(m.at + m.len)
                    .is_some_and(|next| matches!(next.key.as_str(), "e" | "and"));
            let said_before = before.map_or("", |b| b.key.as_str());
            let greeted = GREETING.contains(&said_before);
            let thanked = THANKING.contains(&said_before)
                || (said_before == "you" && m.at > 1 && tokens[m.at - 2].key == "thank");
            let set_apart = before.is_none_or(|b| b.after.starts_with(','));
            // "Marina, que cuida disso, vem": told about, not called.
            let described = !sentence.trim_end().ends_with('?')
                && tokens
                    .get(m.at + m.len)
                    .is_some_and(|next| matches!(next.key.as_str(), "que" | "who" | "whose"));
            // "Marina." on its own is as likely an answer.
            let alone = m.len == tokens.len() && !after.starts_with(['?', ',', '!']);
            let ends = m.at + m.len == tokens.len() || after.starts_with([',', '?', '!', '.', '…']);
            if !in_a_list && !described && !alone && ends && (set_apart || greeted || thanked) {
                out.push((m.name.clone(), thanked));
            }
        }
        out
    }

    /// The name someone gives as their own: "aqui é a Marina".
    pub fn introduced(&self, sentence: &str) -> Option<String> {
        const WAYS: &[&[&str]] = &[
            &["aqui", "e"],
            &["aqui", "quem", "fala", "e"],
            &["quem", "fala", "e"],
            &["quem", "esta", "falando", "e"],
            &["quem", "ta", "falando", "e"],
            &["meu", "nome", "e"],
            &["me", "chamo"],
            &["eu", "sou"],
            &["my", "name", "is"],
            &["my", "name's"],
            &["i'm"],
            &["i", "am"],
            &["this", "is"],
        ];
        let tokens = tokens(sentence);
        // Whisper writes either apostrophe.
        let keys: Vec<String> = tokens.iter().map(|t| t.key.replace('’', "'")).collect();
        self.mentions_in(&tokens).into_iter().find_map(|m| {
            let mut before = m.at;
            if before > 0 && matches!(keys[before - 1].as_str(), "o" | "a") {
                before -= 1;
            }
            let way = WAYS.iter().find(|way| {
                before >= way.len()
                    && keys[before - way.len()..before]
                        .iter()
                        .zip(way.iter())
                        .all(|(k, w)| k == w)
                    // "Bruno, aqui é, a Marina": not one phrase.
                    && tokens[before - way.len()..m.at]
                        .iter()
                        .all(|t| !t.after.contains('.'))
            })?;
            let start = before - way.len();
            // "Ele acha que eu sou a Marina", "não sou a Marina", "is this Ana?"
            let doubted = start > 0
                && matches!(
                    keys[start - 1].as_str(),
                    "que" | "nao" | "se" | "that" | "not" | "if"
                );
            // "This is Lisbon, in Portugal": anything can follow, unless they
            // say where they are or what they do.
            let after = tokens.get(m.at + m.len).map(|t| t.key.as_str());
            let shown = way == &["this", "is"]
                && !matches!(
                    after,
                    None | Some("speaking" | "from" | "with" | "here" | "and")
                );
            (!doubted && !shown && !sentence.trim_end().ends_with('?')).then_some(m.name)
        })
    }

    /// Someone said to be doing something: "a Marina vai mandar", "fica com o
    /// Bruno".
    pub fn assigned(&self, sentence: &str) -> Option<String> {
        const DOES: &[&str] = &[
            "vai", "fica", "ficou", "manda", "envia", "faz", "deve", "precisa", "cuida", "will",
            "should", "needs", "is",
        ];
        const LEFT_TO: &[&str] = &[
            "fica", "ficou", "deixa", "deixar", "ficar", "up", "assigned",
        ];
        let tokens = tokens(sentence);
        self.mentions_in(&tokens).into_iter().find_map(|m| {
            let next = tokens.get(m.at + m.len);
            let does = tokens[m.at + m.len - 1].after.is_empty()
                && next.is_some_and(|n| DOES.contains(&n.key.as_str()));
            let mut before = m.at;
            if before > 0 && matches!(tokens[before - 1].key.as_str(), "o" | "a") {
                before -= 1;
            }
            let left_to = before >= 2
                && matches!(tokens[before - 1].key.as_str(), "com" | "to")
                && tokens[before.saturating_sub(4)..before - 1]
                    .iter()
                    .any(|t| LEFT_TO.contains(&t.key.as_str()));
            (does || left_to).then_some(m.name)
        })
    }
}

/// A quote short enough to show.
pub fn quote(sentence: &str) -> String {
    const LONGEST: usize = 120;
    if sentence.chars().count() <= LONGEST {
        return sentence.to_string();
    }
    let start: String = sentence.chars().take(LONGEST).collect();
    let end = start.rfind(' ').unwrap_or(start.len());
    format!("{}…", start[..end].trim_end_matches([',', ' ']))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn people(text: &str) -> People {
        People::new(&written(text), &["Ana Souza".into()])
    }

    #[test]
    fn a_line_is_cut_into_timed_sentences() {
        let lines = [
            (0, 1000, 0, "Oi. Custa 2.500 reais?".to_string()),
            (1000, 2000, 0, "Sim".to_string()),
            (2000, 3000, 1, "Tá".to_string()),
        ];
        let said = spoken(&lines);
        let texts: Vec<_> = said.iter().map(|s| (s.text.as_str(), s.turn)).collect();
        assert_eq!(
            texts,
            [("Oi.", 0), ("Custa 2.500 reais?", 0), ("Sim", 0), ("Tá", 1)]
        );
        assert_eq!(said[0].start_ms, Some(0));
        assert!(said[1].start_ms > Some(100) && said[1].start_ms < Some(300));
    }

    #[test]
    fn who_is_called() {
        let p = people("Falei com a Marina e com o Bruno em Campinas. Então vamos, então.");
        let called = |s: &str| p.called(s);
        let marina = |thanked| vec![("Marina".to_string(), thanked)];
        assert_eq!(called("Marina, você manda?"), marina(false));
        assert_eq!(called("E aí, Marina?"), marina(false));
        assert_eq!(called("Bom dia Marina, tudo bem?"), marina(false));
        assert_eq!(called("Obrigado, Marina."), marina(true));
        // The whole name the user gave.
        assert_eq!(
            called("Ana, pode falar."),
            vec![("Ana Souza".to_string(), false)]
        );
        for talked_about in [
            "A Marina mandou.",
            "Marina, Bruno e eu fomos.",
            "Marina.",
            "Marina, que cuida disso, vem amanhã.",
            "Fui com a Marina, ontem.",
            "Então, vamos.",
        ] {
            assert_eq!(called(talked_about), vec![], "{talked_about}");
        }
    }

    #[test]
    fn who_introduces_themselves() {
        let p = people("Falei com a Marina Prado e com o Bruno.");
        let name = |s: &str| p.introduced(s);
        assert_eq!(
            name("Oi, aqui é a Marina Prado."),
            Some("Marina Prado".into())
        );
        assert_eq!(name("Eu sou o Bruno, do financeiro."), Some("Bruno".into()));
        assert_eq!(name("Hi, I'm Bruno."), Some("Bruno".into()));
        assert_eq!(name("Eu sou a favor."), None);
        assert_eq!(name("Eu não sou a Marina."), None);
        assert_eq!(name("Ele achou que eu sou o Bruno."), None);
        assert_eq!(name("Aqui é a Marina?"), None);
    }

    #[test]
    fn who_was_given_something_to_do() {
        let p = people("Falei com a Marina e com o Bruno.");
        let name = |s: &str| p.assigned(s);
        assert_eq!(
            name("A Marina vai mandar o contrato."),
            Some("Marina".into())
        );
        assert_eq!(name("O contrato fica com o Bruno."), Some("Bruno".into()));
        assert_eq!(name("Manda o contrato para a Marina."), None);
        assert_eq!(name("Falei com o Bruno do contrato."), None);
    }
}
