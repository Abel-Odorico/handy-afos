//! What is synced, and how two computers' versions of it become one.
//!
//! `dashboard.db` is seen as a set of small items, each with a key, a value
//! and a version: a conversation's text, its separated lines, one voice's
//! name, one tag on one conversation, a summary. `sync_items` remembers what
//! each item looked like the last time, so a change made anywhere in the app
//! is found by comparing, without hooks in the code that made it.
//!
//! For each item the greatest `(rank, version, hash)` wins on every computer.
//! That order is total, so the files can arrive in any order, twice or late,
//! and all computers still end up equal. The rank keeps what must not be
//! undone: a deleted conversation stays deleted, and a conversation whose
//! text is missing on one computer never erases it on another.
//!
//! An item that is gone counts as deleted only if this database knew it. A
//! new or lost database knows nothing, so it can only receive.

use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};

use super::super::{dashboard, summaries};
use crate::settings::LLMPrompt;

/// Hash of the custom words and prompts: only their presence is synced, so
/// one that exists is never overwritten.
const PRESENT: &str = "present";

/// One item as it travels between computers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub key: String,
    pub version: i64,
    /// `None` once deleted.
    pub value: Option<Value>,
}

/// The custom words and prompts, which live in Handy's settings.
#[derive(Clone, Debug, Default)]
pub struct Shared {
    pub words: Vec<String>,
    pub prompts: Vec<LLMPrompt>,
}

/// What applying items asks of the rest of the app.
#[derive(Debug, Default, PartialEq)]
pub struct Applied {
    pub changed: usize,
    /// Conversations deleted on another computer.
    pub deleted: Vec<i64>,
    pub words: Vec<String>,
    pub prompts: Vec<(String, String, String)>,
}

struct Local {
    value: Value,
    /// When it was made, in milliseconds.
    made_at: i64,
    /// Whether `made_at` moves when the item changes.
    dated: bool,
}

struct Known {
    rank: i64,
    version: i64,
    hash: String,
    pending: bool,
}

fn kind_of(key: &str) -> &str {
    key.split('/').next().unwrap_or_default()
}

fn only_added(key: &str) -> bool {
    matches!(kind_of(key), "word" | "prompt")
}

/// The same text for the same value, whatever the order of its fields.
fn canonical(value: &Value, out: &mut String) {
    match value {
        Value::Object(map) => {
            let mut fields: Vec<_> = map.iter().collect();
            fields.sort_by_key(|(k, _)| k.as_str());
            out.push('{');
            for (k, v) in fields {
                out.push_str(&Value::from(k.as_str()).to_string());
                out.push(':');
                canonical(v, out);
                out.push(',');
            }
            out.push('}');
        }
        Value::Array(items) => {
            out.push('[');
            for v in items {
                canonical(v, out);
                out.push(',');
            }
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let digits = text.as_bytes();
    if !digits.len().is_multiple_of(2) {
        return None;
    }
    digits
        .chunks(2)
        .map(|d| u8::from_str_radix(std::str::from_utf8(d).ok()?, 16).ok())
        .collect()
}

fn hash_of(key: &str, value: Option<&Value>) -> String {
    match value {
        None => String::new(),
        Some(_) if only_added(key) => PRESENT.into(),
        Some(value) => {
            let mut text = String::new();
            canonical(value, &mut text);
            hex(&Sha256::digest(text)[..16])
        }
    }
}

fn rank_of(key: &str, value: Option<&Value>) -> i64 {
    match (kind_of(key), value) {
        ("entry", Some(v)) if v["deleted"] == true => 2,
        ("entry", Some(v)) if v["text"].is_string() => 1,
        _ => 0,
    }
}

// ---- Conversations' names across computers ------------------------------

/// Gives every conversation a name that means the same on all computers.
///
/// The ones from before syncing get theirs from what they are, so a computer
/// that got its data by export and import pairs them up instead of doubling
/// them. Later ones also carry `device`, so two computers never clash.
fn name_entries(conn: &Connection, device: &str) -> Result<()> {
    let first: bool = conn.query_row("SELECT COUNT(*) = 0 FROM sync_entries", [], |r| r.get(0))?;
    let rows = conn
        .prepare(
            "SELECT entry_id, timestamp, kind, words, chars, text FROM dashboard_events
             WHERE entry_id NOT IN (SELECT entry_id FROM sync_entries) ORDER BY entry_id",
        )?
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                format!(
                    "{}|{}|{}|{}|{}",
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                    // Two that differ must never be taken for the same.
                    r.get::<_, Option<String>>(5)?.unwrap_or_default()
                ),
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, what) in rows {
        let base = if first {
            what
        } else {
            format!("{what}|{device}|{id}")
        };
        // Two alike in the same second: tell them apart by their order.
        for n in 0.. {
            let uid = hex(&Sha256::digest(format!("{base}|{n}"))[..12]);
            let added = conn.execute(
                "INSERT OR IGNORE INTO sync_entries (uid, entry_id) VALUES (?1, ?2)",
                params![uid, id],
            )?;
            if added > 0 {
                break;
            }
        }
    }
    Ok(())
}

pub(super) fn entry_of(conn: &Connection, uid: &str) -> Result<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT entry_id FROM sync_entries WHERE uid = ?1",
            [uid],
            |r| r.get(0),
        )
        .optional()?)
}

