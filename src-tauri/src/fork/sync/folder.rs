//! The folder two computers sync through.
//!
//! ```text
//! <folder>/<computer>/changes/<time>-<random>.jsonl   what changed
//!                    /audio/<conversation>.<ext>      recordings, if wanted
//! ```
//!
//! A computer only ever writes inside its own subfolder, and a file never
//! changes once written. So there is nothing for iCloud Drive, or whatever
//! carries the folder, to have a conflict about.

use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};

use super::super::iphone::{is_dataless, placeholder_target, request_download};
use super::items::{self, Item};

const CHANGES: &str = "changes";
const AUDIO: &str = "audio";
const EXTENSION: &str = ".jsonl";
/// Raised when older versions could misread the files.
const FORMAT: u32 = 1;
/// Files are split around this size, so one bad upload doesn't hold all.
const MAX_FILE_BYTES: usize = 4 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct Header {
    format: u32,
}

/// The last line, so a file cut short is noticed.
#[derive(Serialize, Deserialize)]
struct Footer {
    end: usize,
}

/// A file of changes, by `<computer>/<file>`.
#[derive(Debug, Default)]
pub struct Listing {
    pub files: HashSet<String>,
    /// Of those, the ones whose contents are on this computer.
    ready: Vec<String>,
    /// Still arriving from the cloud.
    pub waiting: u32,
    /// Each computer with the time of its last change, in milliseconds.
    pub computers: Vec<(String, i64)>,
}

fn random() -> u32 {
    std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish() as u32
}

/// `Mac de Abel` as a folder name no other computer has.
pub fn new_computer(name: &str) -> String {
    let clean: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || " -_'’".contains(*c))
        .take(40)
        .collect();
    let clean = clean.trim();
    let clean = if clean.is_empty() { "Handy" } else { clean };
    format!("{clean} {:08x}", random())
}

/// The name inside a folder made by [`new_computer`].
pub fn display_name(computer: &str) -> &str {
    computer.rsplit_once(' ').map_or(computer, |(name, _)| name)
}

