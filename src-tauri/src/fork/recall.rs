//! Finds the parts of past conversations that a question is about.
//!
//! It is a word search, ranked with BM25: it needs no model, sends nothing
//! anywhere and reads everything in `dashboard.db` in a moment. Conversations
//! are cut into passages of a few lines, so that a language model with a small
//! context gets the right minutes of a long meeting, and an answer can point
//! at them. Words are compared by their stem ("combinamos", "combinado"), and
//! the title, the people and the tags of a conversation count for every
//! passage in it.

use anyhow::Result;
use chrono::{Datelike, Duration, Local, Months, NaiveDate, TimeZone};
use rusqlite::Connection;
use rust_stemmers::{Algorithm, Stemmer};
use std::collections::{BTreeSet, HashMap, HashSet};

use super::due::{self, words};
use super::summaries;

/// A passage closes at the end of the line that takes it past this.
const PASSAGE_CHARS: usize = 600;
/// BM25's usual term saturation, and a mild preference for short passages:
/// dictations are short without being more relevant.
const K1: f64 = 1.2;
const B: f64 = 0.4;
/// What a word found in the title, people or tags is worth, next to one said.
const HEADING: f64 = 0.8;
/// What a passage inherits from the ones around it: the answer often comes
/// right after the words of the question.
const NEIGHBOUR: f64 = 0.25;
/// Words like "combinamos" and "reunião" say little about which conversation.
const VAGUE: f64 = 0.2;
/// Passages scoring less than this share of the best one are left out.
const CUTOFF: f64 = 0.3;
/// How much a conversation from today gains over an old one.
const RECENCY: f64 = 0.15;
const RECENCY_DAYS: f64 = 60.0;
/// How much a conversation gains for being from the month that was mentioned.
const MONTH: f64 = 1.6;
/// Fewer words than this is no meeting, for "the last meeting".
const MEETING_WORDS: usize = 80;
/// A dictation this short made of the question's words is the question itself,
/// dictated into Handy.
const ECHO_WORDS: usize = 40;

const STOP: &str = "a o as os um uma uns umas de do da dos das em no na nos nas num numa por pelo pela \
    pelos pelas para pra pro pros pras com sem ao aos e ou mas que quem qual quais quando onde como \
    quanto quanta quantos quantas porque se ja nao sim eu tu ele ela eles elas nos voce voces me te lhe \
    meu minha meus minhas seu sua seus suas nosso nossa nossos nossas este esta estes estas esse essa \
    esses essas isso isto aquilo aquele aquela foi foram era eram ser sao e esta estao estava ter tem \
    tinha teve ha houve vai vou vamos ir mais menos muito muita tambem so ate entre sobre cada algum \
    alguma alguns algumas todo toda todos todas the an of to in on at by for with from and or but that \
    which who whom what when where how why is are was were be been do does did have has had i you he she \
    it we they me my your his her our their this these those there any some all not about";

/// Vague words, before stemming.
const ASKING: &str = "falar falou falamos falei falado dizer disse dissemos disseram conversar \
    conversamos conversa conversas reuniao reunioes chamada chamadas ligacao gravacao transcricao \
    assunto coisa coisas contar contou mencionar mencionou comentar comentou ficou ficaram ficar \
    lembrar lembra saber said say talk talked discuss discussed meeting meetings call mention mentioned";

/// Ways to say that something was settled; asking with one looks for all.
const SETTLED: &str =
    "combinar combinamos combinado combinou combinaram decidir decidimos decidido \
    decidiu decisao acertar acertamos acertado fechar fechamos fechado definir definimos definido \
    acordo acordamos agree agreed decide decided decision settled";

fn stem(word: &str) -> String {
    // Plurals the stemmer keeps apart from their singular: "reuniões".
    let singular = [("oes", "ao"), ("aes", "ao"), ("ais", "al"), ("ns", "m")]
        .iter()
        .find_map(|(plural, one)| {
            word.strip_suffix(plural)
                .filter(|start| start.len() > 2)
                .map(|start| format!("{start}{one}"))
        });
    let word = singular.as_deref().unwrap_or(word);
    Stemmer::create(Algorithm::Portuguese)
        .stem(word)
        .into_owned()
}

