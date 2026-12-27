//! Usage log behind the Dashboard tab.
//!
//! Handy's own history keeps only the last few dictations by default, so the
//! dashboard keeps its own log in `dashboard.db`, next to `history.db`: one
//! row per transcription with its length, duration and language. Rows are
//! written from the history's own update events, so nothing in the history
//! manager changes, and they survive the history's cleanup, which is also why
//! the full text is kept: the Transcriptions tab searches and shows it after
//! Handy has dropped the entry. Deleting an entry from the history on purpose
//! clears its text here too but keeps its numbers.

use anyhow::Result;
use log::{debug, error, info, warn};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::Path;
use tauri::AppHandle;
use tauri_specta::Event;

use super::db::{self, history_paths, open};
use crate::managers::history::{HistoryEntry, HistoryUpdatePayload};

const PREVIEW_CHARS: usize = 140;

/// One transcription, as the dashboard sees it.
#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct DashboardEvent {
    /// The history entry's id.
    pub entry_id: i64,
    /// Unix seconds, when the transcription was made.
    pub timestamp: i64,
    /// `"dictation"` or `"file"`.
    pub kind: String,
    /// Length of the audio, when its recording could be read.
    pub duration_ms: Option<i64>,
    pub words: i64,
    pub chars: i64,
    pub language: Option<String>,
    pub post_processed: bool,
    /// The start of the text; `None` once the entry is deleted from history.
    pub preview: Option<String>,
    /// The whole text; `None` once the entry is deleted from history, and for
    /// entries logged before the fork kept it.
    pub text: Option<String>,
    /// The recording's file name in Handy's recordings folder.
    pub file_name: Option<String>,
    /// The name of the file it was transcribed from; `None` for a dictation.
    pub source_name: Option<String>,
    /// Whether its voices have been separated (see the Participants tab).
    pub has_speakers: bool,
}

/// Length of a recording, if it is still on disk and readable: WAV headers
/// directly, other formats from their container's frame count.
pub fn audio_duration_ms(path: &Path) -> Option<i64> {
    if let Ok(reader) = hound::WavReader::open(path) {
        let spec = reader.spec();
        if spec.sample_rate == 0 {
            return None;
        }
        // `duration()` counts frames: samples per channel.
        return Some(reader.duration() as i64 * 1000 / spec.sample_rate as i64);
    }
    use symphonia::core::{
        formats::FormatOptions, io::MediaSourceStream, meta::MetadataOptions, probe::Hint,
    };
    let file = std::fs::File::open(path).ok()?;
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            MediaSourceStream::new(Box::new(file), Default::default()),
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .ok()?;
    let params = &probed.format.default_track()?.codec_params;
    let (frames, rate) = (params.n_frames?, params.sample_rate?);
    (rate > 0).then(|| frames as i64 * 1000 / rate as i64)
}

/// The text the user got: the post-processed text when there is one.
fn final_text<'a>(transcription: &'a str, post_processed: Option<&'a str>) -> (&'a str, bool) {
    match post_processed {
        Some(text) if !text.trim().is_empty() => (text, true),
        _ => (transcription, false),
    }
}

pub(super) fn preview(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= PREVIEW_CHARS {
        flat
    } else {
        let cut: String = flat.chars().take(PREVIEW_CHARS).collect();
        format!("{}…", cut.trim_end())
    }
}

struct Row<'a> {
    entry_id: i64,
    timestamp: i64,
    file_name: &'a str,
    source_name: Option<&'a str>,
    transcription_text: &'a str,
    post_processed_text: Option<&'a str>,
    language: Option<&'a str>,
}

/// Write or refresh one entry's row. Entries with no text yet (a file still
/// being transcribed) are skipped until their text arrives.
fn upsert(conn: &Connection, recordings_dir: &Path, row: Row<'_>, overwrite: bool) -> Result<()> {
    let (text, post_processed) = final_text(row.transcription_text, row.post_processed_text);
    if text.trim().is_empty() {
        return Ok(());
    }
    let kind = if row.source_name.is_some() {
        "file"
    } else {
        "dictation"
    };
    let duration_ms = audio_duration_ms(&recordings_dir.join(row.file_name));
    let words = text.split_whitespace().count() as i64;
    let chars = text.chars().filter(|c| !c.is_whitespace()).count() as i64;

    let conflict = if overwrite {
        "DO UPDATE SET
            words = excluded.words,
            chars = excluded.chars,
            language = COALESCE(excluded.language, dashboard_events.language),
            post_processed = excluded.post_processed,
            preview = excluded.preview,
            text = excluded.text,
            file_name = excluded.file_name,
            source_name = excluded.source_name,
            duration_ms = COALESCE(excluded.duration_ms, dashboard_events.duration_ms)"
    } else {
        // A backfill only fills in what older versions of the log lacked.
        "DO UPDATE SET
            text = COALESCE(dashboard_events.text, excluded.text),
            file_name = COALESCE(dashboard_events.file_name, excluded.file_name),
            source_name = COALESCE(dashboard_events.source_name, excluded.source_name),
            duration_ms = COALESCE(dashboard_events.duration_ms, excluded.duration_ms)"
    };
    conn.execute(
        &format!(
            "INSERT INTO dashboard_events
                (entry_id, timestamp, kind, duration_ms, words, chars, language, post_processed,
                 preview, text, file_name, source_name)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(entry_id) {conflict}
             WHERE dashboard_events.deleted_at IS NULL"
        ),
        params![
            row.entry_id,
            row.timestamp,
            kind,
            duration_ms,
            words,
            chars,
            row.language,
            post_processed,
            preview(text),
            text.trim(),
            row.file_name,
            row.source_name,
        ],
    )?;
    Ok(())
}

