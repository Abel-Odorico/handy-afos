//! The tasks and decisions of every summarized conversation in one list.
//!
//! The list is read from the summaries each time, so nothing has to be copied
//! or kept in step, and synced computers can't double anything. Only what the
//! user changed (done, who, when, the wording, taken off the list) is saved,
//! in `meeting_items`, and from then on that row is what counts.
//!
//! Summarizing a conversation again words the same task differently, so a
//! changed item stands in for the one in the new summary that resembles it.
//! If none does, it stays on the list by itself: the user's work is never lost.

use anyhow::{Context, Result};
use chrono::{Local, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::{HashMap, HashSet};
use tauri::AppHandle;

use super::db::{self, open};
use super::due;
use super::summaries::{self, Report};

/// How much two wordings must share to be the same item, from 0 to 1.
pub(super) const SAME: f64 = 0.65;
/// Endings change ("envia", "enviar"), so words are compared by their start.
const STEM: usize = 5;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct MeetingItem {
    pub entry_id: i64,
    /// Its name within the conversation.
    pub key: String,
    /// `"task"` or `"decision"`.
    pub kind: String,
    pub text: String,
    pub owner: Option<String>,
    /// `YYYY-MM-DD`.
    pub due: Option<String>,
    /// Unix seconds.
    pub done_at: Option<i64>,
    /// When the conversation was, in Unix seconds.
    pub timestamp: i64,
    /// The file it was transcribed from; `None` for a dictation.
    pub source_name: Option<String>,
}

/// An item as the user left it.
#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct ItemEdit {
    pub text: String,
    pub owner: Option<String>,
    pub due: Option<String>,
    pub done: bool,
    /// Taken off the list.
    pub hidden: bool,
}

/// An item straight from a summary.
struct Found {
    key: String,
    kind: &'static str,
    source: String,
    owner: Option<String>,
    due: Option<String>,
}

/// A row of `meeting_items`.
struct Changed {
    key: String,
    kind: String,
    source: String,
    text: String,
    owner: Option<String>,
    due: Option<String>,
    done_at: Option<i64>,
    hidden: bool,
}

/// The names given to voices.
#[derive(Default)]
struct Names {
    /// By conversation: voice, name, and when the voices were separated.
    by_entry: HashMap<i64, Vec<(i64, String, i64)>>,
    all: Vec<String>,
}

fn names(conn: &Connection) -> Result<Names> {
    let mut names = Names::default();
    let mut stmt = conn.prepare(
        "SELECT n.entry_id, n.speaker, n.name, r.created_at FROM speaker_names n
         JOIN speaker_runs r ON r.entry_id = n.entry_id",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let name: String = r.get(2)?;
        names.all.push(name.clone());
        names
            .by_entry
            .entry(r.get(0)?)
            .or_default()
            .push((r.get(1)?, name, r.get(3)?));
    }
    names.all.sort();
    names.all.dedup();
    // "Ana Maria" before "Ana".
    names
        .all
        .sort_by_key(|n| std::cmp::Reverse(n.chars().count()));
    Ok(names)
}

/// The number in "Pessoa 2", as summaries call a voice without a name.
fn voice_number(owner: &str) -> Option<i64> {
    match due::words(owner).as_slice() {
        [word, n] if matches!(word.as_str(), "pessoa" | "person" | "speaker") => n.parse().ok(),
        _ => None,
    }
}

impl Names {
    /// The owner as the rest of the app calls them.
    fn known_as(&self, owner: &str, entry_id: i64, written_at: i64) -> String {
        let here = self
            .by_entry
            .get(&entry_id)
            .map(Vec::as_slice)
            .unwrap_or_default();
        if let Some(n) = voice_number(owner) {
            // Voices separated after the summary have other numbers.
            return here
                .iter()
                .find(|(voice, _, at)| voice + 1 == n && *at <= written_at)
                .map_or_else(|| owner.to_string(), |(_, name, _)| name.clone());
        }
        let said = due::words(owner);
        if let Some(name) = self.all.iter().find(|n| due::words(n) == said) {
            return name.clone();
        }
        // "Ana" is "Ana Souza" if she is the only Ana there.
        let mut longer = here
            .iter()
            .filter(|(_, name, _)| !said.is_empty() && due::words(name).starts_with(&said));
        match (longer.next(), longer.next()) {
            (Some((_, name, _)), None) => name.clone(),
            _ => owner.to_string(),
        }
    }

