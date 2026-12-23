//! Using Handy together with an iPhone, through two folders in iCloud Drive.
//! Both directions are off until the user turns them on.
//!
//! - **In:** audio files that show up in the watched folder (a Voice Memo
//!   saved with "Save to Files") are transcribed like any other file, one at a
//!   time, and then have their voices separated. Originals are never touched.
//! - **Out:** transcriptions are kept as text files in another folder; see
//!   [`super::iphone_export`].
//!
//! One background thread does all of it. It polls rather than watching for
//! file-system events: listing one small folder is cheap, and iCloud files
//! can change state (evicted, downloading) without a useful event.

use anyhow::{bail, Result};
use log::{info, warn};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};
use tauri::{AppHandle, Emitter, Manager};
use tauri_specta::Event;

use super::db::{self, open};
use super::{iphone_export, speakers};
use crate::managers::history::{HistoryManager, HistoryUpdatePayload};
use crate::managers::transcription_jobs::{
    TranscriptionJob, TranscriptionJobManager, TranscriptionJobStatus,
};
use crate::notices::{self, Notice, NoticeCode, NoticeSource};

/// Tells the UI to read the status again.
const CHANGED_EVENT: &str = "fork-iphone-changed";
/// This computer's folders. Kept out of `dashboard.db` and of data exports,
/// so a second Mac doesn't start watching the same folder by itself.
pub const CONFIG_FILE: &str = "iphone.json";

const POLL: Duration = Duration::from_secs(15);
/// A file must keep its size and date for this long before it is read.
const SETTLE: Duration = Duration::from_secs(10);
/// Lets Handy finish starting before unfinished work is picked up.
const STARTUP_DELAY: Duration = Duration::from_secs(10);
/// Times a file may be interrupted by Handy closing before it is given up on,
/// so one that crashes Handy can't do so at every start.
const MAX_ATTEMPTS: i64 = 3;

const AUDIO_EXTENSIONS: &[&str] = &[
    "m4a", "qta", "mp3", "wav", "aac", "caf", "aif", "aiff", "mp4", "mov", "m4b", "ogg", "opus",
    "flac", "amr", "3gp", "webm",
];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(default)]
pub struct IphoneConfig {
    pub watch_enabled: bool,
    pub watch_folder: Option<String>,
    pub export_enabled: bool,
    pub export_folder: Option<String>,
    /// Also save dictations, one file per day.
    pub export_dictations: bool,
}

/// An audio file found in the watched folder.
#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct IphoneFile {
    pub id: i64,
    pub name: String,
    /// `"reading"`, `"transcribing"`, `"separating"`, `"done"`, `"failed"` or
    /// `"cancelled"`.
    pub status: String,
    /// Why it failed; on a `"done"` file, why its voices weren't separated.
    pub error: Option<String>,
    pub entry_id: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct IphoneStatus {
    pub config: IphoneConfig,
    /// Whether iCloud Drive is on, so folders can be suggested in it.
    pub icloud_available: bool,
    /// The latest files, newest first.
    pub files: Vec<IphoneFile>,
    /// Files still arriving from iCloud.
    pub waiting: u32,
    /// `"folder_missing"`, `"no_model"` or a system error.
    pub watch_problem: Option<String>,
    pub export_problem: Option<String>,
    /// Text files kept in the export folder.
    pub exported: u32,
}

#[derive(Default)]
struct Live {
    waiting: u32,
    watch_problem: Option<String>,
    export_problem: Option<String>,
}

static LIVE: Mutex<Live> = Mutex::new(Live {
    waiting: 0,
    watch_problem: None,
    export_problem: None,
});
static WAKE: OnceLock<Sender<()>> = OnceLock::new();
static EXPORT_DIRTY: AtomicBool = AtomicBool::new(true);
/// Held while a file becomes a history entry, so the end of a job that fails
/// at once can't be handled before its entry id is stored.
static INGEST: Mutex<()> = Mutex::new(());

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|p| p.into_inner())
}