/// A new local id for a conversation of another computer. Negative, so it
/// can't clash with the ids of Handy's own history.
fn new_entry(conn: &Connection, uid: &str) -> Result<i64> {
    let id: i64 = conn.query_row(
        "SELECT MIN(0, COALESCE((SELECT MIN(entry_id) FROM sync_entries), 0),
                       COALESCE((SELECT MIN(entry_id) FROM dashboard_events), 0)) - 1",
        [],
        |r| r.get(0),
    )?;
    conn.execute(
        "INSERT INTO sync_entries (uid, entry_id) VALUES (?1, ?2)",
        params![uid, id],
    )?;
    Ok(id)
}

// ---- Reading the database as items --------------------------------------

fn gather(conn: &Connection, shared: &Shared) -> Result<BTreeMap<String, Local>> {
    let mut items = BTreeMap::new();
    let mut add = |key: String, value: Value, made_at: i64, dated: bool| {
        items.insert(
            key,
            Local {
                value,
                made_at,
                dated,
            },
        );
    };

    let mut stmt = conn.prepare(
        "SELECT s.uid, e.timestamp, e.kind, e.duration_ms, e.words, e.chars, e.language,
                e.post_processed, e.text, e.source_name, e.deleted_at IS NOT NULL
         FROM dashboard_events e JOIN sync_entries s ON s.entry_id = e.entry_id",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let deleted: bool = r.get(10)?;
        let timestamp: i64 = r.get(1)?;
        let text = r.get::<_, Option<String>>(8)?.filter(|_| !deleted);
        add(
            format!("entry/{}", r.get::<_, String>(0)?),
            json!({
                "timestamp": timestamp,
                "kind": r.get::<_, String>(2)?,
                "duration_ms": r.get::<_, Option<i64>>(3)?,
                "words": r.get::<_, i64>(4)?,
                "chars": r.get::<_, i64>(5)?,
                "language": r.get::<_, Option<String>>(6)?,
                "post_processed": r.get::<_, bool>(7)?,
                "text": text,
                "source_name": r.get::<_, Option<String>>(9)?,
                "deleted": deleted,
            }),
            timestamp * 1000,
            false,
        );
    }

    let mut lines: HashMap<i64, Vec<Value>> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT entry_id, start_ms, end_ms, speaker, text FROM speaker_segments
         ORDER BY entry_id, idx",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        lines.entry(r.get(0)?).or_default().push(json!([
            r.get::<_, i64>(1)?,
            r.get::<_, i64>(2)?,
            r.get::<_, i64>(3)?,
            r.get::<_, String>(4)?
        ]));
    }
    let mut prints: HashMap<i64, Vec<Value>> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT entry_id, speaker, embedding FROM speaker_embeddings ORDER BY entry_id, speaker",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        prints
            .entry(r.get(0)?)
            .or_default()
            .push(json!([r.get::<_, i64>(1)?, hex(&r.get::<_, Vec<u8>>(2)?)]));
    }
    let mut stmt = conn.prepare(
        "SELECT s.uid, r.entry_id, r.created_at, r.num_speakers, r.duration_ms
         FROM speaker_runs r JOIN sync_entries s ON s.entry_id = r.entry_id",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let id: i64 = r.get(1)?;
        let created_at: i64 = r.get(2)?;
        add(
            format!("run/{}", r.get::<_, String>(0)?),
            json!({
                "created_at": created_at,
                "num_speakers": r.get::<_, i64>(3)?,
                "duration_ms": r.get::<_, i64>(4)?,
                "lines": lines.remove(&id).unwrap_or_default(),
                "prints": prints.remove(&id).unwrap_or_default(),
            }),
            created_at * 1000,
            true,
        );
    }

    // A name belongs to one separation: separating again numbers the voices
    // anew.
    let mut stmt = conn.prepare(
        "SELECT s.uid, r.created_at, n.speaker, n.name, n.recognized
         FROM speaker_names n JOIN sync_entries s ON s.entry_id = n.entry_id
         JOIN speaker_runs r ON r.entry_id = n.entry_id",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let (uid, run): (String, i64) = (r.get(0)?, r.get(1)?);
        let recognized: bool = r.get(4)?;
        add(
            format!("name/{uid}/{run}/{}", r.get::<_, i64>(2)?),
            json!({ "name": r.get::<_, String>(3)?, "recognized": recognized }),
            // A name the user gave beats one that was guessed.
            run * 1000 + i64::from(!recognized),
            false,
        );
    }

    let mut stmt = conn.prepare("SELECT name, color FROM tags")?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let name: String = r.get(0)?;
        add(
            format!("tag/{}", name.to_lowercase()),
            json!({ "name": name, "color": r.get::<_, i64>(1)? }),
            1,
            false,
        );
    }
    let mut stmt = conn.prepare(
        "SELECT s.uid, t.name FROM entry_tags e
         JOIN sync_entries s ON s.entry_id = e.entry_id JOIN tags t ON t.id = e.tag_id",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let (uid, name): (String, String) = (r.get(0)?, r.get(1)?);
        add(
            format!("tagged/{uid}/{}", name.to_lowercase()),
            json!(true),
            1,
            false,
        );
    }

    let mut stmt = conn.prepare("SELECT name, embedding, samples, updated_at FROM voices")?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let updated_at: i64 = r.get(3)?;
        add(
            format!("voice/{}", r.get::<_, String>(0)?),
            json!({
                "print": hex(&r.get::<_, Vec<u8>>(1)?),
                "samples": r.get::<_, i64>(2)?,
                "updated_at": updated_at,
            }),
            updated_at * 1000,
            true,
        );
    }

    let mut stmt = conn.prepare(
        "SELECT u.key, u.starts_at, u.ends_at, u.report, u.source_hash, u.created_at, u.author,
                u.sent_to, s.uid
         FROM summaries u LEFT JOIN sync_entries s ON u.key = 'entry:' || s.entry_id",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let key: String = r.get(0)?;
        let key = match (key.strip_prefix("week:"), r.get::<_, Option<String>>(8)?) {
            (Some(week), _) => format!("week/{week}"),
            (None, Some(uid)) => format!("summary/{uid}"),
            (None, None) => continue,
        };
        let created_at: i64 = r.get(5)?;
        add(
            key,
            json!({
                "starts_at": r.get::<_, i64>(1)?,
                "ends_at": r.get::<_, i64>(2)?,
                "report": r.get::<_, String>(3)?,
                "source_hash": r.get::<_, String>(4)?,
                "created_at": created_at,
                "author": r.get::<_, String>(6)?,
                "sent_to": r.get::<_, Option<String>>(7)?,
            }),
            created_at * 1000,
            true,
        );
    }

    let mut stmt = conn.prepare(
        "SELECT s.uid, m.key, m.kind, m.source, m.text, m.owner, m.due, m.done_at, m.hidden,
                m.updated_at
         FROM meeting_items m JOIN sync_entries s ON s.entry_id = m.entry_id",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let updated_at: i64 = r.get(9)?;
        add(
            format!("task/{}/{}", r.get::<_, String>(0)?, r.get::<_, String>(1)?),
            json!({
                "kind": r.get::<_, String>(2)?,
                "source": r.get::<_, String>(3)?,
                "text": r.get::<_, String>(4)?,
                "owner": r.get::<_, Option<String>>(5)?,
                "due": r.get::<_, Option<String>>(6)?,
                "done_at": r.get::<_, Option<i64>>(7)?,
                "hidden": r.get::<_, bool>(8)?,
                "updated_at": updated_at,
            }),
            updated_at,
            true,
        );
    }

    for word in &shared.words {
        add(format!("word/{word}"), json!(true), 1, false);
    }
    for p in &shared.prompts {
        add(
            format!("prompt/{}", p.id),
            json!({ "name": p.name, "prompt": p.prompt }),
            1,
            false,
        );
    }
    Ok(items)
}

