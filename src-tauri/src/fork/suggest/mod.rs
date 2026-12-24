//! Suggestions the user accepts or refuses: names for voices, owners for
//! tasks, and custom words to add or remove.
//!
//! They come from rules over what was already transcribed, not from a language
//! model: they're free, work offline, and each one can show the sentence it
//! came from. They are worked out each time they're asked for, so nothing goes
//! stale; only what the user refused is saved. Nothing changes by itself:
//! accepting goes through the same commands as doing it by hand.

mod owners;
mod speech;
mod voices;
mod words;

use anyhow::Result;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::{HashMap, HashSet};
use tauri::AppHandle;

use super::db::{self, open};
use super::{tasks, voices as memory};
use speech::{People, Sentence};

/// Words are looked for in what was said in this many days.
const WORDS_DAYS: i64 = 180;

/// What a suggestion is based on.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum SuggestionReason {
    /// They said their name.
    Introduced,
    /// Someone called them by it.
    Called,
    /// The voice is like one the user named.
    SoundsLike,
    /// They said they'd do it.
    Offered,
    /// Someone asked them to do it.
    Asked,
    /// Someone said they would do it.
    Named,
    /// Also written in other ways.
    Spelled,
    /// The same as another custom word.
    Repeated,
    /// Never said since it was added.
    Unused,
}

/// A name for a voice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct VoiceSuggestion {
    /// Identifies it when refused.
    pub key: String,
    pub entry_id: i64,
    pub speaker: i32,
    pub name: String,
    pub reason: SuggestionReason,
    /// What was said, and when in the recording.
    pub quote: Option<String>,
    pub start_ms: Option<i64>,
    pub timestamp: i64,
    pub source_name: Option<String>,
}

/// An owner for a task.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct OwnerSuggestion {
    pub key: String,
    pub owner: String,
    pub reason: SuggestionReason,
    pub quote: String,
    pub start_ms: Option<i64>,
    /// The task as it is now.
    pub task: tasks::MeetingItem,
}

/// A custom word to add or remove.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct WordSuggestion {
    pub key: String,
    pub word: String,
    /// Remove it, rather than add it.
    pub remove: bool,
    pub reason: SuggestionReason,
    /// The other spellings, or the custom word it repeats.
    pub others: Vec<String>,
    /// How many times the other spellings were written.
    pub times: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, Type)]
pub struct Suggestions {
    /// The newest conversation first.
    pub voices: Vec<VoiceSuggestion>,
    pub owners: Vec<OwnerSuggestion>,
    pub words: Vec<WordSuggestion>,
}

struct Entry {
    id: i64,
    timestamp: i64,
    source_name: Option<String>,
    text: String,
    /// When its voices were separated, if they were.
    separated_at: Option<i64>,
}