fn wake() {
    if let Some(tx) = WAKE.get() {
        let _ = tx.send(());
    }
}

/// Something that shows in the exported text files changed.
pub fn mark_dirty() {
    EXPORT_DIRTY.store(true, Ordering::Release);
    wake();
}

fn changed(app: &AppHandle) {
    let _ = app.emit(CHANGED_EVENT, ());
}

fn config_path(app: &AppHandle) -> Result<PathBuf> {
    Ok(crate::portable::app_data_dir(app)?.join(CONFIG_FILE))
}

fn load_config(app: &AppHandle) -> Result<IphoneConfig> {
    match std::fs::read(config_path(app)?) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(IphoneConfig::default()),
        Err(e) => Err(e.into()),
    }
}

/// iCloud Drive's folder on a Mac, when iCloud Drive is on.
pub(super) fn icloud_drive(app: &AppHandle) -> Option<PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let dir = app
        .path()
        .home_dir()
        .ok()?
        .join("Library/Mobile Documents/com~apple~CloudDocs");
    dir.is_dir().then_some(dir)
}

pub(super) fn portuguese(app: &AppHandle) -> bool {
    crate::settings::get_settings(app)
        .app_language
        .starts_with("pt")
}

/// `iCloud Drive/Handy/<name>`, created if needed.
pub(super) fn suggested_folder(app: &AppHandle, pt: &str, en: &str) -> Result<String> {
    let Some(drive) = icloud_drive(app) else {
        bail!("no_icloud");
    };
    let dir = drive
        .join("Handy")
        .join(if portuguese(app) { pt } else { en });
    std::fs::create_dir_all(&dir)?;
    Ok(dir.to_string_lossy().into_owned())
}

// ---- Files not on this Mac yet ------------------------------------------

/// The real name behind an older macOS placeholder, `.Name.m4a.icloud`.
pub(super) fn placeholder_target(name: &str) -> Option<&str> {
    name.strip_prefix('.')?.strip_suffix(".icloud")
}

/// Whether the file's contents are only in iCloud (macOS 14 and later keep
/// such a file under its own name, without data).
#[cfg(target_os = "macos")]
pub(super) fn is_dataless(meta: &std::fs::Metadata) -> bool {
    use std::os::macos::fs::MetadataExt;
    const SF_DATALESS: u32 = 0x4000_0000;
    meta.st_flags() & SF_DATALESS != 0
}

#[cfg(not(target_os = "macos"))]
pub(super) fn is_dataless(_: &std::fs::Metadata) -> bool {
    false
}

/// Asks iCloud to bring the file to this Mac; returns right away.
#[cfg(target_os = "macos")]
pub(super) fn request_download(path: &Path) {
    use objc2_foundation::{NSFileManager, NSString, NSURL};
    objc2::rc::autoreleasepool(|_| {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        if let Err(e) =
            NSFileManager::defaultManager().startDownloadingUbiquitousItemAtURL_error(&url)
        {
            warn!("iCloud download of {} not started: {e}", path.display());
        }
    });
}

#[cfg(not(target_os = "macos"))]
pub(super) fn request_download(_: &Path) {}

// ---- Finding new files --------------------------------------------------

/// When a file was first seen with this size and date.
type Seen = HashMap<String, (u64, SystemTime, Instant)>;

#[derive(Debug, PartialEq)]
struct Found {
    path: PathBuf,
    name: String,
    size: u64,
}