// ---- Noticing local changes ---------------------------------------------

fn all_known(conn: &Connection) -> Result<HashMap<String, Known>> {
    Ok(conn
        .prepare("SELECT key, rank, version, hash, pending IS NOT NULL FROM sync_items")?
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                Known {
                    rank: r.get(1)?,
                    version: r.get(2)?,
                    hash: r.get(3)?,
                    pending: r.get(4)?,
                },
            ))
        })?
        .collect::<rusqlite::Result<_>>()?)
}

fn remember(
    conn: &Connection,
    key: &str,
    (rank, version, hash): (i64, i64, &str),
    pending: Option<&Value>,
    sent: bool,
) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO sync_items (key, rank, version, hash, pending, sent)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            key,
            rank,
            version,
            hash,
            pending.map(Value::to_string),
            sent
        ],
    )?;
    Ok(())
}

/// Gives a new version to everything that changed on this computer since the
/// last time, and marks it to be sent. Returns how many items changed.
pub fn note_changes(conn: &Connection, device: &str, shared: &Shared, now: i64) -> Result<usize> {
    name_entries(conn, device)?;
    let known = all_known(conn)?;
    let first = known.is_empty();
    let local = gather(conn, shared)?;
    let mut changed = 0;
    for (key, item) in &local {
        let hash = hash_of(key, Some(&item.value));
        let old = known.get(key);
        if old.is_some_and(|k| k.hash == hash && !k.pending) {
            continue;
        }
        // What was there before syncing keeps its own date, so turning sync
        // on doesn't make old data look new.
        let made = if first || item.dated {
            item.made_at
        } else {
            now
        };
        let version = old.map_or(made, |k| made.max(k.version + 1));
        let rank = rank_of(key, Some(&item.value));
        remember(conn, key, (rank, version, &hash), None, false)?;
        changed += 1;
    }
    for (key, old) in &known {
        // A conversation's own row is never removed, so a missing one isn't
        // the user's doing.
        if local.contains_key(key) || old.hash.is_empty() || old.pending {
            continue;
        }
        if kind_of(key) == "entry" || !is_known_kind(key) {
            continue;
        }
        let version = now.max(old.version + 1);
        remember(conn, key, (0, version, ""), None, only_added(key))?;
        changed += 1;
    }
    Ok(changed)
}