fn dir_names(dir: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        names.push(entry?.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    Ok(names)
}

/// Whether the file is here; if it's only in iCloud, asks for it.
fn is_here(path: &Path, only_placeholder: bool) -> bool {
    if only_placeholder || fs::metadata(path).is_ok_and(|m| is_dataless(&m)) {
        request_download(path);
        return false;
    }
    true
}

/// Lists the changes, asking the cloud for those `wanted` that aren't here.
pub fn list(folder: &Path, wanted: impl Fn(&str) -> bool) -> Result<Listing> {
    let mut listing = Listing::default();
    for computer in dir_names(folder)? {
        let dir = folder.join(&computer).join(CHANGES);
        if computer.starts_with('.') || !dir.is_dir() {
            continue;
        }
        let mut last = 0;
        for file in dir_names(&dir)? {
            let evicted = placeholder_target(&file);
            let name = evicted.unwrap_or(&file);
            if name.starts_with('.') || !name.ends_with(EXTENSION) {
                continue;
            }
            let time = name.split('-').next().and_then(|t| t.parse().ok());
            last = last.max(time.unwrap_or(0));
            let id = format!("{computer}/{name}");
            if wanted(&id) {
                if is_here(&dir.join(name), evicted.is_some()) {
                    listing.ready.push(id.clone());
                } else {
                    listing.waiting += 1;
                }
            }
            listing.files.insert(id);
        }
        listing.computers.push((computer, last));
    }
    Ok(listing)
}

fn change_path(folder: &Path, id: &str) -> Option<PathBuf> {
    let (computer, file) = id.split_once('/')?;
    Some(folder.join(computer).join(CHANGES).join(file))
}

fn parse(text: &str) -> Result<Vec<Item>> {
    let mut lines = text.lines();
    let header: Header = serde_json::from_str(lines.next().unwrap_or_default())?;
    if header.format > FORMAT {
        bail!("newer_version");
    }
    let lines: Vec<&str> = lines.collect();
    let Some((footer, lines)) = lines.split_last() else {
        bail!("incomplete");
    };
    let footer: Footer = serde_json::from_str(footer).context("incomplete")?;
    if footer.end != lines.len() {
        bail!("incomplete");
    }
    lines
        .iter()
        .map(|line| Ok(serde_json::from_str(line)?))
        .collect()
}

/// What the ready files say, and the files that were read whole. One that
/// can't be read is left for the next time; the second value says why.
pub type Read = (Vec<(String, Vec<Item>)>, Option<String>);

pub fn read(folder: &Path, listing: &Listing) -> Read {
    let (mut read, mut problem) = (Vec::new(), None);
    for id in &listing.ready {
        let Some(path) = change_path(folder, id) else {
            continue;
        };
        let items = fs::read_to_string(&path)
            .map_err(anyhow::Error::from)
            .and_then(|text| parse(&text));
        match items {
            Ok(items) => read.push((id.clone(), items)),
            Err(e) => {
                log::warn!("Sync file {id} not read: {e}");
                let newer = e.to_string() == "newer_version";
                if newer || problem.is_none() {
                    problem = Some(if newer {
                        "newer_version"
                    } else {
                        "unreadable_file"
                    });
                }
            }
        }
    }
    (read, problem.map(str::to_string))
}

/// Writes under a hidden name first, so that no one sees half a file.
fn write_whole(path: &Path, write: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    let dir = path.parent().context("no parent folder")?;
    fs::create_dir_all(dir)?;
    let partial = dir.join(format!(".writing-{:08x}", random()));
    let result = write(&partial).and_then(|_| Ok(fs::rename(&partial, path)?));
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result
}

/// Writes items as new files of `computer`; returns the files' ids.
pub fn write(folder: &Path, computer: &str, items: &[Item], now: i64) -> Result<Vec<String>> {
    let (mut ids, mut start) = (Vec::new(), 0);
    while start < items.len() {
        let mut body = serde_json::to_string(&Header { format: FORMAT })? + "\n";
        let mut count = 0;
        while start + count < items.len() && (count == 0 || body.len() < MAX_FILE_BYTES) {
            body.push_str(&serde_json::to_string(&items[start + count])?);
            body.push('\n');
            count += 1;
        }
        body.push_str(&serde_json::to_string(&Footer { end: count })?);
        let id = format!("{computer}/{now:013}-{:08x}{EXTENSION}", random());
        let path = change_path(folder, &id).context("bad file name")?;
        write_whole(&path, |partial| {
            let mut file = fs::File::create(partial)?;
            file.write_all(body.as_bytes())?;
            Ok(file.sync_all()?)
        })?;
        ids.push(id);
        start += count;
    }
    Ok(ids)
}

pub fn remove_change(folder: &Path, id: &str) -> Result<()> {
    if let Some(path) = change_path(folder, id) {
        fs::remove_file(path)?;
    }
    Ok(())
}

// ---- Recordings ---------------------------------------------------------

struct Audio {
    computer: String,
    file: String,
    here: bool,
}

/// The recordings in the folder, by conversation.
fn list_audio(folder: &Path) -> Result<HashMap<String, Audio>> {
    let mut found = HashMap::new();
    for computer in dir_names(folder)? {
        let dir = folder.join(&computer).join(AUDIO);
        if computer.starts_with('.') || !dir.is_dir() {
            continue;
        }
        for name in dir_names(&dir)? {
            let evicted = placeholder_target(&name);
            let file = evicted.unwrap_or(&name).to_string();
            if file.starts_with('.') {
                continue;
            }
            let uid = file.split('.').next().unwrap_or_default().to_string();
            let audio = Audio {
                computer: computer.clone(),
                here: evicted.is_none(),
                file,
            };
            found.insert(uid, audio);
        }
    }
    Ok(found)
}

struct Recording {
    uid: String,
    entry_id: i64,
    file_name: Option<String>,
    deleted: bool,
}

/// Transcribed files and calls. Handy deletes the recordings of dictations
/// after a few, so those stay out.
fn recordings(conn: &Connection) -> Result<Vec<Recording>> {
    Ok(conn
        .prepare(
            "SELECT s.uid, e.entry_id, e.file_name, e.deleted_at IS NOT NULL
             FROM dashboard_events e JOIN sync_entries s ON s.entry_id = e.entry_id
             WHERE e.kind = 'file'",
        )?
        .query_map([], |r| {
            Ok(Recording {
                uid: r.get(0)?,
                entry_id: r.get(1)?,
                file_name: r.get(2)?,
                deleted: r.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

/// Bytes of the recordings that syncing them would send.
pub fn audio_bytes(conn: &Connection, dir: &Path) -> Result<u64> {
    Ok(recordings(conn)?
        .iter()
        .filter(|r| !r.deleted)
        .filter_map(|r| r.file_name.as_ref())
        .filter_map(|f| fs::metadata(dir.join(f)).ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum())
}

/// Removes this computer's copies of deleted conversations; if `copy`, also
/// brings the recordings missing here and, if `send`, takes the ones missing
/// there. Returns whether any arrived.
pub fn sync_audio(
    conn: &Connection,
    folder: &Path,
    computer: &str,
    dir: &Path,
    (copy, send): (bool, bool),
) -> Result<bool> {
    let there = list_audio(folder)?;
    let mut arrived = false;
    for r in recordings(conn)? {
        let audio = there.get(&r.uid);
        let path = |a: &Audio| folder.join(&a.computer).join(AUDIO).join(&a.file);
        if r.deleted {
            if let Some(a) = audio.filter(|a| a.computer == computer) {
                fs::remove_file(path(a))?;
            }
            continue;
        }
        if !copy {
            continue;
        }
        let local = r.file_name.as_ref().map(|f| dir.join(f));
        let has_local = local.as_ref().is_some_and(|p| p.is_file());
        match (audio, local) {
            // Only for conversations that came from another computer.
            (Some(a), _) if !has_local && r.entry_id < 0 => {
                let source = path(a);
                if !is_here(&source, !a.here) {
                    continue;
                }
                let name = format!("sync-{}", a.file);
                write_whole(&dir.join(&name), |partial| {
                    fs::copy(&source, partial)?;
                    Ok(())
                })?;
                conn.execute(
                    "UPDATE dashboard_events SET file_name = ?2 WHERE entry_id = ?1",
                    params![r.entry_id, name],
                )?;
                arrived = true;
            }
            (None, Some(local)) if has_local && send => {
                let ext = local.extension().and_then(|e| e.to_str()).unwrap_or("wav");
                let target = folder
                    .join(computer)
                    .join(AUDIO)
                    .join(format!("{}.{ext}", r.uid));
                write_whole(&target, |partial| {
                    fs::copy(&local, partial)?;
                    Ok(())
                })?;
            }
            _ => {}
        }
    }
    Ok(arrived)
}

// ---- Which files were read and written ----------------------------------

pub fn files_seen(conn: &Connection) -> Result<HashMap<String, Option<i64>>> {
    Ok(conn
        .prepare("SELECT name, obsolete_at FROM sync_files")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn mark_seen(conn: &Connection, id: &str) -> Result<()> {
    conn.execute("INSERT OR IGNORE INTO sync_files (name) VALUES (?1)", [id])?;
    Ok(())
}

pub fn forget_file(conn: &Connection, id: &str) -> Result<()> {
    conn.execute("DELETE FROM sync_files WHERE name = ?1", [id])?;
    Ok(())
}

/// Starts over with a folder: reads all of it and sends what it lacks.
pub fn start_over(conn: &Connection) -> Result<()> {
    conn.execute("DELETE FROM sync_files", [])?;
    items::mark_all_unsent(conn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_cut_short_or_from_the_future_is_not_read() {
        let dir = tempfile::tempdir().unwrap();
        let items: Vec<Item> = (0..3)
            .map(|i| Item {
                key: format!("word/{i}"),
                version: i,
                value: Some(serde_json::json!(true)),
            })
            .collect();
        let ids = write(dir.path(), "Mac 1", &items, 5).unwrap();
        let path = change_path(dir.path(), &ids[0]).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(parse(&text).unwrap(), items);
        let lines: Vec<&str> = text.lines().collect();
        assert!(parse(&lines[..lines.len() - 1].join("\n")).is_err());
        assert!(parse(&text[..text.len() / 2]).is_err());
        assert!(parse("").is_err());
        assert_eq!(
            parse("{\"format\":2}\n{\"end\":0}")
                .unwrap_err()
                .to_string(),
            "newer_version"
        );
    }

    #[test]
    fn a_computers_name_makes_a_safe_folder() {
        let made = new_computer("MacBook/Air: do Abel");
        assert_eq!(display_name(&made), "MacBookAir do Abel");
        assert_ne!(made, new_computer("MacBook/Air: do Abel"));
        assert_eq!(display_name(&new_computer("//")), "Handy");
    }
}