fn stems(text: &str) -> Vec<String> {
    words(text).iter().map(|w| stem(w)).collect()
}

/// The stems in `text` that say something.
pub fn content(text: &str) -> HashSet<String> {
    let stop: HashSet<&str> = STOP.split_whitespace().collect();
    words(text)
        .iter()
        .filter(|w| !stop.contains(w.as_str()))
        .map(|w| stem(w))
        .collect()
}

/// Which conversations a question limits itself to.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scope {
    /// From the first day to the day after the last.
    pub days: Option<(NaiveDate, NaiveDate)>,
    /// "The last meeting".
    pub last: bool,
}

/// A question, taken apart.
#[derive(Debug, Default)]
struct Query {
    /// Stems and how much each one counts.
    terms: HashMap<String, f64>,
    /// The words that say what it is about, in order: stem and word.
    asked: Vec<(String, String)>,
    scope: Scope,
    /// First day of a month that was mentioned.
    month: Option<NaiveDate>,
}

fn week_start(day: NaiveDate) -> NaiveDate {
    day - Duration::days(i64::from(day.weekday().num_days_from_monday()))
}

fn month_start(day: NaiveDate) -> NaiveDate {
    day.with_day(1).unwrap_or(day)
}

/// The past days that `said` names from word `i` on, and how many words that
/// takes.
fn days_at(said: &[String], i: usize, today: NaiveDate) -> Option<((NaiveDate, NaiveDate), usize)> {
    let word = |k: usize| said.get(i + k).map_or("", String::as_str);
    let one = |day: NaiveDate| (day, day + Duration::days(1));
    let tomorrow = today + Duration::days(1);
    let this_week = week_start(today);
    let this_month = month_start(today);
    let last_week = (this_week - Duration::days(7), this_week);
    let last_month = (this_month - Months::new(1), this_month);
    let this = |w: &str| {
        matches!(
            w,
            "esta"
                | "essa"
                | "nesta"
                | "nessa"
                | "desta"
                | "dessa"
                | "este"
                | "esse"
                | "neste"
                | "nesse"
                | "deste"
                | "desse"
                | "this"
        )
    };
    Some(match (word(0), word(1)) {
        ("hoje" | "today", _) => (one(today), 1),
        ("ontem" | "yesterday", _) => (one(today - Duration::days(1)), 1),
        ("anteontem", _) => (one(today - Duration::days(2)), 1),
        ("semana", "passada") | ("last", "week") => (last_week, 2),
        ("mes", "passado") | ("last", "month") => (last_month, 2),
        (w, "semana" | "week") if this(w) => ((this_week, tomorrow), 2),
        (w, "mes" | "month") if this(w) => ((this_month, tomorrow), 2),
        ("ultimos" | "ultimas" | "last", n) => {
            let n: u32 = n.parse().ok().filter(|n| (1..=999).contains(n))?;
            let start = match word(2) {
                "dias" | "dia" | "days" | "day" => today - Duration::days(i64::from(n)),
                "semanas" | "semana" | "weeks" | "week" => today - Duration::weeks(i64::from(n)),
                "meses" | "mes" | "months" | "month" => today - Months::new(n),
                _ => return None,
            };
            ((start, tomorrow), 3)
        }
        _ => return None,
    })
}

fn is_last_meeting(said: &[String], i: usize) -> bool {
    matches!(said[i].as_str(), "ultima" | "ultimo" | "last")
        && said.get(i + 1).is_some_and(|w| {
            matches!(
                w.as_str(),
                "reuniao"
                    | "conversa"
                    | "chamada"
                    | "ligacao"
                    | "gravacao"
                    | "call"
                    | "meeting"
                    | "conversation"
                    | "vez"
                    | "time"
            )
        })
}