fn is_known_kind(key: &str) -> bool {
    KINDS.contains(&kind_of(key))
}

/// In the order they are applied: each only needs the ones before it.
const KINDS: &[&str] = &[
    "entry", "run", "name", "tag", "tagged", "voice", "summary", "task", "week", "word", "prompt",
];

// ---- Taking in other computers' changes ---------------------------------

enum Outcome {
    Done,
    /// Something it needs hasn't arrived yet.
    Wait,
}

fn is_deleted(conn: &Connection, id: i64) -> Result<bool> {
    Ok(conn
        .query_row(
            "SELECT deleted_at IS NOT NULL FROM dashboard_events WHERE entry_id = ?1",
            [id],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(false))
}

fn apply_entry(conn: &Connection, uid: &str, v: &Value, applied: &mut Applied) -> Result<()> {
    let id = match entry_of(conn, uid)? {
        Some(id) => id,
        None => new_entry(conn, uid)?,
    };
    let deleted = v["deleted"] == true;
    let text = v["text"].as_str().filter(|_| !deleted);
    conn.execute(
        "INSERT INTO dashboard_events
            (entry_id, timestamp, kind, duration_ms, words, chars, language, post_processed,
             preview, text, source_name)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT(entry_id) DO UPDATE SET
            timestamp = excluded.timestamp, kind = excluded.kind,
            duration_ms = excluded.duration_ms, words = excluded.words, chars = excluded.chars,
            language = excluded.language, post_processed = excluded.post_processed,
            preview = excluded.preview, text = excluded.text,
            source_name = excluded.source_name",
        params![
            id,
            v["timestamp"].as_i64().unwrap_or_default(),
            v["kind"].as_str().unwrap_or("dictation"),
            v["duration_ms"].as_i64(),
            v["words"].as_i64().unwrap_or_default(),
            v["chars"].as_i64().unwrap_or_default(),
            v["language"].as_str(),
            v["post_processed"].as_bool().unwrap_or_default(),
            text.map(dashboard::preview),
            text,
            v["source_name"].as_str(),
        ],
    )?;
    if deleted {
        summaries::forget(conn, id)?;
        dashboard::forget_text(conn, id)?;
        // Nor keep what was still waiting for something.
        for kind in ["run", "name", "summary", "task"] {
            let start = format!("{kind}/{uid}");
            conn.execute(
                "UPDATE sync_items SET pending = NULL WHERE substr(key, 1, ?2) = ?1",
                params![start, start.len() as i64],
            )?;
        }
        applied.deleted.push(id);
    }
    Ok(())
}

fn apply_run(conn: &Connection, id: i64, v: Option<&Value>) -> Result<()> {
    for table in [
        "speaker_segments",
        "speaker_names",
        "speaker_embeddings",
        "speaker_runs",
    ] {
        conn.execute(&format!("DELETE FROM {table} WHERE entry_id = ?1"), [id])?;
    }
    let Some(v) = v else { return Ok(()) };
    conn.execute(
        "INSERT INTO speaker_runs (entry_id, created_at, num_speakers, duration_ms)
         VALUES (?1, ?2, ?3, ?4)",
        params![
            id,
            v["created_at"].as_i64().unwrap_or_default(),
            v["num_speakers"].as_i64().unwrap_or_default(),
            v["duration_ms"].as_i64().unwrap_or_default()
        ],
    )?;
    for (idx, line) in v["lines"].as_array().into_iter().flatten().enumerate() {
        conn.execute(
            "INSERT INTO speaker_segments (entry_id, idx, start_ms, end_ms, speaker, text)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                id,
                idx as i64,
                line[0].as_i64().unwrap_or_default(),
                line[1].as_i64().unwrap_or_default(),
                line[2].as_i64().unwrap_or_default(),
                line[3].as_str().unwrap_or_default()
            ],
        )?;
    }
    for print in v["prints"].as_array().into_iter().flatten() {
        if let Some(blob) = print[1].as_str().and_then(unhex) {
            conn.execute(
                "INSERT INTO speaker_embeddings (entry_id, speaker, embedding) VALUES (?1, ?2, ?3)",
                params![id, print[0].as_i64().unwrap_or_default(), blob],
            )?;
        }
    }
    Ok(())
}