fn record_entry(conn: &Connection, recordings_dir: &Path, entry: &HistoryEntry) -> Result<()> {
    upsert(
        conn,
        recordings_dir,
        Row {
            entry_id: entry.id,
            timestamp: entry.timestamp,
            file_name: &entry.file_name,
            source_name: entry.source_name.as_deref(),
            transcription_text: &entry.transcription_text,
            post_processed_text: entry.post_processed_text.as_deref(),
            language: entry.language.as_deref(),
        },
        true,
    )
}

/// Copy in whatever the history holds that the log doesn't have yet, so the
/// dashboard starts with the entries that already exist.
fn backfill(conn: &Connection, history_db: &Path, recordings_dir: &Path) -> Result<usize> {
    let history =
        Connection::open_with_flags(history_db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut stmt = history.prepare(
        "SELECT id, timestamp, file_name, source_name, transcription_text,
                post_processed_text, language
         FROM transcription_history",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, Option<String>>(5)?,
            r.get::<_, Option<String>>(6)?,
        ))
    })?;
    let mut count = 0;
    for row in rows {
        let (id, timestamp, file_name, source_name, text, post, language) = row?;
        upsert(
            conn,
            recordings_dir,
            Row {
                entry_id: id,
                timestamp,
                file_name: &file_name,
                source_name: source_name.as_deref(),
                transcription_text: &text,
                post_processed_text: post.as_deref(),
                language: language.as_deref(),
            },
            false,
        )?;
        count += 1;
    }
    Ok(count)
}

/// Start the log: import the existing history, then follow its updates.
/// Call once, after the history manager is set up.
pub fn init(app: &AppHandle) {
    let (db_path, (history_db, recordings_dir)) = match (db::path(app), history_paths(app)) {
        (Ok(db), Ok(history)) => (db, history),
        (Err(e), _) | (_, Err(e)) => {
            error!("Dashboard disabled: no app data directory: {e}");
            return;
        }
    };

    {
        let db_path = db_path.clone();
        let history_db = history_db.clone();
        let recordings_dir = recordings_dir.clone();
        std::thread::spawn(move || {
            match open(&db_path).and_then(|conn| backfill(&conn, &history_db, &recordings_dir)) {
                Ok(n) => info!("Dashboard log checked against {n} history entries"),
                Err(e) => warn!("Dashboard backfill failed: {e}"),
            }
        });
    }

    HistoryUpdatePayload::listen(app, move |event| {
        let result = open(&db_path).and_then(|conn| match &event.payload {
            HistoryUpdatePayload::Added { entry } | HistoryUpdatePayload::Updated { entry } => {
                record_entry(&conn, &recordings_dir, entry)
            }
            HistoryUpdatePayload::Deleted { id } => forget_text(&conn, *id),
            HistoryUpdatePayload::Toggled { .. } => Ok(()),
        });
        if let Err(e) = result {
            error!("Dashboard log update failed: {e}");
        } else {
            debug!("Dashboard log updated");
        }
    });
}