/// Every conversation with text, newest first.
fn entries(conn: &Connection) -> Result<Vec<Entry>> {
    Ok(conn
        .prepare(&format!(
            "SELECT e.entry_id, e.timestamp, e.source_name, e.text, r.created_at
             FROM dashboard_events e LEFT JOIN speaker_runs r
               ON r.entry_id = e.entry_id AND r.entry_id NOT IN ({})
             WHERE e.deleted_at IS NULL AND e.text IS NOT NULL
             ORDER BY e.timestamp DESC, e.entry_id DESC",
            db::LOST_SEPARATIONS
        ))?
        .query_map([], |r| {
            Ok(Entry {
                id: r.get(0)?,
                timestamp: r.get(1)?,
                source_name: r.get(2)?,
                text: r.get(3)?,
                separated_at: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

fn sentences(conn: &Connection, entry: &Entry) -> Result<Vec<Sentence>> {
    if entry.separated_at.is_none() {
        return Ok(speech::written(&entry.text));
    }
    let lines = conn
        .prepare_cached(
            "SELECT start_ms, end_ms, speaker, text FROM speaker_segments
             WHERE entry_id = ?1 ORDER BY idx",
        )?
        .query_map([entry.id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(speech::spoken(&lines))
}

/// Names given to voices, by conversation.
fn given_names(conn: &Connection) -> Result<HashMap<i64, HashMap<i64, String>>> {
    let mut names: HashMap<i64, HashMap<i64, String>> = HashMap::new();
    let mut stmt = conn.prepare("SELECT entry_id, speaker, name FROM speaker_names")?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        names
            .entry(r.get(0)?)
            .or_default()
            .insert(r.get(1)?, r.get(2)?);
    }
    Ok(names)
}

/// The print of each voice of a conversation.
type Prints = Vec<(i64, Vec<f32>)>;

/// Voice prints, by conversation.
fn prints(conn: &Connection) -> Result<HashMap<i64, Prints>> {
    let mut prints: HashMap<i64, Prints> = HashMap::new();
    let mut stmt = conn.prepare("SELECT entry_id, speaker, embedding FROM speaker_embeddings")?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let blob: Vec<u8> = r.get(2)?;
        prints
            .entry(r.get(0)?)
            .or_default()
            .push((r.get(1)?, memory::from_blob(&blob)));
    }
    Ok(prints)
}

/// Separating again numbers the voices afresh, so what was refused before
/// doesn't count.
fn voice_key(separated_at: i64, speaker: i64, name: &str) -> String {
    format!("voice/{separated_at}/{speaker}/{name}")
}

/// Notes when each custom word was first seen in the list: Handy doesn't.
fn dates_of(conn: &Connection, custom: &[String], now: i64) -> Result<HashMap<String, i64>> {
    let mut dates = conn
        .prepare("SELECT word, seen_at FROM custom_word_dates")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<HashMap<String, i64>>>()?;
    let listed: HashSet<&String> = custom.iter().collect();
    for word in dates.keys().filter(|w| !listed.contains(w)) {
        conn.execute("DELETE FROM custom_word_dates WHERE word = ?1", [word])?;
    }
    dates.retain(|word, _| listed.contains(word));
    for word in custom {
        if !dates.contains_key(word) {
            conn.execute(
                "INSERT INTO custom_word_dates (word, seen_at) VALUES (?1, ?2)",
                params![word, now],
            )?;
            dates.insert(word.clone(), now);
        }
    }
    Ok(dates)
}

fn suggest_words(
    conn: &Connection,
    entries: &[Entry],
    typed: &[String],
    custom: &[String],
    now: i64,
) -> Result<Vec<WordSuggestion>> {
    let texts: Vec<(i64, String)> = entries
        .iter()
        .filter(|e| e.timestamp >= now - WORDS_DAYS * 86_400)
        .map(|e| (e.timestamp, e.text.clone()))
        .collect();
    let only_texts: Vec<String> = texts.iter().map(|(_, text)| text.clone()).collect();
    let mut out: Vec<WordSuggestion> = words::to_add(&only_texts, typed, custom)
        .into_iter()
        .map(|a| WordSuggestion {
            key: format!("add/{}", a.word.to_lowercase()),
            word: a.word,
            remove: false,
            reason: SuggestionReason::Spelled,
            others: a.spellings,
            times: a.times as i32,
        })
        .collect();
    let since = dates_of(conn, custom, now)?;
    out.extend(
        words::to_remove(custom, &texts, &since, now)
            .into_iter()
            .map(|(word, why)| {
                let (reason, others) = match why {
                    words::Unneeded::Repeats(other) => {
                        (SuggestionReason::Repeated, vec![other.to_string()])
                    }
                    words::Unneeded::Unused => (SuggestionReason::Unused, Vec::new()),
                };
                WordSuggestion {
                    key: format!("remove/{word}"),
                    word: word.to_string(),
                    remove: true,
                    reason,
                    others,
                    times: 0,
                }
            }),
    );
    Ok(out)
}

fn suggest(conn: &Connection, custom: &[String], now: i64) -> Result<Suggestions> {
    let entries = entries(conn)?;
    let given = given_names(conn)?;
    let mut prints = prints(conn)?;
    let remembered = memory::known(conn)?;
    let mut people_known: Vec<String> = given.values().flat_map(|n| n.values().cloned()).collect();
    people_known.sort();
    people_known.dedup();

    let mut open_tasks: HashMap<i64, Vec<tasks::MeetingItem>> = HashMap::new();
    for item in tasks::list(conn)? {
        if item.kind == "task" && item.owner.is_none() && item.done_at.is_none() {
            open_tasks.entry(item.entry_id).or_default().push(item);
        }
    }

    let mut out = Suggestions::default();
    let nobody = HashMap::new();
    for entry in &entries {
        let named = given.get(&entry.id).unwrap_or(&nobody);
        let tasks = open_tasks.remove(&entry.id).unwrap_or_default();
        if entry.separated_at.is_none() && tasks.is_empty() {
            continue;
        }
        let sentences = sentences(conn, entry)?;
        let people = People::new(&sentences, &people_known);
        if let Some(separated_at) = entry.separated_at {
            let alike =
                voices::sounds_like(&prints.remove(&entry.id).unwrap_or_default(), &remembered);
            for guess in voices::guess(&sentences, &people, named, &alike) {
                out.voices.push(VoiceSuggestion {
                    key: voice_key(separated_at, guess.speaker, &guess.name),
                    entry_id: entry.id,
                    speaker: guess.speaker as i32,
                    name: guess.name,
                    reason: match guess.why {
                        voices::Why::Introduced => SuggestionReason::Introduced,
                        voices::Why::Called => SuggestionReason::Called,
                        voices::Why::SoundsLike => SuggestionReason::SoundsLike,
                    },
                    quote: guess.quote,
                    start_ms: guess.start_ms,
                    timestamp: entry.timestamp,
                    source_name: entry.source_name.clone(),
                });
            }
        }
        if !tasks.is_empty() {
            let conversation = owners::Conversation::new(&sentences, &people, named);
            for task in tasks {
                let Some(guess) = conversation.owner_of(&task.text) else {
                    continue;
                };
                out.owners.push(OwnerSuggestion {
                    key: format!("owner/{}/{}", task.key, guess.owner),
                    owner: guess.owner,
                    reason: match guess.why {
                        owners::Why::Offered => SuggestionReason::Offered,
                        owners::Why::Asked => SuggestionReason::Asked,
                        owners::Why::Named => SuggestionReason::Named,
                    },
                    quote: guess.quote,
                    start_ms: guess.start_ms,
                    task,
                });
            }
        }
    }

    // What the user typed: people and tags.
    let mut typed = conn
        .prepare("SELECT name FROM tags")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<String>>>()?;
    typed.extend(people_known);
    out.words = suggest_words(conn, &entries, &typed, custom, now)?;

    let refused = conn
        .prepare("SELECT entry_id, key FROM refused_suggestions")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<HashSet<(i64, String)>>>()?;
    let wanted = |entry_id: i64, key: &str| !refused.contains(&(entry_id, key.to_string()));
    out.voices.retain(|s| wanted(s.entry_id, &s.key));
    out.owners.retain(|s| wanted(s.task.entry_id, &s.key));
    out.words.retain(|s| wanted(0, &s.key));
    Ok(out)
}

fn answer(conn: &Connection, entry_id: i64, key: &str, refused: bool) -> Result<()> {
    if refused {
        conn.execute(
            "INSERT OR IGNORE INTO refused_suggestions (entry_id, key) VALUES (?1, ?2)",
            params![entry_id, key],
        )?;
    } else {
        conn.execute(
            "DELETE FROM refused_suggestions WHERE entry_id = ?1 AND key = ?2",
            params![entry_id, key],
        )?;
    }
    Ok(())
}

/// The user took a voice's name off: don't suggest that name for it again.
/// Call it before the name is deleted.
pub(super) fn name_taken_off(conn: &Connection, entry_id: i64, speaker: i32) -> Result<()> {
    let row: Vec<(i64, String)> = conn
        .prepare(
            "SELECT r.created_at, n.name FROM speaker_names n
             JOIN speaker_runs r ON r.entry_id = n.entry_id
             WHERE n.entry_id = ?1 AND n.speaker = ?2",
        )?
        .query_map(params![entry_id, speaker], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (separated_at, name) in row {
        let key = voice_key(separated_at, i64::from(speaker), &name);
        answer(conn, entry_id, &key, true)?;
    }
    Ok(())
}

/// Names for voices, owners for tasks and custom words to suggest now.
#[tauri::command]
#[specta::specta]
pub async fn fork_suggestions(app: AppHandle) -> Result<Suggestions, String> {
    let custom = crate::settings::get_settings(&app).custom_words;
    // It reads every conversation.
    tauri::async_runtime::spawn_blocking(move || {
        let now = chrono::Utc::now().timestamp();
        db::path(&app)
            .and_then(|p| open(&p))
            .and_then(|conn| suggest(&conn, &custom, now))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Refuse a suggestion, or take the refusal back. `entry_id` is 0 for words.
#[tauri::command]
#[specta::specta]
pub fn fork_refuse_suggestion(
    app: AppHandle,
    entry_id: i64,
    key: String,
    refused: bool,
) -> Result<(), String> {
    db::path(&app)
        .and_then(|p| open(&p))
        .and_then(|conn| answer(&conn, entry_id, &key, refused))
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    /// A call between two voices, and its summary with a task.
    fn database() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = open(&dir.path().join("t.db")).unwrap();
        let lines = [
            (0, "Aqui é a Marina. Você envia o contrato para o cliente?"),
            (1, "Pode deixar."),
            (0, "Obrigada, Bruno."),
        ];
        let text = lines.map(|l| l.1).join(" ");
        conn.execute(
            "INSERT INTO dashboard_events (entry_id, timestamp, kind, words, chars, text)
             VALUES (1, ?1, 'file', 3, 9, ?2)",
            params![NOW - 1000, text],
        )
        .unwrap();
        conn.execute("INSERT INTO speaker_runs VALUES (1, 10, 2, 3000)", [])
            .unwrap();
        for (i, (speaker, line)) in lines.iter().enumerate() {
            conn.execute(
                "INSERT INTO speaker_segments VALUES (1, ?1, ?2, ?3, ?4, ?5)",
                params![
                    i as i64,
                    i as i64 * 1000,
                    i as i64 * 1000 + 900,
                    speaker,
                    line
                ],
            )
            .unwrap();
        }
        let report = r#"{"summary":"","topics":[],"decisions":[],
            "tasks":["Enviar o contrato para o cliente"]}"#;
        conn.execute(
            "INSERT INTO summaries VALUES ('entry:1', 0, 0, ?1, 'h', 20, 'x', NULL)",
            [report],
        )
        .unwrap();
        (dir, conn)
    }

    fn name(conn: &Connection, speaker: i32, name: &str) {
        conn.execute(
            "INSERT INTO speaker_names (entry_id, speaker, name) VALUES (1, ?1, ?2)",
            params![speaker, name],
        )
        .unwrap();
    }

    #[test]
    fn naming_the_voices_leads_to_the_owner() {
        let (_dir, conn) = database();
        let first = suggest(&conn, &[], NOW).unwrap();
        let names: Vec<_> = first
            .voices
            .iter()
            .map(|v| (v.speaker, v.name.as_str(), v.reason))
            .collect();
        assert_eq!(
            names,
            [
                (0, "Marina", SuggestionReason::Introduced),
                (1, "Bruno", SuggestionReason::Called),
            ]
        );
        assert_eq!(first.voices[1].start_ms, Some(2000));
        // The one who took the task has no name yet.
        assert_eq!(first.owners, []);

        name(&conn, 1, "Bruno Lima");
        let then = suggest(&conn, &[], NOW).unwrap();
        assert_eq!(then.voices.len(), 1);
        assert_eq!(then.owners.len(), 1);
        assert_eq!(then.owners[0].owner, "Bruno Lima");
        assert_eq!(then.owners[0].quote, "Pode deixar.");
    }

    #[test]
    fn a_refused_suggestion_stays_away_until_taken_back() {
        let (_dir, conn) = database();
        let key = suggest(&conn, &[], NOW).unwrap().voices[0].key.clone();
        answer(&conn, 1, &key, true).unwrap();
        answer(&conn, 1, &key, true).unwrap();
        assert_eq!(suggest(&conn, &[], NOW).unwrap().voices.len(), 1);
        answer(&conn, 1, &key, false).unwrap();
        assert_eq!(suggest(&conn, &[], NOW).unwrap().voices.len(), 2);

        // Taking a name off is refusing it.
        name(&conn, 0, "Marina");
        name_taken_off(&conn, 1, 0).unwrap();
        conn.execute("DELETE FROM speaker_names", []).unwrap();
        assert_eq!(suggest(&conn, &[], NOW).unwrap().voices.len(), 1);

        // Nothing that was said is left once the conversation is deleted.
        crate::fork::dashboard::forget_text(&conn, 1).unwrap();
        let left: i64 = conn
            .query_row("SELECT COUNT(*) FROM refused_suggestions", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0);
        assert_eq!(suggest(&conn, &[], NOW).unwrap(), Suggestions::default());
    }

    #[test]
    fn unused_words_wait_for_enough_days_from_when_they_were_first_seen() {
        let (_dir, conn) = database();
        let custom = ["Zylker".to_string()];
        assert_eq!(suggest(&conn, &custom, NOW).unwrap().words, []);
        let later = NOW + words::UNUSED_DAYS * 86_400;
        for i in 0..25 {
            conn.execute(
                "INSERT INTO dashboard_events (entry_id, timestamp, kind, words, chars, text)
                 VALUES (?1, ?2, 'dictation', 3, 9, 'nada de novo')",
                params![100 + i, NOW + i],
            )
            .unwrap();
        }
        let found = suggest(&conn, &custom, later).unwrap().words;
        assert_eq!(found.len(), 1);
        assert!(found[0].remove && found[0].reason == SuggestionReason::Unused);
        // Taken out and put back: it counts from then on.
        assert_eq!(suggest(&conn, &[], later).unwrap().words, []);
        assert_eq!(suggest(&conn, &custom, later).unwrap().words, []);
    }
}