fn tag_id(conn: &Connection, lower: &str) -> Result<Option<i64>> {
    // SQLite only folds ASCII case.
    Ok(conn
        .prepare("SELECT id, name FROM tags")?
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .find(|(_, name)| name.to_lowercase() == lower)
        .map(|(id, _)| id))
}

fn apply_summary(conn: &Connection, key: &str, v: Option<&Value>) -> Result<()> {
    let Some(v) = v else {
        conn.execute("DELETE FROM summaries WHERE key = ?1", [key])?;
        return Ok(());
    };
    conn.execute(
        "INSERT OR REPLACE INTO summaries
            (key, starts_at, ends_at, report, source_hash, created_at, author, sent_to)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            key,
            v["starts_at"].as_i64().unwrap_or_default(),
            v["ends_at"].as_i64().unwrap_or_default(),
            v["report"].as_str().unwrap_or("{}"),
            v["source_hash"].as_str().unwrap_or_default(),
            v["created_at"].as_i64().unwrap_or_default(),
            v["author"].as_str().unwrap_or_default(),
            v["sent_to"].as_str(),
        ],
    )?;
    Ok(())
}

fn apply_task(conn: &Connection, id: i64, key: &str, v: Option<&Value>) -> Result<()> {
    let Some(v) = v else {
        conn.execute(
            "DELETE FROM meeting_items WHERE entry_id = ?1 AND key = ?2",
            params![id, key],
        )?;
        return Ok(());
    };
    conn.execute(
        "INSERT OR REPLACE INTO meeting_items
            (entry_id, key, kind, source, text, owner, due, done_at, hidden, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            id,
            key,
            v["kind"].as_str().unwrap_or("task"),
            v["source"].as_str().unwrap_or_default(),
            v["text"].as_str().unwrap_or_default(),
            v["owner"].as_str(),
            v["due"].as_str(),
            v["done_at"].as_i64(),
            v["hidden"].as_bool().unwrap_or_default(),
            v["updated_at"].as_i64().unwrap_or_default(),
        ],
    )?;
    Ok(())
}

