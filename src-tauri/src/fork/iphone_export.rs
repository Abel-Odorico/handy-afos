//! Keeps transcriptions as text files in a folder the iPhone can open: one
//! per file or separated recording and, if wanted, one per day of dictations.
//!
//! What was written is remembered by content hash. A file the user edited is
//! left alone, one they deleted or moved isn't written again, and deleting a
//! transcription in Handy deletes its untouched copy.

use anyhow::{bail, Result};
use chrono::{DateTime, Local};
use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tauri::AppHandle;

use super::db::{self, open};
use super::speakers::{self, SpeakerResult};

/// Stored instead of a hash once the user has edited the file.
const EDITED: &str = "edited";
const MAX_TITLE_CHARS: usize = 80;

struct Item {
    key: String,
    /// Without its extension.
    name: String,
    content: String,
}

struct Logged {
    entry_id: i64,
    timestamp: i64,
    duration_ms: Option<i64>,
    words: i64,
    text: Option<String>,
    source_name: Option<String>,
}

struct Labels {
    person: &'static str,
    people: &'static str,
    words: &'static str,
    dictations: &'static str,
    recording: &'static str,
    date: &'static str,
}

const PT: Labels = Labels {
    person: "Pessoa",
    people: "Participantes",
    words: "palavras",
    dictations: "Ditados",
    recording: "Gravação",
    date: "%d/%m/%Y %H:%M",
};
const EN: Labels = Labels {
    person: "Person",
    people: "Participants",
    words: "words",
    dictations: "Dictations",
    recording: "Recording",
    date: "%Y-%m-%d %H:%M",
};

fn local(timestamp: i64) -> DateTime<Local> {
    DateTime::from_timestamp(timestamp, 0)
        .unwrap_or_default()
        .with_timezone(&Local)
}

fn clock(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Safe as a file name on every system, and not too long.
fn safe_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let flat = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = flat.chars().take(MAX_TITLE_CHARS).collect();
    cut.trim_matches(['.', ' ']).to_string()
}