fn read_question(question: &str, today: NaiveDate) -> Query {
    let stop: HashSet<&str> = STOP.split_whitespace().collect();
    let asking: HashSet<&str> = ASKING.split_whitespace().collect();
    let settled: HashSet<&str> = SETTLED.split_whitespace().collect();
    let said = words(question);
    let mut query = Query::default();
    let mut i = 0;
    while i < said.len() {
        let word = said[i].as_str();
        // "What is due by today" is not about today's conversations.
        let ahead = i > 0 && matches!(said[i - 1].as_str(), "para" | "pra" | "ate" | "by" | "for");
        if !ahead {
            if let Some((days, taken)) = days_at(&said, i, today) {
                query.scope.days = Some(days);
                i += taken;
                continue;
            }
        }
        if is_last_meeting(&said, i) {
            query.scope.last = true;
            i += 2;
            continue;
        }
        i += 1;
        if stop.contains(word) {
            continue;
        }
        let mut weight = 1.0;
        if settled.contains(word) {
            for other in SETTLED.split_whitespace() {
                query.terms.entry(stem(other)).or_insert(VAGUE);
            }
            continue;
        } else if asking.contains(word) {
            weight = VAGUE;
        } else if let Some(month) = due::month(word).filter(|_| word.len() > 3 && !ahead) {
            let this_year = NaiveDate::from_ymd_opt(today.year(), month, 1);
            query.month = this_year.map(|first| {
                if first > today {
                    first - Months::new(12)
                } else {
                    first
                }
            });
            weight = VAGUE;
        }
        let term = stem(word);
        if weight >= 1.0 && query.asked.iter().all(|(t, _)| *t != term) {
            query.asked.push((term.clone(), word.to_string()));
        }
        let known = query.terms.entry(term).or_insert(0.0);
        *known = known.max(weight);
    }
    query
}

/// A few lines of a conversation.
#[derive(Clone, Debug, PartialEq)]
struct Passage {
    /// Where it starts in the audio; `None` for the conversation's summary.
    start_ms: Option<i64>,
    text: String,
}

#[derive(Clone, Debug)]
pub struct Conversation {
    pub entry_id: i64,
    pub timestamp: i64,
    pub source_name: Option<String>,
    /// People who were given a name.
    pub people: Vec<String>,
    pub tags: Vec<String>,
    words: usize,
    passages: Vec<Passage>,
}

/// A passage worth reading for a question.
#[derive(Clone, Debug)]
pub struct Hit {
    /// Index in `Recall::conversations`.
    pub conversation: usize,
    pub start_ms: Option<i64>,
    pub text: String,
}

/// What was found, in the order it was said.
#[derive(Debug, Default)]
pub struct Recall {
    pub conversations: Vec<Conversation>,
    pub hits: Vec<Hit>,
    pub scope: Scope,
    /// Words of the question that are nowhere in what was found, folded.
    pub missing: Vec<String>,
}

/// `text` in sentences. A dot inside a number doesn't end one.
fn sentences(text: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in text.split_whitespace() {
        let Some(last) = out.last_mut() else { break };
        if !last.is_empty() {
            last.push(' ');
        }
        last.push_str(word);
        // Speech without punctuation still has to be cut somewhere.
        if word.ends_with(['.', '!', '?', '…']) || last.len() > PASSAGE_CHARS {
            out.push(String::new());
        }
    }
    out.retain(|s| !s.is_empty());
    out
}

/// Sentences with their start estimated from how much was said before, as the
/// reading page does.
fn timed_sentences(text: &str, start_ms: i64, duration_ms: i64) -> Vec<(i64, String)> {
    let total = text.split_whitespace().count().max(1) as i64;
    let mut before = 0;
    sentences(text)
        .into_iter()
        .map(|s| {
            let at = start_ms + duration_ms * before / total;
            before += s.split_whitespace().count() as i64;
            (at, s)
        })
        .collect()
}