/// Writes one item that won into the database.
fn apply_one(
    conn: &Connection,
    key: &str,
    value: Option<&Value>,
    applied: &mut Applied,
) -> Result<Outcome> {
    let Some((kind, rest)) = key.split_once('/') else {
        return Ok(Outcome::Wait);
    };
    // The conversation most kinds are about.
    let uid = rest.split('/').next().unwrap_or_default();
    match kind {
        "entry" => {
            if let Some(v) = value {
                apply_entry(conn, uid, v, applied)?;
            }
        }
        "run" | "name" | "tagged" | "summary" | "task" => {
            let Some(id) = entry_of(conn, uid)? else {
                return Ok(Outcome::Wait);
            };
            if kind != "tagged" && is_deleted(conn, id)? {
                return Ok(Outcome::Done);
            }
            match kind {
                "run" => apply_run(conn, id, value)?,
                "summary" => apply_summary(conn, &summaries::entry_key(id), value)?,
                "task" => {
                    let item = rest.split_once('/').map_or("", |(_, k)| k);
                    apply_task(conn, id, item, value)?;
                }
                "name" => {
                    let mut parts = rest.split('/').skip(1);
                    let mut number = || parts.next().and_then(|p| p.parse::<i64>().ok());
                    let (Some(run), Some(speaker)) = (number(), number()) else {
                        return Ok(Outcome::Wait);
                    };
                    let current: Option<i64> = conn
                        .query_row(
                            "SELECT created_at FROM speaker_runs WHERE entry_id = ?1",
                            [id],
                            |r| r.get(0),
                        )
                        .optional()?;
                    match current {
                        // Separated again since: the name is of the old voices.
                        Some(at) if at > run => return Ok(Outcome::Done),
                        Some(at) if at == run => {}
                        _ => return Ok(Outcome::Wait),
                    }
                    match value {
                        Some(v) => conn.execute(
                            "INSERT OR REPLACE INTO speaker_names
                                (entry_id, speaker, name, recognized) VALUES (?1, ?2, ?3, ?4)",
                            params![
                                id,
                                speaker,
                                v["name"].as_str().unwrap_or_default(),
                                v["recognized"].as_bool().unwrap_or_default()
                            ],
                        )?,
                        None => conn.execute(
                            "DELETE FROM speaker_names WHERE entry_id = ?1 AND speaker = ?2",
                            params![id, speaker],
                        )?,
                    };
                }
                _ => {
                    let lower = rest.split_once('/').map_or("", |(_, l)| l);
                    match (tag_id(conn, lower)?, value) {
                        (Some(tag), Some(_)) => conn.execute(
                            "INSERT OR IGNORE INTO entry_tags (entry_id, tag_id) VALUES (?1, ?2)",
                            params![id, tag],
                        )?,
                        (Some(tag), None) => conn.execute(
                            "DELETE FROM entry_tags WHERE entry_id = ?1 AND tag_id = ?2",
                            params![id, tag],
                        )?,
                        (None, Some(_)) => return Ok(Outcome::Wait),
                        (None, None) => 0,
                    };
                }
            }
        }
        "tag" => match (tag_id(conn, rest)?, value) {
            (Some(id), Some(v)) => {
                conn.execute(
                    "UPDATE tags SET name = ?2, color = ?3 WHERE id = ?1",
                    params![id, v["name"].as_str(), v["color"].as_i64().unwrap_or(0)],
                )?;
            }
            (None, Some(v)) => {
                conn.execute(
                    "INSERT INTO tags (name, color) VALUES (?1, ?2)",
                    params![v["name"].as_str(), v["color"].as_i64().unwrap_or(0)],
                )?;
            }
            // Kept if a conversation tagged here still uses it.
            (Some(id), None) => {
                conn.execute(
                    "DELETE FROM tags WHERE id = ?1
                     AND NOT EXISTS (SELECT 1 FROM entry_tags WHERE tag_id = ?1)",
                    [id],
                )?;
            }
            (None, None) => {}
        },
        "voice" => match value {
            Some(v) => {
                let print = v["print"].as_str().and_then(unhex).unwrap_or_default();
                conn.execute(
                    "INSERT OR REPLACE INTO voices (name, embedding, samples, updated_at)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![
                        rest,
                        print,
                        v["samples"].as_i64().unwrap_or(1),
                        v["updated_at"].as_i64().unwrap_or_default()
                    ],
                )?;
            }
            None => {
                conn.execute("DELETE FROM voices WHERE name = ?1", [rest])?;
            }
        },
        "week" => apply_summary(conn, &format!("week:{rest}"), value)?,
        "word" => {
            if value.is_some() {
                applied.words.push(rest.to_string());
            }
        }
        "prompt" => {
            if let Some(v) = value {
                let field = |name: &str| v[name].as_str().unwrap_or_default().to_string();
                applied
                    .prompts
                    .push((rest.to_string(), field("name"), field("prompt")));
            }
        }
        // From a newer version of Handy: keep it for when this one is updated.
        _ => return Ok(Outcome::Wait),
    }
    Ok(Outcome::Done)
}