    /// Whom a sentence starts with: "Ana envia a arte". `text` is what was
    /// said, to tell the names that were only mentioned from other words.
    fn at_start(&self, sentence: &str, entry_id: i64, text: &str) -> Option<String> {
        let said = due::words(sentence);
        let first: Vec<&str> = sentence
            .split_whitespace()
            .take(2)
            .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
            .collect();
        if let [_, _] = first[..] {
            let voice = first.join(" ");
            if voice_number(&voice).is_some() {
                return Some(voice);
            }
        }
        let known = self.all.iter().find(|n| {
            let name = due::words(n);
            !name.is_empty() && said.len() > name.len() && said.starts_with(&name)
        });
        if known.is_some() {
            return known.cloned();
        }
        // "Ana" when a voice here is "Ana Souza".
        let first_name = |name: &str| {
            let name = due::words(name);
            self.by_entry.get(&entry_id).is_some_and(|here| {
                here.iter()
                    .any(|(_, n, _)| due::words(n).starts_with(&name))
            })
        };
        match first[..] {
            [name, _] if !name.is_empty() && (first_name(name) || is_name_in(name, text)) => {
                Some(name.to_string())
            }
            _ => None,
        }
    }
}

/// Whether `word` is always written as a name in `text`: with a capital in
/// the middle of a sentence, and never without one.
fn is_name_in(word: &str, text: &str) -> bool {
    let lower = word.to_lowercase();
    if word.chars().count() < 3 || lower == word {
        return false;
    }
    let mut named = false;
    let mut inside = false;
    for token in text.split_whitespace() {
        let bare = token.trim_matches(|c: char| !c.is_alphanumeric());
        if bare == lower {
            return false;
        }
        named |= inside && bare == word;
        // After a full stop, or a voice's name, any word has a capital.
        inside = !token.ends_with(['.', '!', '?', ':', '…']);
    }
    named
}

fn found_in(
    report: &Report,
    entry_id: i64,
    day: NaiveDate,
    written_at: i64,
    text: &str,
    names: &Names,
) -> Vec<Found> {
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |kind: &'static str, source: &str, owner: Option<String>, due: Option<String>| {
        let key = summaries::hash(&format!("{kind}|{source}"));
        if !source.trim().is_empty() && seen.insert(key.clone()) {
            found.push(Found {
                key,
                kind,
                source: source.to_string(),
                owner,
                due,
            });
        }
    };
    for task in &report.tasks {
        let owner = names
            .at_start(task, entry_id, text)
            .map(|o| names.known_as(&o, entry_id, written_at));
        let due = due::find(task, day).map(|d| d.to_string());
        add("task", task, owner, due);
    }
    for decision in &report.decisions {
        add("decision", decision, None, None);
    }
    found
}

/// How much two sentences share, from 0 to 1.
pub(super) fn likeness(a: &str, b: &str) -> f64 {
    let stems = |s: &str| -> HashSet<String> {
        due::words(s)
            .into_iter()
            .map(|w| w.chars().take(STEM).collect())
            .collect()
    };
    let (a, b) = (stems(a), stems(b));
    let total = a.len() + b.len();
    if total == 0 {
        return 0.0;
    }
    2.0 * a.intersection(&b).count() as f64 / total as f64
}

/// Which changed item stands in for which found one: from the index in
/// `found` to the one in `changed`.
fn replaced(found: &[Found], changed: &[Changed]) -> HashMap<usize, usize> {
    let mut stand_in = HashMap::new();
    let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
    for (j, c) in changed.iter().enumerate() {
        for (i, f) in found.iter().enumerate() {
            let score = if f.key == c.key {
                // Above any likeness, so the item itself always comes first.
                2.0
            } else if f.kind == c.kind {
                likeness(&f.source, &c.source)
            } else {
                0.0
            };
            if score >= SAME {
                pairs.push((score, i, j));
            }
        }
    }
    // The closest first, each used once.
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut used = HashSet::new();
    for (_, i, j) in pairs {
        if !stand_in.contains_key(&i) && used.insert(j) {
            stand_in.insert(i, j);
        }
    }
    stand_in
}