fn passages_of(lines: Vec<(i64, String)>) -> Vec<Passage> {
    let mut out: Vec<Passage> = Vec::new();
    let mut full = true;
    for (start_ms, line) in lines {
        match out.last_mut().filter(|_| !full) {
            Some(last) => {
                last.text.push('\n');
                last.text.push_str(&line);
            }
            None => out.push(Passage {
                start_ms: Some(start_ms),
                text: line,
            }),
        }
        full = out.last().is_none_or(|p| p.text.len() >= PASSAGE_CHARS);
    }
    out
}

/// Every conversation with text, oldest first.
fn load(conn: &Connection) -> Result<Vec<Conversation>> {
    // By conversation: (voice, start, end, name if it has one, text).
    type Line = (i64, i64, i64, Option<String>, String);
    let mut spoken: HashMap<i64, Vec<Line>> = HashMap::new();
    let mut stmt = conn.prepare(&format!(
        "SELECT s.entry_id, s.speaker, s.start_ms, s.end_ms, n.name, s.text
         FROM speaker_segments s
         LEFT JOIN speaker_names n ON n.entry_id = s.entry_id AND n.speaker = s.speaker
         WHERE s.entry_id NOT IN ({})
         ORDER BY s.entry_id, s.idx",
        super::db::LOST_SEPARATIONS
    ))?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        spoken.entry(r.get(0)?).or_default().push((
            r.get(1)?,
            r.get(2)?,
            r.get(3)?,
            r.get(4)?,
            r.get(5)?,
        ));
    }
    let mut tags: HashMap<i64, Vec<String>> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT e.entry_id, t.name FROM entry_tags e JOIN tags t ON t.id = e.tag_id ORDER BY t.name",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        tags.entry(r.get(0)?).or_default().push(r.get(1)?);
    }
    let mut stmt = conn.prepare(
        "SELECT entry_id, timestamp, source_name, text, COALESCE(duration_ms, 0)
         FROM dashboard_events
         WHERE text IS NOT NULL AND trim(text) <> '' AND deleted_at IS NULL
         ORDER BY timestamp, entry_id",
    )?;
    let mut rows = stmt.query([])?;
    let mut all = Vec::new();
    while let Some(r) = rows.next()? {
        let entry_id: i64 = r.get(0)?;
        let text: String = r.get(3)?;
        let mut people = BTreeSet::new();
        let lines = match spoken.remove(&entry_id) {
            None => timed_sentences(&text, 0, r.get(4)?),
            Some(spoken) => {
                let mut lines = Vec::new();
                for (voice, start, end, name, text) in spoken {
                    let who = name
                        .inspect(|n| {
                            people.insert(n.clone());
                        })
                        .unwrap_or_else(|| format!("Pessoa {}", voice + 1));
                    // The name goes on every piece of a long speech, since
                    // each may be read without the others.
                    for (at, said) in long_line(&text, start, end) {
                        lines.push((at, format!("{who}: {said}")));
                    }
                }
                lines
            }
        };
        let mut passages = passages_of(lines);
        // It says in a few words what the conversation takes an hour to say.
        if let Some(report) = summaries::current_report(conn, entry_id)? {
            passages.insert(
                0,
                Passage {
                    start_ms: None,
                    text: report,
                },
            );
        }
        all.push(Conversation {
            entry_id,
            timestamp: r.get(1)?,
            source_name: r.get(2)?,
            people: people.into_iter().collect(),
            tags: tags.remove(&entry_id).unwrap_or_default(),
            words: text.split_whitespace().count(),
            passages,
        });
    }
    Ok(all)
}

/// One voice's line, cut only when it would fill a passage by itself.
fn long_line(text: &str, start_ms: i64, end_ms: i64) -> Vec<(i64, String)> {
    if text.len() <= PASSAGE_CHARS {
        return vec![(start_ms, text.trim().to_string())];
    }
    let sentences = timed_sentences(text, start_ms, end_ms - start_ms);
    passages_of(sentences)
        .into_iter()
        .map(|p| (p.start_ms.unwrap_or(start_ms), p.text.replace('\n', " ")))
        .collect()
}