fn is_audio(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| AUDIO_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// The oldest new file that is ready to read, and how many are still on
/// their way. Files not on this Mac are asked for.
fn scan(
    conn: &Connection,
    folder: &Path,
    seen: &mut Seen,
    settle: Duration,
) -> Result<(Option<Found>, u32)> {
    let mut ready: Option<(SystemTime, Found)> = None;
    let mut waiting = 0;
    let mut present = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if let Some(name) = placeholder_target(&file_name).filter(|n| is_audio(n)) {
            // Its size isn't known, so go by name.
            let known: bool = conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM iphone_files WHERE name = ?1 AND status != 'again')",
                [name],
                |r| r.get(0),
            )?;
            if !known {
                request_download(&folder.join(name));
                waiting += 1;
            }
            continue;
        }
        if file_name.starts_with('.') || !is_audio(&file_name) {
            continue;
        }
        let Ok(meta) = std::fs::metadata(entry.path()) else {
            continue; // gone since the listing
        };
        if !meta.is_file() || meta.len() == 0 {
            continue;
        }
        let known: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM iphone_files
                            WHERE name = ?1 AND size = ?2 AND status != 'again')",
            params![file_name, meta.len() as i64],
            |r| r.get(0),
        )?;
        if known {
            continue;
        }
        if is_dataless(&meta) {
            request_download(&entry.path());
            waiting += 1;
            continue;
        }
        let modified = meta.modified()?;
        present.push(file_name.clone());
        let first = match seen.get(&file_name) {
            Some((size, date, at)) if *size == meta.len() && *date == modified => *at,
            _ => {
                let now = Instant::now();
                seen.insert(file_name.clone(), (meta.len(), modified, now));
                now
            }
        };
        if first.elapsed() < settle {
            waiting += 1;
            continue;
        }
        if ready.as_ref().is_none_or(|(date, _)| modified < *date) {
            let found = Found {
                path: entry.path(),
                name: file_name,
                size: meta.len(),
            };
            ready = Some((modified, found));
        }
    }
    seen.retain(|name, _| present.contains(name));
    Ok((ready.map(|(_, found)| found), waiting))
}

// ---- One file, from audio to separated voices ---------------------------

fn set_status(conn: &Connection, id: i64, status: &str, error: Option<&str>) -> Result<()> {
    conn.execute(
        "UPDATE iphone_files SET status = ?2, error = ?3 WHERE id = ?1",
        params![id, status, error],
    )?;
    Ok(())
}

/// Converts with macOS's own decoder what Handy can't read, such as the
/// spatial audio of newer iPhones.
#[cfg(target_os = "macos")]
fn convert(path: &Path, dir: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let out = dir.join(format!("{stem}.wav"));
    let result = std::process::Command::new("/usr/bin/afconvert")
        .args(["-f", "WAVE", "-d", "LEI16@16000", "-c", "1"])
        .arg(path)
        .arg(&out)
        .output()?;
    if !result.status.success() {
        bail!("{}", String::from_utf8_lossy(&result.stderr).trim());
    }
    Ok(out)
}

#[cfg(not(target_os = "macos"))]
fn convert(_: &Path, _: &Path) -> Result<PathBuf> {
    bail!("Only available on macOS")
}

fn queue_file(app: &AppHandle, path: &Path) -> Result<i64> {
    let jobs = app.state::<Arc<TranscriptionJobManager>>();
    let first_error = match jobs.transcribe_file(path.to_path_buf()) {
        Ok(entry) => return Ok(entry.id),
        Err(e) => e,
    };
    let dir = std::env::temp_dir().join(format!("handy-iphone-{}", std::process::id()));
    let result = convert(path, &dir).and_then(|wav| jobs.transcribe_file(wav));
    let _ = std::fs::remove_dir_all(&dir);
    match result {
        Ok(entry) => Ok(entry.id),
        Err(e) => {
            warn!("Converting {} didn't help: {e}", path.display());
            Err(first_error)
        }
    }
}

fn ingest(app: &AppHandle, conn: &Connection, found: &Found) -> Result<()> {
    let _guard = lock(&INGEST);
    conn.execute(
        "INSERT INTO iphone_files (name, size, found_at, status, attempts)
         VALUES (?1, ?2, ?3, 'reading', 1)
         ON CONFLICT(name, size) DO UPDATE SET status = 'reading', error = NULL",
        params![
            found.name,
            found.size as i64,
            chrono::Utc::now().timestamp()
        ],
    )?;
    let id: i64 = conn.query_row(
        "SELECT id FROM iphone_files WHERE name = ?1 AND size = ?2",
        params![found.name, found.size as i64],
        |r| r.get(0),
    )?;
    changed(app);
    info!("New file in the watched folder ({} bytes)", found.size);
    match queue_file(app, &found.path) {
        Ok(entry_id) => {
            conn.execute(
                "UPDATE iphone_files SET status = 'transcribing', entry_id = ?2 WHERE id = ?1",
                params![id, entry_id],
            )?;
        }
        Err(e) => {
            set_status(conn, id, "failed", Some(&e.to_string()))?;
            notices::raise(
                app,
                Notice::new(NoticeCode::FileTranscriptionFailed, NoticeSource::File)
                    .with_detail(e.to_string()),
            );
        }
    }
    changed(app);
    Ok(())
}