fn changed_items(conn: &Connection) -> Result<HashMap<i64, Vec<Changed>>> {
    let mut by_entry: HashMap<i64, Vec<Changed>> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT entry_id, key, kind, source, text, owner, due, done_at, hidden
         FROM meeting_items ORDER BY entry_id, key",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        by_entry.entry(r.get(0)?).or_default().push(Changed {
            key: r.get(1)?,
            kind: r.get(2)?,
            source: r.get(3)?,
            text: r.get(4)?,
            owner: r.get(5)?,
            due: r.get(6)?,
            done_at: r.get(7)?,
            hidden: r.get(8)?,
        });
    }
    Ok(by_entry)
}

struct Conversation {
    entry_id: i64,
    timestamp: i64,
    source_name: Option<String>,
    /// Its summary's items.
    found: Vec<Found>,
}

/// Every conversation with a summary or changed items, newest first.
fn conversations(conn: &Connection, names: &Names) -> Result<Vec<Conversation>> {
    let rows = conn
        .prepare(
            "SELECT e.entry_id, e.timestamp, e.source_name, s.report, s.created_at, e.text
             FROM dashboard_events e LEFT JOIN summaries s ON s.key = 'entry:' || e.entry_id
             WHERE e.deleted_at IS NULL AND (s.key IS NOT NULL
                OR e.entry_id IN (SELECT entry_id FROM meeting_items))
             ORDER BY e.timestamp DESC, e.entry_id DESC",
        )?
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<i64>>(4)?,
                r.get::<_, Option<String>>(5)?.unwrap_or_default(),
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(
            |(entry_id, timestamp, source_name, report, written_at, text)| {
                let day = chrono::DateTime::from_timestamp(timestamp, 0)
                    .context("conversation without a date")?
                    .with_timezone(&Local)
                    .date_naive();
                let report: Report = match report {
                    Some(json) => serde_json::from_str(&json)?,
                    None => Report::default(),
                };
                Ok(Conversation {
                    entry_id,
                    timestamp,
                    source_name,
                    found: found_in(
                        &report,
                        entry_id,
                        day,
                        written_at.unwrap_or(0),
                        &text,
                        names,
                    ),
                })
            },
        )
        .collect()
}

pub(super) fn list(conn: &Connection) -> Result<Vec<MeetingItem>> {
    let names = names(conn)?;
    let mut changed = changed_items(conn)?;
    let mut items = Vec::new();
    for c in conversations(conn, &names)? {
        let changed = changed.remove(&c.entry_id).unwrap_or_default();
        let mut stand_in = replaced(&c.found, &changed);
        let mut changed: Vec<Option<Changed>> = changed.into_iter().map(Some).collect();
        // A changed item keeps its place in the list.
        let mut in_order = Vec::new();
        for (i, f) in c.found.into_iter().enumerate() {
            match stand_in.remove(&i).and_then(|j| changed[j].take()) {
                Some(x) => in_order.push(x),
                None => {
                    in_order.push(Changed {
                        key: f.key,
                        kind: f.kind.to_string(),
                        text: f.source.clone(),
                        source: f.source,
                        owner: f.owner,
                        due: f.due,
                        done_at: None,
                        hidden: false,
                    });
                }
            }
        }
        in_order.extend(changed.into_iter().flatten());
        for x in in_order.into_iter().filter(|x| !x.hidden) {
            items.push(MeetingItem {
                entry_id: c.entry_id,
                key: x.key,
                kind: x.kind,
                text: x.text,
                owner: x.owner,
                due: x.due,
                done_at: x.done_at,
                timestamp: c.timestamp,
                source_name: c.source_name.clone(),
            });
        }
    }
    Ok(items)
}