fn day_of(timestamp: i64) -> Option<NaiveDate> {
    Local
        .timestamp_opt(timestamp, 0)
        .earliest()
        .map(|d| d.date_naive())
}

/// Whether a dictation is just the question, spoken into the question field.
fn is_echo(conversation: &Conversation, question: &HashSet<String>) -> bool {
    if conversation.words > ECHO_WORDS || question.len() < 3 {
        return false;
    }
    let said: HashSet<String> = conversation
        .passages
        .iter()
        .flat_map(|p| words(&p.text))
        .collect();
    let shared = said.intersection(question).count() as f64;
    2.0 * shared / (said.len() + question.len()) as f64 >= 0.8
}

struct Scored {
    conversation: usize,
    passage: usize,
    score: f64,
}

/// The passages of past conversations that `question` is about, at most
/// `budget` characters of them. `extra` are related words to look for too.
pub fn recall(
    conn: &Connection,
    question: &str,
    extra: &[String],
    budget: usize,
    today: NaiveDate,
) -> Result<Recall> {
    let conversations = load(conn)?;
    Ok(search(conversations, question, extra, budget, today))
}

fn search(
    mut conversations: Vec<Conversation>,
    question: &str,
    extra: &[String],
    budget: usize,
    today: NaiveDate,
) -> Recall {
    let mut query = read_question(question, today);
    let asked: Vec<String> = query.asked.iter().map(|(t, _)| t.clone()).collect();
    for term in extra.iter().flat_map(|e| stems(e)) {
        query.terms.entry(term).or_insert(0.5);
    }
    let question_words: HashSet<String> = words(question).into_iter().collect();
    conversations.retain(|c| !is_echo(c, &question_words));
    if let Some((from, to)) = query.scope.days {
        conversations.retain(|c| day_of(c.timestamp).is_some_and(|d| d >= from && d < to));
    }

    let headings: Vec<HashSet<String>> = conversations
        .iter()
        .map(|c| {
            let name = c.source_name.iter();
            name.chain(&c.people)
                .chain(&c.tags)
                .flat_map(|s| stems(s))
                .collect()
        })
        .collect();
    let named = |i: usize| asked.iter().filter(|t| headings[i].contains(*t)).count();
    let most_named = (0..conversations.len()).map(named).max().unwrap_or(0);
    // "The last meeting with Marina": the newest among those with her.
    let last = query.scope.last.then(|| {
        (0..conversations.len()).rev().find(|&i| {
            let c = &conversations[i];
            named(i) == most_named && (c.words >= MEETING_WORDS || !c.people.is_empty())
        })
    });
    let in_scope = |i: usize| last.is_none_or(|l| l == Some(i));

    // How often each word shows up, over all passages in scope.
    let mut counts: Vec<Vec<(HashMap<String, f64>, f64)>> = Vec::new();
    let mut seen: HashMap<String, f64> = HashMap::new();
    let (mut total, mut total_len) = (0.0, 0.0);
    for (i, c) in conversations.iter().enumerate() {
        let mut of_conversation = Vec::new();
        for p in c.passages.iter().filter(|_| in_scope(i)) {
            let mut tf: HashMap<String, f64> = HashMap::new();
            let said = words(&p.text);
            for word in &said {
                let term = stem(word);
                if query.terms.contains_key(&term) {
                    *tf.entry(term).or_default() += 1.0;
                }
            }
            for term in tf.keys() {
                *seen.entry(term.clone()).or_default() += 1.0;
            }
            total += 1.0;
            total_len += said.len() as f64;
            of_conversation.push((tf, said.len() as f64));
        }
        counts.push(of_conversation);
    }
    let average = (total_len / f64::max(total, 1.0)).max(1.0);
    let idf = |term: &String| {
        let n = seen.get(term).copied().unwrap_or(0.0);
        (1.0 + (total - n + 0.5) / (n + 0.5)).ln()
    };

    // With nothing left to look for besides the days, the meeting or the
    // people, everything there matters: summaries first, then in order.
    let scoped = query.scope.days.is_some() || last.is_some();
    let overview = scoped
        && asked
            .iter()
            .all(|t| (0..headings.len()).any(|i| in_scope(i) && headings[i].contains(t)));

    let mut scored = Vec::new();
    for (i, c) in conversations.iter().enumerate() {
        if overview && named(i) < most_named {
            continue;
        }
        let own: Vec<f64> = counts[i]
            .iter()
            .map(|(tf, len)| {
                tf.iter()
                    .map(|(term, n)| {
                        let norm = K1 * (1.0 - B + B * len / average);
                        query.terms[term] * idf(term) * n * (K1 + 1.0) / (n + norm)
                    })
                    .sum()
            })
            .collect();
        // The rarer the name, the more it says.
        let with_heading = conversations.len() as f64;
        let heading: f64 = query
            .terms
            .iter()
            .filter(|(t, _)| headings[i].contains(*t))
            .map(|(t, weight)| {
                let n = headings.iter().filter(|h| h.contains(t)).count() as f64;
                HEADING * weight * (1.0 + (with_heading - n + 0.5) / (n + 0.5)).ln()
            })
            .sum();
        let day = day_of(c.timestamp).unwrap_or(today);
        let age = (today - day).num_days().max(0) as f64;
        let mut factor = 1.0 + RECENCY * (-age / RECENCY_DAYS).exp();
        if query.month == Some(month_start(day)) {
            factor *= MONTH;
        }
        for (j, score) in own.iter().enumerate() {
            let around = |k: Option<usize>| k.and_then(|k| own.get(k)).copied().unwrap_or(0.0);
            let nearby = around(j.checked_sub(1)) + around(Some(j + 1));
            let score = if overview {
                let summary = f64::from(u8::from(c.passages[j].start_ms.is_none()));
                10.0 * summary + score + 1.0 / (1.0 + j as f64)
            } else {
                score + NEIGHBOUR * nearby + heading
            };
            if score > 0.0 {
                scored.push(Scored {
                    conversation: i,
                    passage: j,
                    score: score * factor,
                });
            }
        }
    }
    scored.sort_by(|a, b| b.score.total_cmp(&a.score));
    let best = scored.first().map_or(0.0, |s| s.score);
    if !overview {
        scored.retain(|s| s.score >= CUTOFF * best);
    }

    // At first no conversation takes more than half, so that one long meeting
    // doesn't hide the others; what is left over goes to the next best.
    let mut chosen: BTreeSet<(usize, usize)> = BTreeSet::new();
    let mut left = budget;
    for share in [budget / 2, budget] {
        let mut used: HashMap<usize, usize> = HashMap::new();
        for s in &scored {
            let key = (s.conversation, s.passage);
            let size = conversations[key.0].passages[key.1].text.chars().count();
            let used = used.entry(key.0).or_default();
            if chosen.contains(&key) {
                *used += size;
            } else if size <= left && *used + size <= share {
                chosen.insert(key);
                *used += size;
                left -= size;
            }
        }
    }

    let found: HashSet<&String> = chosen
        .iter()
        .flat_map(|&(i, j)| counts[i][j].0.keys().chain(&headings[i]))
        .collect();
    let missing = query
        .asked
        .iter()
        .filter(|(term, _)| !found.contains(term))
        .map(|(_, word)| word.clone())
        .collect();
    let hits = chosen
        .iter()
        .map(|&(i, j)| {
            let p = &conversations[i].passages[j];
            Hit {
                conversation: i,
                start_ms: p.start_ms,
                text: p.text.clone(),
            }
        })
        .collect();
    Recall {
        hits,
        scope: query.scope,
        missing,
        conversations,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn today() -> NaiveDate {
        // A Wednesday.
        NaiveDate::from_ymd_opt(2026, 12, 23).unwrap()
    }

    /// A conversation `ago` days before `today`, one line per passage.
    fn talk(entry_id: i64, ago: i64, title: &str, people: &[&str], lines: &[&str]) -> Conversation {
        let day = (today() - Duration::days(ago))
            .and_hms_opt(12, 0, 0)
            .unwrap();
        Conversation {
            entry_id,
            timestamp: Local.from_local_datetime(&day).unwrap().timestamp(),
            source_name: (!title.is_empty()).then(|| title.to_string()),
            people: people.iter().map(|p| p.to_string()).collect(),
            tags: Vec::new(),
            words: lines.iter().map(|l| l.split_whitespace().count()).sum(),
            passages: lines
                .iter()
                .enumerate()
                .map(|(i, l)| Passage {
                    start_ms: Some(i as i64 * 1000),
                    text: l.to_string(),
                })
                .collect(),
        }
    }

    fn sample() -> Vec<Conversation> {
        vec![
            talk(
                1,
                40,
                "Reunião de obra",
                &["Paulo"],
                &[
                    "Paulo: o telhado fica pronto em março",
                    "Paulo: falta o contrato da luz",
                ],
            ),
            talk(
                2,
                8,
                "Conversa comercial",
                &["Marina"],
                &[
                    "Marina: bom dia, tudo bem com você?",
                    "Marina: fechamos o contrato em doze meses",
                    "Pessoa 2: com multa de dez por cento",
                    "Marina: e o almoço de sexta?",
                ],
            ),
            talk(3, 1, "", &[], &["comprar café e papel para a impressora"]),
        ]
    }

    fn ask(question: &str) -> (Vec<(i64, String)>, Recall) {
        let r = search(sample(), question, &[], 5_000, today());
        let hits = r
            .hits
            .iter()
            .map(|h| (r.conversations[h.conversation].entry_id, h.text.clone()))
            .collect();
        (hits, r)
    }

    #[test]
    fn the_person_and_the_subject_pick_the_conversation() {
        let r = search(
            sample(),
            "O que combinamos com a Marina sobre o contrato?",
            &[],
            45,
            today(),
        );
        assert_eq!(r.hits[0].text, "Marina: fechamos o contrato em doze meses");
        let (hits, r) = ask("O que combinamos com a Marina sobre o contrato?");
        assert!(r.missing.is_empty());
        // What was said right after comes along.
        assert!(hits.iter().any(|(_, t)| t.contains("multa")), "{hits:?}");
    }

    #[test]
    fn words_match_in_other_forms_and_without_accents() {
        for (a, b) in [
            ("combinamos", "combinado"),
            ("reuniões", "reuniao"),
            ("contratos", "contrato"),
            ("decisões", "decisão"),
        ] {
            assert_eq!(stems(a), stems(b), "{a} {b}");
        }
        assert_ne!(stems("contrato"), stems("contato"));
    }

    #[test]
    fn days_limit_the_search() {
        let (hits, r) = ask("O que falei ontem?");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].0, 3);
        assert_eq!(r.scope.days, Some((today() - Duration::days(1), today())));
        // Nothing about it yesterday: nothing is made up from other days.
        assert!(ask("O que falei ontem do contrato?").0.is_empty());
        // The day a task is due is not the day of the conversation.
        assert_eq!(ask("O que ficou para hoje?").1.scope, Scope::default());
    }

    #[test]
    fn past_days_are_read_from_words() {
        let days = |q: &str| {
            read_question(q, today()).scope.days.map(|(a, b)| {
                (
                    a.to_string()[5..].to_string(),
                    b.to_string()[5..].to_string(),
                )
            })
        };
        let span = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
        assert_eq!(days("decisões da semana passada"), span("12-14", "12-21"));
        assert_eq!(days("o que houve nesta semana"), span("12-21", "12-24"));
        assert_eq!(days("mês passado"), span("11-01", "12-01"));
        assert_eq!(days("nos últimos 10 dias"), span("12-13", "12-24"));
        assert_eq!(days("last 2 weeks"), span("12-09", "12-24"));
        assert_eq!(days("a última versão"), None);
    }

    #[test]
    fn the_last_meeting_is_the_last_with_that_person() {
        let (hits, r) = ask("O que foi decidido na última reunião com o Paulo?");
        assert!(r.scope.last);
        assert_eq!(hits.len(), 2);
        assert!(hits.iter().all(|(id, _)| *id == 1), "{hits:?}");
    }

    #[test]
    fn a_dictated_question_does_not_find_itself() {
        let question = "Qual é o prazo do contrato com a Marina?";
        let mut all = sample();
        all.push(talk(
            9,
            0,
            "",
            &[],
            &["qual é o prazo do contrato com a Marina"],
        ));
        let r = search(all, question, &[], 5_000, today());
        assert!(r.conversations.iter().all(|c| c.entry_id != 9));
    }

    #[test]
    fn other_words_help_when_the_question_has_none_that_match() {
        let (hits, r) = ask("E a cobertura?");
        assert!(hits.is_empty() && r.missing == ["cobertura"]);
        let r = search(
            sample(),
            "E a cobertura?",
            &["telhado".into()],
            5_000,
            today(),
        );
        assert!(r.hits[0].text.contains("telhado"));
    }

    #[test]
    fn a_long_meeting_does_not_hide_the_others() {
        let long = vec!["o contrato foi assunto de novo aqui"; 50];
        let all = vec![
            talk(1, 9, "", &[], &long),
            talk(
                2,
                3,
                "",
                &[],
                &["o contrato vence em maio, disse o advogado"],
            ),
        ];
        let r = search(all, "contrato", &[], 300, today());
        let ids: HashSet<i64> = r
            .hits
            .iter()
            .map(|h| r.conversations[h.conversation].entry_id)
            .collect();
        assert_eq!(ids.len(), 2);
        let size: usize = r.hits.iter().map(|h| h.text.chars().count()).sum();
        assert!(size <= 300);
    }

    #[test]
    fn reads_voices_times_and_summaries_from_the_database() {
        let dir = tempfile::tempdir().unwrap();
        let conn = super::super::db::open(&dir.path().join("r.db")).unwrap();
        let monologue = "Uma frase com seis palavras aqui. ".repeat(60);
        conn.execute_batch(&format!(
            "INSERT INTO dashboard_events (entry_id, timestamp, kind, words, chars, text, duration_ms)
             VALUES (1, 100, 'file', 4, 9, 'oi tudo bem sim', 9000),
                    (2, 200, 'dictation', 360, 9, '{monologue}', 60000);
             INSERT INTO dashboard_events
                (entry_id, timestamp, kind, words, chars, text, deleted_at)
             VALUES (3, 300, 'dictation', 1, 1, 'apagada', 5);
             INSERT INTO speaker_segments VALUES (1, 0, 0, 1000, 0, 'oi'), (1, 1, 4000, 9000, 1, 'sim');
             INSERT INTO speaker_names (entry_id, speaker, name) VALUES (1, 0, 'Ana');"
        ))
        .unwrap();
        let all = load(&conn).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].people, ["Ana"]);
        assert_eq!(all[0].passages[0].text, "Ana: oi\nPessoa 2: sim");
        let times: Vec<i64> = all[1].passages.iter().filter_map(|p| p.start_ms).collect();
        assert!(times.len() > 2);
        assert_eq!(times[0], 0);
        assert!(times.windows(2).all(|w| w[0] < w[1]) && times.iter().all(|t| *t < 60_000));
        let words = all[1]
            .passages
            .iter()
            .map(|p| p.text.split_whitespace().count());
        assert_eq!(words.sum::<usize>(), 360);
    }
}