/// The next status of a file whose transcription ended.
fn after_job(status: &TranscriptionJobStatus, has_text: bool) -> (&'static str, Option<&str>) {
    match status {
        TranscriptionJobStatus::Failed { error } => ("failed", Some(error)),
        _ if has_text => ("separating", None),
        _ => ("cancelled", None),
    }
}

fn entry_text(app: &AppHandle, entry_id: i64) -> Result<Option<String>> {
    let hm = app.state::<Arc<HistoryManager>>();
    let entry = tauri::async_runtime::block_on(hm.get_entry_by_id(entry_id))?;
    Ok(entry.map(|e| e.transcription_text))
}

fn job_ended(app: &AppHandle, job: &TranscriptionJob) -> Result<()> {
    let _guard = lock(&INGEST);
    let conn = open(&db::path(app)?)?;
    // A failed file may also be tried again from History.
    let id: Option<i64> = conn
        .query_row(
            "SELECT id FROM iphone_files
             WHERE entry_id = ?1 AND status IN ('transcribing', 'failed', 'cancelled')",
            [job.entry_id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(id) = id else { return Ok(()) };
    let has_text = entry_text(app, job.entry_id)?.is_some_and(|t| !t.trim().is_empty());
    let (status, error) = after_job(&job.status, has_text);
    set_status(&conn, id, status, error)?;
    changed(app);
    wake();
    Ok(())
}

/// Picks up what Handy closing interrupted.
fn resume(app: &AppHandle, conn: &Connection) -> Result<()> {
    conn.execute(
        "UPDATE iphone_files SET attempts = attempts + 1
         WHERE status IN ('reading', 'transcribing', 'separating')",
        [],
    )?;
    give_up(conn)?;
    let rows = conn
        .prepare("SELECT id FROM iphone_files WHERE status IN ('reading', 'transcribing')")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<i64>>>()?;
    for id in rows {
        retry(app, conn, id)?;
    }
    Ok(())
}

fn give_up(conn: &Connection) -> Result<()> {
    conn.execute(
        "UPDATE iphone_files SET error = 'interrupted',
            status = CASE status WHEN 'separating' THEN 'done' ELSE 'failed' END
         WHERE status IN ('reading', 'transcribing', 'separating') AND attempts > ?1",
        [MAX_ATTEMPTS],
    )?;
    Ok(())
}

/// Runs a file again from wherever it stopped.
fn retry(app: &AppHandle, conn: &Connection, id: i64) -> Result<()> {
    let entry_id: Option<i64> = conn.query_row(
        "SELECT entry_id FROM iphone_files WHERE id = ?1",
        [id],
        |r| r.get(0),
    )?;
    let text = match entry_id {
        Some(entry) => entry_text(app, entry)?,
        None => None,
    };
    match (entry_id, text) {
        (Some(_), Some(text)) if !text.trim().is_empty() => {
            set_status(conn, id, "separating", None)?
        }
        (Some(entry), Some(_)) => {
            set_status(conn, id, "transcribing", None)?;
            app.state::<Arc<TranscriptionJobManager>>().retry(entry);
        }
        // Never reached History, or was deleted from it: the scan takes
        // 'again' as new, while the row keeps its count of attempts.
        _ => {
            conn.execute(
                "UPDATE iphone_files SET status = 'again', error = NULL, entry_id = NULL
                 WHERE id = ?1",
                [id],
            )?;
        }
    }
    Ok(())
}

fn separate(app: &AppHandle, conn: &Connection, id: i64, entry_id: i64) -> Result<()> {
    if !speakers::fork_speakers_available() {
        return set_status(conn, id, "done", None);
    }
    if speakers::is_busy() {
        return Ok(()); // the user is separating another one; next round
    }
    changed(app);
    let error = speakers::run(app, entry_id, None).err();
    if let Some(e) = &error {
        warn!("Voices of history entry {entry_id} not separated: {e}");
    }
    set_status(conn, id, "done", error.map(|e| e.to_string()).as_deref())?;
    changed(app);
    wake(); // on to the next file
    Ok(())
}

fn watch_step(app: &AppHandle, config: &IphoneConfig, seen: &mut Seen) -> Result<()> {
    let conn = open(&db::path(app)?)?;
    // Finish the file under way first, even if the folder was just turned off.
    let active: Option<(i64, String, Option<i64>)> = conn
        .query_row(
            "SELECT id, status, entry_id FROM iphone_files
             WHERE status IN ('transcribing', 'separating') ORDER BY id LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    match active {
        Some((id, status, Some(entry_id))) if status == "separating" => {
            return separate(app, &conn, id, entry_id)
        }
        Some(_) => return Ok(()),
        None => {}
    }

    let mut live = (0, None);
    let mut next = None;
    if let (true, Some(folder)) = (config.watch_enabled, &config.watch_folder) {
        if crate::settings::get_settings(app).selected_model.is_empty() {
            live.1 = Some("no_model".to_string());
        } else {
            match scan(&conn, Path::new(folder), seen, SETTLE) {
                Ok((found, waiting)) => {
                    next = found;
                    live.0 = waiting;
                }
                Err(e) => live.1 = Some(problem(Path::new(folder), &e)),
            }
        }
    }
    {
        let mut state = lock(&LIVE);
        if (state.waiting, &state.watch_problem) != (live.0, &live.1) {
            (state.waiting, state.watch_problem) = live;
            drop(state);
            changed(app);
        }
    }
    match next {
        Some(found) => ingest(app, &conn, &found),
        None => Ok(()),
    }
}

fn problem(folder: &Path, error: &anyhow::Error) -> String {
    if folder.is_dir() {
        error.to_string()
    } else {
        "folder_missing".into()
    }
}

fn export_step(app: &AppHandle, config: &IphoneConfig) {
    let (true, Some(folder)) = (config.export_enabled, &config.export_folder) else {
        return;
    };
    if !EXPORT_DIRTY.swap(false, Ordering::AcqRel) {
        return;
    }
    let folder = Path::new(folder);
    let result = iphone_export::sync(app, folder, config.export_dictations);
    let problem = match result {
        Ok(complete) => {
            if !complete {
                EXPORT_DIRTY.store(true, Ordering::Release);
            }
            None
        }
        Err(e) => {
            warn!("Saving transcriptions for the iPhone failed: {e}");
            EXPORT_DIRTY.store(true, Ordering::Release);
            Some(problem(folder, &e))
        }
    };
    lock(&LIVE).export_problem = problem;
    changed(app);
}

/// Start following the folders. Call once, after `dashboard::init`.
pub fn init(app: &AppHandle) {
    let (tx, rx) = mpsc::channel();
    if WAKE.set(tx).is_err() {
        return;
    }
    {
        let app = app.clone();
        TranscriptionJob::listen(&app.clone(), move |event| {
            // Queued and Running also arrive on the thread holding INGEST.
            if matches!(
                event.payload.status,
                TranscriptionJobStatus::Finished | TranscriptionJobStatus::Failed { .. }
            ) {
                if let Err(e) = job_ended(&app, &event.payload) {
                    warn!("Watched file not updated: {e}");
                }
            }
        });
    }
    HistoryUpdatePayload::listen(app, |event| {
        if !matches!(event.payload, HistoryUpdatePayload::Toggled { .. }) {
            mark_dirty();
        }
    });

    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(STARTUP_DELAY);
        if let Err(e) = db::path(&app)
            .and_then(|p| open(&p))
            .and_then(|conn| resume(&app, &conn))
        {
            warn!("Unfinished iPhone files not resumed: {e}");
        }
        let mut seen = Seen::new();
        loop {
            match load_config(&app) {
                Ok(config) => {
                    if let Err(e) = watch_step(&app, &config, &mut seen) {
                        warn!("Watched folder: {e}");
                    }
                    export_step(&app, &config);
                }
                Err(e) => warn!("{CONFIG_FILE} can't be read: {e}"),
            }
            match rx.recv_timeout(POLL) {
                Ok(()) => {
                    // Let a burst of changes, and the log they go to, settle.
                    std::thread::sleep(Duration::from_secs(2));
                    while rx.try_recv().is_ok() {}
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
}

// ---- Commands -----------------------------------------------------------

fn status(app: &AppHandle) -> Result<IphoneStatus> {
    let config = load_config(app)?;
    let conn = open(&db::path(app)?)?;
    let files = conn
        .prepare(
            "SELECT id, name, status, error, entry_id FROM iphone_files
             WHERE status != 'again' ORDER BY id DESC LIMIT 8",
        )?
        .query_map([], |r| {
            Ok(IphoneFile {
                id: r.get(0)?,
                name: r.get(1)?,
                status: r.get(2)?,
                error: r.get(3)?,
                entry_id: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let exported = conn.query_row(
        "SELECT COUNT(*) FROM iphone_exports WHERE folder = ?1",
        [config.export_folder.as_deref().unwrap_or_default()],
        |r| r.get(0),
    )?;
    let live = lock(&LIVE);
    Ok(IphoneStatus {
        icloud_available: icloud_drive(app).is_some(),
        files,
        waiting: if config.watch_enabled {
            live.waiting
        } else {
            0
        },
        watch_problem: live.watch_problem.clone().filter(|_| config.watch_enabled),
        export_problem: live
            .export_problem
            .clone()
            .filter(|_| config.export_enabled),
        exported,
        config,
    })
}

#[tauri::command]
#[specta::specta]
pub fn fork_iphone_status(app: AppHandle) -> Result<IphoneStatus, String> {
    status(&app).map_err(|e| e.to_string())
}

/// Save the folders and switches. A direction turned on without a folder gets
/// one in iCloud Drive; `"no_icloud"` is returned when that isn't possible.
#[tauri::command]
#[specta::specta]
pub fn fork_iphone_configure(
    app: AppHandle,
    mut config: IphoneConfig,
) -> Result<IphoneStatus, String> {
    let mut run = || -> Result<IphoneStatus> {
        if config.watch_enabled && config.watch_folder.is_none() {
            config.watch_folder = Some(suggested_folder(&app, "Gravações", "Recordings")?);
        }
        if config.export_enabled && config.export_folder.is_none() {
            config.export_folder = Some(suggested_folder(&app, "Transcrições", "Transcriptions")?);
        }
        std::fs::write(config_path(&app)?, serde_json::to_vec_pretty(&config)?)?;
        mark_dirty();
        status(&app)
    };
    run().map_err(|e| e.to_string())
}

/// Try a failed or cancelled file again.
#[tauri::command]
#[specta::specta]
pub fn fork_iphone_retry(app: AppHandle, id: i64) -> Result<IphoneStatus, String> {
    let run = || -> Result<IphoneStatus> {
        let conn = open(&db::path(&app)?)?;
        conn.execute("UPDATE iphone_files SET attempts = 1 WHERE id = ?1", [id])?;
        retry(&app, &conn, id)?;
        wake();
        status(&app)
    };
    run().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan_now(conn: &Connection, dir: &Path, seen: &mut Seen) -> (Option<String>, u32) {
        let (found, waiting) = scan(conn, dir, seen, Duration::ZERO).unwrap();
        (found.map(|f| f.name), waiting)
    }

    #[test]
    fn scan_takes_new_audio_once_and_ignores_the_rest() {
        let db = tempfile::tempdir().unwrap();
        let conn = open(&db.path().join("d.db")).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut seen = Seen::new();
        for name in ["nota.txt", ".oculto.m4a", "vazio.m4a"] {
            std::fs::write(
                dir.path().join(name),
                if name == "vazio.m4a" { "" } else { "x" },
            )
            .unwrap();
        }
        assert_eq!(scan_now(&conn, dir.path(), &mut seen), (None, 0));

        std::fs::write(dir.path().join("Reunião.M4A"), "audio").unwrap();
        // Not taken until it has kept still for a while.
        let (found, waiting) = scan(&conn, dir.path(), &mut seen, Duration::from_secs(60)).unwrap();
        assert_eq!((found, waiting), (None, 1));
        assert_eq!(
            scan_now(&conn, dir.path(), &mut seen),
            (Some("Reunião.M4A".into()), 0)
        );

        let insert = "INSERT INTO iphone_files (name, size, found_at, status, attempts)
                      VALUES ('Reunião.M4A', 5, 0, 'done', 1)";
        conn.execute(insert, []).unwrap();
        assert_eq!(scan_now(&conn, dir.path(), &mut seen), (None, 0));
        // Marked to be read again, or replaced by another recording.
        conn.execute("UPDATE iphone_files SET status = 'again'", [])
            .unwrap();
        assert!(scan_now(&conn, dir.path(), &mut seen).0.is_some());
        conn.execute("UPDATE iphone_files SET status = 'done'", [])
            .unwrap();
        std::fs::write(dir.path().join("Reunião.M4A"), "another audio").unwrap();
        assert!(scan_now(&conn, dir.path(), &mut seen).0.is_some());
    }

    #[test]
    fn files_only_in_icloud_are_waited_for() {
        let db = tempfile::tempdir().unwrap();
        let conn = open(&db.path().join("d.db")).unwrap();
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".Nova Gravação.m4a.icloud"), "x").unwrap();
        assert_eq!(scan_now(&conn, dir.path(), &mut Seen::new()), (None, 1));
        conn.execute(
            "INSERT INTO iphone_files (name, size, found_at, status, attempts)
             VALUES ('Nova Gravação.m4a', 5, 0, 'done', 1)",
            [],
        )
        .unwrap();
        assert_eq!(scan_now(&conn, dir.path(), &mut Seen::new()), (None, 0));
    }

    #[test]
    fn interrupted_too_often_is_given_up_on() {
        let db = tempfile::tempdir().unwrap();
        let conn = open(&db.path().join("d.db")).unwrap();
        conn.execute_batch(
            "INSERT INTO iphone_files (id, name, size, found_at, status, attempts) VALUES
                (1, 'a.m4a', 1, 0, 'transcribing', 4),
                (2, 'b.m4a', 1, 0, 'separating', 4),
                (3, 'c.m4a', 1, 0, 'transcribing', 2);",
        )
        .unwrap();
        give_up(&conn).unwrap();
        let got: Vec<String> = conn
            .prepare("SELECT status FROM iphone_files ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert_eq!(got, ["failed", "done", "transcribing"]);
    }

    #[test]
    fn a_job_without_text_was_cancelled() {
        assert_eq!(
            after_job(&TranscriptionJobStatus::Finished, true).0,
            "separating"
        );
        assert_eq!(
            after_job(&TranscriptionJobStatus::Finished, false).0,
            "cancelled"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_converts_what_handy_cannot_read() {
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("in.wav");
        crate::audio_toolkit::save_wav_file(&wav, &[0.1; 16_000]).unwrap();
        request_download(&wav); // not in iCloud: must only log
        assert!(!is_dataless(&std::fs::metadata(&wav).unwrap()));
        let out = convert(&wav, &dir.path().join("out")).unwrap();
        let samples = crate::audio_toolkit::decode_audio_file(&out).unwrap();
        assert!((15_000..17_000).contains(&samples.len()));
    }
}