fn save(conn: &Connection, entry_id: i64, key: &str, edit: &ItemEdit, now_ms: i64) -> Result<()> {
    let known: Option<(String, String, Option<i64>)> = conn
        .query_row(
            "SELECT kind, source, done_at FROM meeting_items WHERE entry_id = ?1 AND key = ?2",
            params![entry_id, key],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let (kind, source, done_at) = match known {
        Some(row) => row,
        None => conversations(conn, &names(conn)?)?
            .into_iter()
            .filter(|c| c.entry_id == entry_id)
            .flat_map(|c| c.found)
            .find(|f| f.key == key)
            .map(|f| (f.kind.to_string(), f.source, None))
            // Its summary was written again, or deleted, meanwhile.
            .context("item_gone")?,
    };
    let clean = |x: &Option<String>| {
        x.as_deref()
            .map(str::trim)
            .filter(|x| !x.is_empty())
            .map(String::from)
    };
    let text = clean(&Some(edit.text.clone())).unwrap_or_else(|| source.clone());
    conn.execute(
        "INSERT OR REPLACE INTO meeting_items
            (entry_id, key, kind, source, text, owner, due, done_at, hidden, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            entry_id,
            key,
            kind,
            source,
            text,
            clean(&edit.owner),
            clean(&edit.due),
            edit.done.then(|| done_at.unwrap_or(now_ms / 1000)),
            edit.hidden,
            now_ms,
        ],
    )?;
    Ok(())
}

fn with_db<T>(app: &AppHandle, run: impl FnOnce(&Connection) -> Result<T>) -> Result<T, String> {
    db::path(app)
        .and_then(|p| open(&p))
        .and_then(|conn| run(&conn))
        .map_err(|e| e.to_string())
}

/// The tasks and decisions of every conversation, newest conversation first.
#[tauri::command]
#[specta::specta]
pub fn fork_tasks(app: AppHandle) -> Result<Vec<MeetingItem>, String> {
    with_db(&app, list)
}

/// Save an item as the user left it. Fails with `item_gone` if the summary it
/// came from has changed since the list was read.
#[tauri::command]
#[specta::specta]
pub fn fork_save_task(
    app: AppHandle,
    entry_id: i64,
    key: String,
    edit: ItemEdit,
) -> Result<(), String> {
    let now = chrono::Utc::now().timestamp_millis();
    with_db(&app, |conn| save(conn, entry_id, &key, &edit, now))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Noon on Tuesday, 2026-12-22, in any time zone the tests run in.
    fn tuesday() -> i64 {
        NaiveDate::from_ymd_opt(2026, 12, 22)
            .and_then(|d| d.and_hms_opt(12, 0, 0))
            .and_then(|d| d.and_local_timezone(Local).single())
            .unwrap()
            .timestamp()
    }

    fn database() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = open(&dir.path().join("t.db")).unwrap();
        conn.execute(
            "INSERT INTO dashboard_events (entry_id, timestamp, kind, words, chars, text)
             VALUES (1, ?1, 'file', 3, 9, 'a b c')",
            [tuesday()],
        )
        .unwrap();
        conn.execute_batch(
            "INSERT INTO speaker_runs VALUES (1, 10, 2, 1000);
             INSERT INTO speaker_names (entry_id, speaker, name) VALUES (1, 0, 'Ana Souza');",
        )
        .unwrap();
        (dir, conn)
    }

    fn summarize(conn: &Connection, answer: &str) {
        conn.execute(
            "INSERT OR REPLACE INTO summaries VALUES ('entry:1', 0, 0, ?1, 'h', 20, 'x', NULL)",
            [serde_json::to_string(&summaries::parse(answer)).unwrap()],
        )
        .unwrap();
    }

    fn edit_of(item: &MeetingItem) -> ItemEdit {
        ItemEdit {
            text: item.text.clone(),
            owner: item.owner.clone(),
            due: item.due.clone(),
            done: item.done_at.is_some(),
            hidden: false,
        }
    }

    fn texts(conn: &Connection) -> Vec<String> {
        list(conn).unwrap().into_iter().map(|i| i.text).collect()
    }

    #[test]
    fn who_and_when_come_from_the_summary() {
        let (_dir, conn) = database();
        conn.execute(
            "UPDATE dashboard_events SET text = 'Falei com a Rita. Contrato novo, viu? O contrato é da Rita.'",
            [],
        )
        .unwrap();
        summarize(
            &conn,
            "TASK: Ana envia a arte até sexta\nTASK: Pessoa 2: rever quando der\n\
             TASK: Rita paga até o dia 30\nTASK: Contrato precisa de revisão\nDECISION: usar azul",
        );
        let items = list(&conn).unwrap();
        let who_when: Vec<_> = items
            .iter()
            .map(|i| (i.kind.as_str(), i.owner.as_deref(), i.due.as_deref()))
            .collect();
        assert_eq!(
            who_when,
            [
                // Only "Ana Souza" is an Ana in this conversation.
                ("task", Some("Ana Souza"), Some("2026-12-25")),
                ("task", Some("Pessoa 2"), None),
                // Mentioned, but not one of the voices.
                ("task", Some("Rita"), Some("2026-12-30")),
                ("task", None, None),
                ("decision", None, None),
            ]
        );
        // Naming the voice afterwards names the task's owner.
        conn.execute_batch(
            "INSERT INTO speaker_names (entry_id, speaker, name) VALUES (1, 1, 'Bia')",
        )
        .unwrap();
        assert_eq!(list(&conn).unwrap()[1].owner.as_deref(), Some("Bia"));
        // But not once the voices were separated, and numbered, again.
        conn.execute_batch("UPDATE speaker_runs SET created_at = 30")
            .unwrap();
        assert_eq!(list(&conn).unwrap()[1].owner.as_deref(), Some("Pessoa 2"));
    }

    #[test]
    fn what_the_user_changed_survives_a_new_summary() {
        let (_dir, conn) = database();
        summarize(
            &conn,
            "TASK: Ana envia a proposta ao cliente A\nTASK: Ana envia a proposta ao cliente B\n\
             TASK: Comprar café\nTASK: Pagar o boleto",
        );
        let items = list(&conn).unwrap();
        let done = ItemEdit {
            done: true,
            ..edit_of(&items[0])
        };
        save(&conn, 1, &items[0].key, &done, 5_000).unwrap();
        let hidden = ItemEdit {
            hidden: true,
            ..edit_of(&items[2])
        };
        save(&conn, 1, &items[2].key, &hidden, 5_000).unwrap();
        let moved = ItemEdit {
            due: Some("2027-01-02".into()),
            ..edit_of(&items[3])
        };
        save(&conn, 1, &items[3].key, &moved, 5_000).unwrap();
        assert_eq!(list(&conn).unwrap().len(), 3);

        summarize(
            &conn,
            "TASK: Ana deve enviar a proposta ao cliente A\n\
             TASK: Ana deve enviar a proposta ao cliente B\nTASK: Comprar o café\nTASK: Nova",
        );
        assert_eq!(
            texts(&conn),
            [
                "Ana envia a proposta ao cliente A",
                "Ana deve enviar a proposta ao cliente B",
                "Nova",
                "Pagar o boleto",
            ]
        );
        let kept = list(&conn).unwrap();
        assert_eq!(kept[0].done_at, Some(5));
        assert_eq!(kept[3].due.as_deref(), Some("2027-01-02"));

        // Saving again keeps when it was done; undoing clears it.
        save(&conn, 1, &kept[0].key, &edit_of(&kept[0]), 9_000).unwrap();
        assert_eq!(list(&conn).unwrap()[0].done_at, Some(5));
        save(
            &conn,
            1,
            &kept[0].key,
            &ItemEdit {
                done: false,
                ..edit_of(&kept[0])
            },
            9_000,
        )
        .unwrap();
        assert_eq!(list(&conn).unwrap()[0].done_at, None);
        assert!(save(&conn, 1, "nope", &done, 1).is_err());
    }

    #[test]
    fn deleting_the_conversation_deletes_its_items() {
        let (_dir, conn) = database();
        summarize(&conn, "TASK: segredo");
        let item = list(&conn).unwrap().remove(0);
        save(&conn, 1, &item.key, &edit_of(&item), 1).unwrap();
        summaries::forget(&conn, 1).unwrap();
        crate::fork::dashboard::forget_text(&conn, 1).unwrap();
        assert!(list(&conn).unwrap().is_empty());
        let left: i64 = conn
            .query_row("SELECT COUNT(*) FROM meeting_items", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0);
    }
}
