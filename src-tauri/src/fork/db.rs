//! The fork's own database, `dashboard.db`, next to Handy's `history.db`.
//! Handy's tables are never touched; everything the fork keeps lives here.

use anyhow::Result;
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use tauri::AppHandle;

pub fn path(app: &AppHandle) -> Result<PathBuf> {
    Ok(crate::portable::app_data_dir(app)?.join("dashboard.db"))
}

/// Handy's history database and recordings folder.
pub fn history_paths(app: &AppHandle) -> Result<(PathBuf, PathBuf)> {
    let dir = crate::portable::app_data_dir(app)?;
    Ok((dir.join("history.db"), dir.join("recordings")))
}

/// Columns added after a table's first release: (table, column, type).
const ADDED_COLUMNS: &[(&str, &str, &str)] = &[
    ("dashboard_events", "text", "TEXT"),
    ("dashboard_events", "file_name", "TEXT"),
    ("dashboard_events", "source_name", "TEXT"),
    // Set when the user deletes the conversation, so that the deletion can be
    // told from text that was never kept.
    ("dashboard_events", "deleted_at", "INTEGER"),
    ("speaker_names", "recognized", "INTEGER NOT NULL DEFAULT 0"),
];

/// Entries whose separated lines hold far less text than their transcription:
/// the separation went wrong, so they count as not separated and show their own
/// text. The same rule as `speakers::loses_text`.
pub const LOST_SEPARATIONS: &str = "SELECT r.entry_id FROM speaker_runs r
    JOIN dashboard_events e ON e.entry_id = r.entry_id
    WHERE length(e.text) >= 40 AND length(e.text) >
        (CASE WHEN e.post_processed THEN 4 ELSE 2 END) *
        (SELECT COALESCE(SUM(length(s.text)), 0) FROM speaker_segments s
         WHERE s.entry_id = r.entry_id)";

pub fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS dashboard_events (
            entry_id INTEGER PRIMARY KEY,
            timestamp INTEGER NOT NULL,
            kind TEXT NOT NULL,
            duration_ms INTEGER,
            words INTEGER NOT NULL,
            chars INTEGER NOT NULL,
            language TEXT,
            post_processed INTEGER NOT NULL DEFAULT 0,
            preview TEXT
        );
        CREATE INDEX IF NOT EXISTS dashboard_events_timestamp
            ON dashboard_events (timestamp);
        CREATE TABLE IF NOT EXISTS speaker_runs (
            entry_id INTEGER PRIMARY KEY,
            created_at INTEGER NOT NULL,
            num_speakers INTEGER NOT NULL,
            duration_ms INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS speaker_segments (
            entry_id INTEGER NOT NULL,
            idx INTEGER NOT NULL,
            start_ms INTEGER NOT NULL,
            end_ms INTEGER NOT NULL,
            speaker INTEGER NOT NULL,
            text TEXT NOT NULL,
            PRIMARY KEY (entry_id, idx)
        );
        CREATE TABLE IF NOT EXISTS speaker_names (
            entry_id INTEGER NOT NULL,
            speaker INTEGER NOT NULL,
            name TEXT NOT NULL,
            PRIMARY KEY (entry_id, speaker)
        );
        CREATE TABLE IF NOT EXISTS speaker_embeddings (
            entry_id INTEGER NOT NULL,
            speaker INTEGER NOT NULL,
            embedding BLOB NOT NULL,
            PRIMARY KEY (entry_id, speaker)
        );
        CREATE TABLE IF NOT EXISTS voices (
            name TEXT PRIMARY KEY,
            embedding BLOB NOT NULL,
            samples INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS fork_settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        -- Calls being recorded; a row left over means Handy quit mid-call.
        CREATE TABLE IF NOT EXISTS call_recordings (
            file_name TEXT PRIMARY KEY,
            title TEXT NOT NULL
        );
        -- Dictations being recorded; a row left over means Handy quit.
        CREATE TABLE IF NOT EXISTS live_recordings (
            file_name TEXT PRIMARY KEY
        );
        -- What was already transcribed of each recording.
        CREATE TABLE IF NOT EXISTS live_pieces (
            file_name TEXT NOT NULL,
            from_sample INTEGER NOT NULL,
            to_sample INTEGER NOT NULL,
            made_with TEXT NOT NULL,
            transcript TEXT NOT NULL,
            PRIMARY KEY (file_name, from_sample)
        );
        CREATE TABLE IF NOT EXISTS iphone_files (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            size INTEGER NOT NULL,
            found_at INTEGER NOT NULL,
            status TEXT NOT NULL,
            error TEXT,
            entry_id INTEGER,
            attempts INTEGER NOT NULL,
            UNIQUE (name, size)
        );
        CREATE TABLE IF NOT EXISTS iphone_exports (
            folder TEXT NOT NULL,
            key TEXT NOT NULL,
            file_name TEXT NOT NULL,
            hash TEXT NOT NULL,
            PRIMARY KEY (folder, key)
        );
        CREATE TABLE IF NOT EXISTS summaries (
            key TEXT PRIMARY KEY,
            starts_at INTEGER NOT NULL,
            ends_at INTEGER NOT NULL,
            report TEXT NOT NULL,
            source_hash TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            author TEXT NOT NULL,
            sent_to TEXT
        );
        CREATE TABLE IF NOT EXISTS tags (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            color INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS entry_tags (
            entry_id INTEGER NOT NULL,
            tag_id INTEGER NOT NULL,
            PRIMARY KEY (entry_id, tag_id)
        );
        -- Tasks and decisions the user changed; the others come straight from
        -- `summaries`. See `tasks.rs`.
        CREATE TABLE IF NOT EXISTS meeting_items (
            entry_id INTEGER NOT NULL,
            key TEXT NOT NULL,
            kind TEXT NOT NULL,
            source TEXT NOT NULL,
            text TEXT NOT NULL,
            owner TEXT,
            due TEXT,
            done_at INTEGER,
            hidden INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            PRIMARY KEY (entry_id, key)
        );
        -- Suggestions the user refused; `entry_id` is 0 for custom words. See
        -- `suggest/mod.rs`.
        CREATE TABLE IF NOT EXISTS refused_suggestions (
            entry_id INTEGER NOT NULL,
            key TEXT NOT NULL,
            PRIMARY KEY (entry_id, key)
        );
        -- When each custom word was first seen in the list.
        CREATE TABLE IF NOT EXISTS custom_word_dates (
            word TEXT PRIMARY KEY,
            seen_at INTEGER NOT NULL
        );
        -- Sync between computers; see `sync/items.rs`.
        CREATE TABLE IF NOT EXISTS sync_entries (
            uid TEXT PRIMARY KEY,
            entry_id INTEGER NOT NULL UNIQUE
        );
        CREATE TABLE IF NOT EXISTS sync_items (
            key TEXT PRIMARY KEY,
            rank INTEGER NOT NULL,
            version INTEGER NOT NULL,
            hash TEXT NOT NULL,
            pending TEXT,
            sent INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS sync_files (
            name TEXT PRIMARY KEY,
            obsolete_at INTEGER
        );",
    )?;
    for (table, column, kind) in ADDED_COLUMNS {
        let exists: bool = conn.query_row(
            "SELECT COUNT(*) > 0 FROM pragma_table_info(?1) WHERE name = ?2",
            [table, column],
            |r| r.get(0),
        )?;
        if !exists {
            conn.execute(
                &format!("ALTER TABLE {table} ADD COLUMN {column} {kind}"),
                [],
            )?;
        }
    }
    Ok(conn)
}