/// Deleting a tag has to come after taking it off the conversations.
fn order_of(key: &str, deletes: bool) -> usize {
    match kind_of(key) {
        "tag" if deletes => KINDS.len(),
        kind => KINDS
            .iter()
            .position(|k| *k == kind)
            .unwrap_or(KINDS.len() + 1),
    }
}

/// Merges items from other computers. Call [`note_changes`] first, so that
/// what changed here has its version before the two are compared.
pub fn merge(conn: &Connection, incoming: Vec<Item>) -> Result<Applied> {
    let mut known = all_known(conn)?;
    let mut applied = Applied::default();

    let mut winners: BTreeMap<String, (i64, i64, String, Option<Value>)> = BTreeMap::new();
    for item in incoming {
        let candidate = (
            rank_of(&item.key, item.value.as_ref()),
            item.version,
            hash_of(&item.key, item.value.as_ref()),
        );
        let (rank, version, hash) = (&candidate.0, &candidate.1, &candidate.2);
        if let Some(k) = known.get(&item.key) {
            let current = (&k.rank, &k.version, &k.hash);
            if (rank, version, hash) == current {
                // Already in the folder, so there's no need to send it.
                conn.execute("UPDATE sync_items SET sent = 1 WHERE key = ?1", [&item.key])?;
            }
            if (rank, version, hash) <= current {
                continue;
            }
            // One that is there already is never replaced or removed.
            if only_added(&item.key) && !k.hash.is_empty() {
                continue;
            }
        }
        if only_added(&item.key) && item.value.is_none() {
            continue;
        }
        if winners
            .get(&item.key)
            .is_some_and(|(r, v, h, _)| (r, v, h) >= (rank, version, hash))
        {
            continue;
        }
        winners.insert(
            item.key,
            (candidate.0, candidate.1, candidate.2, item.value),
        );
    }

    // Then what was waiting, which may have what it needs now.
    let mut waiting: Vec<(String, Option<Value>)> = Vec::new();
    for (key, (rank, version, hash, value)) in winners {
        // Kept as waiting until it's applied below.
        let pending = value.clone().unwrap_or(Value::Null);
        remember(conn, &key, (rank, version, &hash), Some(&pending), true)?;
        known.remove(&key);
        waiting.push((key, value));
    }
    for (key, k) in &known {
        if k.pending {
            let text: String = conn.query_row(
                "SELECT pending FROM sync_items WHERE key = ?1",
                [key],
                |r| r.get(0),
            )?;
            let value: Value = serde_json::from_str(&text)?;
            waiting.push((key.clone(), Some(value).filter(|v| !v.is_null())));
        }
    }
    waiting.sort_by_cached_key(|(key, value)| (order_of(key, value.is_none()), key.clone()));
    for (key, value) in &waiting {
        if let Outcome::Done = apply_one(conn, key, value.as_ref(), &mut applied)? {
            conn.execute("UPDATE sync_items SET pending = NULL WHERE key = ?1", [key])?;
            applied.changed += 1;
        }
    }
    Ok(applied)
}