/// Every transcription in the log made at or after `since` (Unix seconds),
/// oldest first. `None` returns the whole log.
#[tauri::command]
#[specta::specta]
pub fn get_dashboard_events(
    app: AppHandle,
    since: Option<i64>,
) -> Result<Vec<DashboardEvent>, String> {
    let run = || -> Result<Vec<DashboardEvent>> {
        let conn = open(&db::path(&app)?)?;
        let mut stmt = conn.prepare(&format!(
            "SELECT entry_id, timestamp, kind, duration_ms, words, chars, language,
                    post_processed, preview, text, file_name, source_name,
                    entry_id IN (SELECT entry_id FROM speaker_runs)
                        AND entry_id NOT IN ({})
                 FROM dashboard_events
                 WHERE timestamp >= ?1
                 ORDER BY timestamp ASC",
            super::db::LOST_SEPARATIONS
        ))?;
        let rows = stmt.query_map(params![since.unwrap_or(i64::MIN)], |r| {
            Ok(DashboardEvent {
                entry_id: r.get(0)?,
                timestamp: r.get(1)?,
                kind: r.get(2)?,
                duration_ms: r.get(3)?,
                words: r.get(4)?,
                chars: r.get(5)?,
                language: r.get(6)?,
                post_processed: r.get(7)?,
                preview: r.get(8)?,
                text: r.get(9)?,
                file_name: r.get(10)?,
                source_name: r.get(11)?,
                has_speakers: r.get(12)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    };
    run().map_err(|e| e.to_string())
}

/// Delete a transcription and everything said in it, also one that Handy's
/// history no longer has. Its numbers stay.
#[tauri::command]
#[specta::specta]
pub async fn fork_delete_entry(app: AppHandle, entry_id: i64) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || super::sync::delete_entry(&app, entry_id))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

/// An entry deleted from Handy's history: keep its numbers for the
/// dashboard, but drop everything that holds what was said.
pub(super) fn forget_text(conn: &rusqlite::Connection, id: i64) -> anyhow::Result<()> {
    conn.execute(
        "DELETE FROM live_pieces WHERE file_name IN
         (SELECT file_name FROM dashboard_events WHERE entry_id = ?1
          UNION SELECT file_name || ?2 FROM dashboard_events WHERE entry_id = ?1)",
        params![id, super::live::sides::OWN],
    )?;
    conn.execute(
        "UPDATE dashboard_events
         SET preview = NULL, text = NULL, deleted_at = COALESCE(deleted_at, ?2)
         WHERE entry_id = ?1",
        params![id, chrono::Utc::now().timestamp()],
    )?;
    for table in [
        "speaker_segments",
        "speaker_names",
        "speaker_embeddings",
        "speaker_runs",
        "meeting_items",
        "refused_suggestions",
    ] {
        conn.execute(
            &format!("DELETE FROM {table} WHERE entry_id = ?1"),
            params![id],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn deleting_an_entry_drops_its_text_and_separated_lines() {
        let dir = tempfile::tempdir().unwrap();
        let conn = super::super::db::open(&dir.path().join("d.db")).unwrap();
        conn.execute_batch(
            "INSERT INTO dashboard_events
                 (entry_id, timestamp, kind, words, chars, preview, text, file_name)
               VALUES (5, 1, 'file', 3, 10, 'oi', 'oi tudo bem', 'call-1.wav');
             INSERT INTO live_pieces VALUES ('call-1.wav', 0, 9, 'm', 'os outros');
             INSERT INTO live_pieces VALUES ('call-1.wav#mic', 0, 9, 'm', 'eu');
             INSERT INTO speaker_runs VALUES (5, 1, 1, 1000);
             INSERT INTO speaker_segments VALUES (5, 0, 0, 1000, 0, 'oi tudo bem');
             INSERT INTO speaker_names VALUES (5, 0, 'Ana', 0);
             INSERT INTO speaker_embeddings VALUES (5, 0, x'00');",
        )
        .unwrap();
        forget_text(&conn, 5).unwrap();
        let (words, text): (i64, Option<String>) = conn
            .query_row(
                "SELECT words, text FROM dashboard_events WHERE entry_id = 5",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((words, text), (3, None));
        for table in [
            "speaker_runs",
            "speaker_segments",
            "speaker_names",
            "speaker_embeddings",
            "live_pieces",
        ] {
            let n: i64 = conn
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(n, 0, "{table}");
        }
    }
    use super::*;

    fn row<'a>(id: i64, text: &'a str, post: Option<&'a str>) -> Row<'a> {
        Row {
            entry_id: id,
            timestamp: 1_700_000_000 + id,
            file_name: "missing.wav",
            source_name: None,
            transcription_text: text,
            post_processed_text: post,
            language: Some("pt"),
        }
    }

    #[test]
    fn counts_words_of_the_final_text_and_skips_empty_entries() {
        let dir = tempfile::tempdir().unwrap();
        let conn = open(&dir.path().join("d.db")).unwrap();
        upsert(&conn, dir.path(), row(1, "olá mundo", None), true).unwrap();
        upsert(
            &conn,
            dir.path(),
            row(2, "um dois", Some("um dois três")),
            true,
        )
        .unwrap();
        upsert(&conn, dir.path(), row(3, "   ", None), true).unwrap();

        let words: Vec<(i64, i64, bool)> = conn
            .prepare(
                "SELECT entry_id, words, post_processed FROM dashboard_events ORDER BY entry_id",
            )
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert_eq!(words, vec![(1, 2, false), (2, 3, true)]);
    }

    #[test]
    fn backfill_does_not_overwrite_and_updates_do() {
        let dir = tempfile::tempdir().unwrap();
        let conn = open(&dir.path().join("d.db")).unwrap();
        upsert(&conn, dir.path(), row(1, "a b c", None), true).unwrap();
        upsert(&conn, dir.path(), row(1, "a", None), false).unwrap();
        let w: i64 = conn
            .query_row("SELECT words FROM dashboard_events", [], |r| r.get(0))
            .unwrap();
        assert_eq!(w, 3);
        upsert(&conn, dir.path(), row(1, "a", None), true).unwrap();
        let w: i64 = conn
            .query_row("SELECT words FROM dashboard_events", [], |r| r.get(0))
            .unwrap();
        assert_eq!(w, 1);
    }

    #[test]
    fn preview_is_flattened_and_cut() {
        assert_eq!(preview("a\n\n b"), "a b");
        let long = "x".repeat(300);
        assert_eq!(preview(&long).chars().count(), PREVIEW_CHARS + 1);
    }
}