/// A file or a recording with separated voices, as its own text file. The
/// names of the people in it go in the file name, so a search finds them.
fn render(row: &Logged, text: &str, voices: Option<&SpeakerResult>, labels: &Labels) -> Item {
    let when = local(row.timestamp);
    let title = row
        .source_name
        .as_deref()
        .map(|n| {
            Path::new(n)
                .file_stem()
                .map_or_else(|| n.to_string(), |s| s.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| labels.recording.to_string());
    let person = |speaker: i32| {
        voices
            .and_then(|v| v.names.iter().find(|n| n.speaker == speaker))
            .map_or_else(
                || format!("{} {}", labels.person, speaker + 1),
                |n| n.name.clone(),
            )
    };

    let mut head = vec![when.format(labels.date).to_string()];
    head.extend(row.duration_ms.map(clock));
    head.push(format!("{} {}", row.words, labels.words));
    let mut content = format!("{title}\n{}\n", head.join(" · "));
    let mut name = format!("{} {}", when.format("%Y-%m-%d %Hh%M"), safe_name(&title));
    match voices.filter(|v| !v.segments.is_empty()) {
        Some(v) => {
            let mut everyone: Vec<String> = Vec::new();
            for s in &v.segments {
                let p = person(s.speaker);
                if !everyone.contains(&p) {
                    everyone.push(p);
                }
            }
            content.push_str(&format!("{}: {}\n", labels.people, everyone.join(", ")));
            for s in &v.segments {
                content.push_str(&format!(
                    "\n[{}] {}: {}\n",
                    clock(s.start_ms),
                    person(s.speaker),
                    s.text
                ));
            }
            let named: Vec<&str> = v.names.iter().map(|n| n.name.as_str()).collect();
            if !named.is_empty() {
                name.push_str(&format!(" ({})", safe_name(&named.join(", "))));
            }
        }
        None => content.push_str(&format!("\n{}\n", text.trim())),
    }
    Item {
        key: format!("entry:{}", row.entry_id),
        name,
        content,
    }
}

fn day_key(row: &Logged) -> String {
    format!("day:{}", local(row.timestamp).format("%Y-%m-%d"))
}

/// Everything to keep in the folder, and the keys of what was deleted in
/// Handy. `rows` are oldest first.
fn items(
    rows: &[Logged],
    voices_of: impl Fn(i64) -> Result<Option<SpeakerResult>>,
    dictations: bool,
    labels: &Labels,
) -> Result<(Vec<Item>, Vec<String>)> {
    let mut items: Vec<Item> = Vec::new();
    let mut gone: Vec<String> = Vec::new();
    for row in rows {
        let Some(text) = &row.text else {
            gone.push(format!("entry:{}", row.entry_id));
            gone.push(day_key(row));
            continue;
        };
        let voices = voices_of(row.entry_id)?;
        if row.source_name.is_some() || voices.is_some() {
            items.push(render(row, text, voices.as_ref(), labels));
        } else if dictations {
            let when = local(row.timestamp);
            let key = day_key(row);
            let line = format!("\n[{}] {}\n", when.format("%H:%M"), text.trim());
            match items.iter_mut().rev().find(|i| i.key == key) {
                Some(day) => day.content.push_str(&line),
                None => items.push(Item {
                    key,
                    name: format!("{} {}", when.format("%Y-%m-%d"), labels.dictations),
                    content: format!("{} {}\n{line}", labels.dictations, when.format("%Y-%m-%d")),
                }),
            }
        }
    }
    gone.retain(|key| !items.iter().any(|i| &i.key == key));
    if !dictations {
        // Turning dictations off keeps the days already saved, so a day only
        // goes once every dictation in it is deleted.
        gone.retain(|key| !rows.iter().any(|r| r.text.is_some() && &day_key(r) == key));
    }
    Ok((items, gone))
}

fn hash(content: &[u8]) -> String {
    Sha256::digest(content)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A path for `name` that no other file has.
fn free_path(folder: &Path, name: &str) -> PathBuf {
    let mut path = folder.join(format!("{name}.txt"));
    let mut n = 2;
    while path.exists() {
        path = folder.join(format!("{name} ({n}).txt"));
        n += 1;
    }
    path
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn remember(conn: &Connection, folder: &str, key: &str, file: &str, hash: &str) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO iphone_exports (folder, key, file_name, hash)
         VALUES (?1, ?2, ?3, ?4)",
        params![folder, key, file, hash],
    )?;
    Ok(())
}

/// Brings the folder up to date. `false` when a file has to come back from
/// iCloud first, so it should run again.
fn apply(conn: &Connection, folder: &Path, items: &[Item], gone: &[String]) -> Result<bool> {
    if !folder.is_dir() {
        bail!("The folder doesn't exist");
    }
    let id = folder.to_string_lossy().into_owned();
    let record = |key: &str| -> Result<Option<(String, String)>> {
        Ok(conn
            .query_row(
                "SELECT file_name, hash FROM iphone_exports WHERE folder = ?1 AND key = ?2",
                [&id, key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?)
    };
    let mut complete = true;
    // macOS 13 and older leave a placeholder where an evicted file was.
    let mut evicted = |file: &str| {
        let away = folder.join(format!(".{file}.icloud")).exists();
        if away {
            super::iphone::request_download(&folder.join(file));
            complete = false;
        }
        away
    };

    for item in items {
        let new_hash = hash(item.content.as_bytes());
        let Some((old_file, old_hash)) = record(&item.key)? else {
            let plain = folder.join(format!("{}.txt", item.name));
            let same = std::fs::read(&plain).is_ok_and(|c| hash(&c) == new_hash);
            let path = if same {
                plain
            } else {
                let path = free_path(folder, &item.name);
                std::fs::write(&path, &item.content)?;
                path
            };
            remember(conn, &id, &item.key, &file_name(&path), &new_hash)?;
            continue;
        };
        if old_hash == new_hash || old_hash == EDITED {
            continue;
        }
        let old_path = folder.join(&old_file);
        if evicted(&old_file) {
            continue;
        }
        if !old_path.exists() {
            // Deleted or moved by the user: respect that.
            remember(conn, &id, &item.key, &old_file, &new_hash)?;
            continue;
        }
        if hash(&std::fs::read(&old_path)?) != old_hash {
            remember(conn, &id, &item.key, &old_file, EDITED)?;
            continue;
        }
        // Keep the name unless it changed, ignoring an added " (2)".
        let stem = old_file.strip_suffix(".txt").unwrap_or(&old_file);
        let numbered = stem
            .strip_prefix(item.name.as_str())
            .and_then(|rest| rest.strip_prefix(" (")?.strip_suffix(')'))
            .is_some_and(|n| n.parse::<u32>().is_ok());
        let path = if stem == item.name || numbered {
            old_path
        } else {
            let path = free_path(folder, &item.name);
            std::fs::rename(&old_path, &path)?;
            // Remembered at once: if the write fails, it's still ours.
            remember(conn, &id, &item.key, &file_name(&path), &old_hash)?;
            path
        };
        std::fs::write(&path, &item.content)?;
        remember(conn, &id, &item.key, &file_name(&path), &new_hash)?;
    }

    for key in gone {
        let Some((file, old_hash)) = record(key)? else {
            continue;
        };
        if evicted(&file) {
            continue;
        }
        let path = folder.join(&file);
        if path.exists() && hash(&std::fs::read(&path)?) == old_hash {
            std::fs::remove_file(&path)?;
        }
        conn.execute(
            "DELETE FROM iphone_exports WHERE folder = ?1 AND key = ?2",
            [&id, key],
        )?;
    }
    Ok(complete)
}

pub fn sync(app: &AppHandle, folder: &Path, dictations: bool) -> Result<bool> {
    let db_path = db::path(app)?;
    let conn = open(&db_path)?;
    let rows = conn
        .prepare(
            "SELECT entry_id, timestamp, duration_ms, words, text, source_name
             FROM dashboard_events ORDER BY timestamp, entry_id",
        )?
        .query_map([], |r| {
            Ok(Logged {
                entry_id: r.get(0)?,
                timestamp: r.get(1)?,
                duration_ms: r.get(2)?,
                words: r.get(3)?,
                text: r.get(4)?,
                source_name: r.get(5)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let separated = conn
        .prepare("SELECT entry_id FROM speaker_runs")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<std::collections::HashSet<i64>>>()?;
    let voices_of = |id: i64| {
        if separated.contains(&id) {
            speakers::load(&db_path, id)
        } else {
            Ok(None)
        }
    };
    let labels = if super::iphone::portuguese(app) {
        &PT
    } else {
        &EN
    };
    let (items, gone) = items(&rows, voices_of, dictations, labels)?;
    apply(&conn, folder, &items, &gone)
}

#[cfg(test)]
mod tests {
    use super::super::speakers::{SpeakerName, SpeakerSegment};
    use super::*;

    fn row(entry_id: i64, text: Option<&str>, source: Option<&str>) -> Logged {
        Logged {
            entry_id,
            timestamp: 1_790_000_000 + entry_id,
            duration_ms: Some(247_000),
            words: 2,
            text: text.map(Into::into),
            source_name: source.map(Into::into),
        }
    }

    fn voices(name: Option<&str>) -> SpeakerResult {
        let seg = |speaker, start_ms, text: &str| SpeakerSegment {
            start_ms,
            end_ms: start_ms + 1000,
            speaker,
            text: text.into(),
        };
        SpeakerResult {
            entry_id: 1,
            created_at: 0,
            num_speakers: 2,
            duration_ms: 247_000,
            segments: vec![seg(0, 0, "Bom dia."), seg(1, 65_000, "Oi!")],
            names: name
                .map(|n| SpeakerName {
                    speaker: 1,
                    name: n.into(),
                    recognized: false,
                })
                .into_iter()
                .collect(),
        }
    }

    fn files(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_recording_shows_who_said_what() {
        let item = render(
            &row(1, Some("x"), Some("Reunião: João/Ana.m4a")),
            "x",
            Some(&voices(Some("Marina"))),
            &PT,
        );
        assert!(item.name.ends_with("Reunião João Ana (Marina)") || item.name.contains("(Marina)"));
        assert!(!item.name.contains(['/', ':']));
        assert!(item.content.contains("Participantes: Pessoa 1, Marina"));
        assert!(item.content.contains("[1:05] Marina: Oi!"));
        assert!(item.content.contains("4:07 · 2 palavras"));
    }

    #[test]
    fn dictations_are_opt_in_and_grouped_by_day() {
        let rows = [
            row(1, Some("um"), None),
            row(2, Some("dois"), None),
            row(3, Some("arquivo"), Some("a.m4a")),
        ];
        let none = |_| Ok(None);
        assert_eq!(items(&rows, none, false, &PT).unwrap().0.len(), 1);
        let (all, _) = items(&rows, none, true, &PT).unwrap();
        assert_eq!(all.len(), 2);
        assert!(all[0].content.contains("um") && all[0].content.contains("dois"));
    }

    #[test]
    fn the_folder_follows_handy_but_respects_the_users_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let conn = open(&tmp.path().join("d.db")).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let go = |rows: &[Logged], v: Option<SpeakerResult>| {
            let (i, g) = items(rows, |_| Ok(v.clone()), false, &PT).unwrap();
            assert!(apply(&conn, dir.path(), &i, &g).unwrap());
        };
        let one = [row(1, Some("oi"), Some("Nota.m4a"))];
        go(&one, None);
        go(&one, None);
        assert_eq!(files(dir.path()).len(), 1);

        // Naming a voice renames and rewrites the same file.
        go(&one, Some(voices(Some("Ana"))));
        let names = files(dir.path());
        assert_eq!(names.len(), 1);
        assert!(names[0].contains("(Ana)"));

        // Edited on the iPhone: left alone, even when deleted in Handy.
        let path = dir.path().join(&names[0]);
        std::fs::write(&path, "minhas notas").unwrap();
        go(&one, Some(voices(Some("Bia"))));
        go(&[row(1, None, Some("Nota.m4a"))], None);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "minhas notas");

        // Deleted by the user: not written again.
        std::fs::remove_file(&path).unwrap();
        let two = [row(2, Some("oi"), Some("Outra.m4a"))];
        go(&two, None);
        std::fs::remove_file(dir.path().join(&files(dir.path())[0])).unwrap();
        go(&two, Some(voices(Some("Ana"))));
        assert!(files(dir.path()).is_empty());

        // Deleted in Handy: its untouched copy goes too.
        go(&[row(3, Some("oi"), Some("Fim.m4a"))], None);
        assert_eq!(files(dir.path()).len(), 1);
        go(&[row(3, None, Some("Fim.m4a"))], None);
        assert!(files(dir.path()).is_empty());
    }

    #[test]
    fn never_overwrites_someone_elses_file() {
        let tmp = tempfile::tempdir().unwrap();
        let conn = open(&tmp.path().join("d.db")).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let rows = [row(1, Some("oi"), Some("Nota.m4a"))];
        let (i, g) = items(&rows, |_| Ok(None), false, &PT).unwrap();
        let taken = dir.path().join(format!("{}.txt", i[0].name));
        std::fs::write(&taken, "outro").unwrap();
        apply(&conn, dir.path(), &i, &g).unwrap();
        assert_eq!(std::fs::read_to_string(&taken).unwrap(), "outro");
        assert_eq!(files(dir.path()).len(), 2);
    }
}