// ---- Sending ------------------------------------------------------------

/// Everything not in the folder yet, in the order it is applied.
pub fn unsent(conn: &Connection, shared: &Shared) -> Result<Vec<Item>> {
    let rows = conn
        .prepare("SELECT key, version, hash, pending FROM sync_items WHERE sent = 0")?
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let mut local = gather(conn, shared)?;
    let mut items = Vec::new();
    for (key, version, hash, pending) in rows {
        let value = if hash.is_empty() {
            None
        } else if let Some(text) = pending {
            Some(serde_json::from_str(&text)?)
        } else {
            match local.remove(&key) {
                Some(item) => Some(item.value),
                // Dropped on arrival (its conversation is deleted): the next
                // look for changes turns it into a deletion.
                None => continue,
            }
        };
        if value.is_none() && only_added(&key) {
            continue;
        }
        items.push(Item {
            key,
            version,
            value,
        });
    }
    items.sort_by_cached_key(|i| (order_of(&i.key, i.value.is_none()), i.key.clone()));
    Ok(items)
}

pub fn mark_sent(conn: &Connection, items: &[Item]) -> Result<()> {
    let mut stmt =
        conn.prepare("UPDATE sync_items SET sent = 1 WHERE key = ?1 AND version = ?2")?;
    for item in items {
        stmt.execute(params![item.key, item.version])?;
    }
    Ok(())
}

/// Sends everything again.
pub fn mark_all_unsent(conn: &Connection) -> Result<()> {
    conn.execute("UPDATE sync_items SET sent = 0", [])?;
    Ok(())
}
