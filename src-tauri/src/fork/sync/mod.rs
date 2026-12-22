//! Automatic backups, and keeping two computers' conversations the same.
//!
//! Both are off until the user turns them on, separately on each computer,
//! and both only use folders: usually in iCloud Drive, but any folder both
//! computers see will do. Nothing is sent anywhere else.
//!
//! - **Backup:** once a day, a copy like an export; see [`super::backup`].
//! - **Sync:** what changed goes to the shared folder as small files, and the
//!   other computers' files are merged in. [`items`] decides what wins and
//!   [`folder`] is the files.
//!
//! One background thread does both. It polls, like [`super::iphone`] does and
//! for the same reasons.

mod folder;
mod items;

use anyhow::{bail, Result};
use log::{info, warn};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

use super::db::{self, history_paths, open};
use super::{backup, dashboard, iphone, summaries};
use crate::managers::history::HistoryManager;
use crate::settings::LLMPrompt;
use items::{Applied, Shared};

/// Tells the UI to read the status again.
const STATUS_EVENT: &str = "fork-sync-changed";
/// Tells the UI that conversations arrived or changed.
const DATA_EVENT: &str = "fork-data-changed";
/// This computer's choices. Kept out of `dashboard.db` and of exports, so
/// another computer never starts syncing by itself.
pub const CONFIG_FILE: &str = "sync.json";

const POLL: Duration = Duration::from_secs(10);
/// Lets Handy finish starting first.
const STARTUP_DELAY: Duration = Duration::from_secs(15);
/// Changes still coming after this long are sent anyway.
const MAX_SETTLE: Duration = Duration::from_secs(60);
const BACKUP_EVERY_SECS: i64 = 20 * 3600;
const BACKUP_RETRY: Duration = Duration::from_secs(600);
/// Files a computer keeps before it replaces them with one with everything.
const MAX_FILES: usize = 200;
/// Replaced files stay this long, for the new one to reach the cloud first.
const OBSOLETE_MS: i64 = 24 * 3600 * 1000;

const PLACE_SETTING: &str = "sync_place";
/// Set when a conversation was deleted: the files that still have its text
/// are to be replaced.
const REPLACE_SETTING: &str = "sync_replace_files";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(default)]
pub struct SyncConfig {
    pub sync_enabled: bool,
    pub sync_folder: Option<String>,
    /// Receive the other computers' conversations but don't send this one's.
    pub receive_only: bool,
    /// Also sync the recordings of files and calls.
    pub audio_enabled: bool,
    pub backup_enabled: bool,
    pub backup_folder: Option<String>,
    /// This computer's subfolder.
    pub computer: Option<String>,
    /// Data was imported, which turned sync off.
    pub paused_by_import: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct SyncComputer {
    pub name: String,
    pub this_one: bool,
    /// Unix seconds of the last change it sent.
    pub last_change: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct SyncStatus {
    pub config: SyncConfig,
    /// Whether iCloud Drive is on, so folders can be suggested in it.
    pub icloud_available: bool,
    /// `"folder_missing"`, `"newer_version"`, `"unreadable_file"` or a system
    /// error.
    pub sync_problem: Option<String>,
    /// `"folder_missing"`, `"damaged_copy"` or a system error.
    pub backup_problem: Option<String>,
    /// Files still arriving from the cloud.
    pub waiting: u32,
    /// Unix seconds.
    pub last_sync: Option<i64>,
    pub last_backup: Option<i64>,
    pub computers: Vec<SyncComputer>,
    /// Conversations here that came from another computer.
    pub received: i32,
    /// Size of the recordings that would be sent.
    pub audio_bytes: u64,
}

#[derive(Default)]
struct Live {
    sync_problem: Option<String>,
    backup_problem: Option<String>,
    waiting: u32,
    last_sync: Option<i64>,
    computers: Vec<(String, i64)>,
}

static LIVE: Mutex<Live> = Mutex::new(Live {
    sync_problem: None,
    backup_problem: None,
    waiting: 0,
    last_sync: None,
    computers: Vec::new(),
});
static WAKE: OnceLock<Sender<()>> = OnceLock::new();
/// Held while the thread works on the data, so an import can wait for it.
static WORKING: Mutex<()> = Mutex::new(());

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|p| p.into_inner())
}

fn wake() {
    if let Some(tx) = WAKE.get() {
        let _ = tx.send(());
    }
}

fn config_path(app: &AppHandle) -> Result<PathBuf> {
    Ok(crate::portable::app_data_dir(app)?.join(CONFIG_FILE))
}

fn load_config(app: &AppHandle) -> Result<SyncConfig> {
    match std::fs::read(config_path(app)?) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(SyncConfig::default()),
        Err(e) => Err(e.into()),
    }
}

fn save_config(app: &AppHandle, config: &SyncConfig) -> Result<()> {
    Ok(std::fs::write(
        config_path(app)?,
        serde_json::to_vec_pretty(config)?,
    )?)
}

/// What the user calls this computer.
fn computer_name() -> String {
    let run = |program: &str, args: &[&str]| {
        let output = std::process::Command::new(program)
            .args(args)
            .output()
            .ok()?;
        let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
        (output.status.success() && !name.is_empty()).then_some(name)
    };
    let name = if cfg!(target_os = "macos") {
        run("/usr/sbin/scutil", &["--get", "ComputerName"])
    } else {
        std::env::var("COMPUTERNAME")
            .ok()
            .or_else(|| run("hostname", &[]))
    };
    name.unwrap_or_else(|| "Handy".into())
}

// ---- One round of sync --------------------------------------------------

struct Round<'a> {
    folder: &'a Path,
    computer: &'a str,
    shared: &'a Shared,
    receive_only: bool,
    /// Something changed on this computer since the last round.
    changed_here: bool,
    /// Milliseconds.
    now: i64,
}

#[derive(Debug, Default)]
struct RoundResult {
    applied: Applied,
    waiting: u32,
    problem: Option<String>,
    computers: Vec<(String, i64)>,
}

fn setting(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT value FROM fork_settings WHERE key = ?1",
            [key],
            |r| r.get(0),
        )
        .optional()?)
}

fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO fork_settings (key, value) VALUES (?1, ?2)",
        params![key, value],
    )?;
    Ok(())
}

fn sync_round(conn: &mut Connection, round: &Round) -> Result<RoundResult> {
    let Round {
        folder,
        computer,
        shared,
        now,
        ..
    } = *round;
    let place = format!("{computer}\n{}", folder.display());
    let mut send_all = false;
    if setting(conn, PLACE_SETTING)?.as_deref() != Some(&place) {
        let tx = conn.transaction()?;
        folder::start_over(&tx)?;
        set_setting(&tx, PLACE_SETTING, &place)?;
        tx.commit()?;
        send_all = true;
    }

    let seen = folder::files_seen(conn)?;
    let listing = folder::list(folder, |id| !seen.contains_key(id))?;
    let is_own = |id: &str| id.split_once('/').is_some_and(|(c, _)| c == computer);
    for (id, obsolete) in &seen {
        if listing.files.contains(id) {
            continue;
        }
        if is_own(id) && obsolete.is_none() {
            // The folder was emptied or replaced: others need it all again.
            items::mark_all_unsent(conn)?;
            send_all = true;
        }
        folder::forget_file(conn, id)?;
    }

    let (read, problem) = folder::read(folder, &listing);
    let mut result = RoundResult {
        waiting: listing.waiting,
        problem,
        computers: listing.computers,
        ..Default::default()
    };
    if !read.is_empty() || round.changed_here || send_all {
        // Holds off the app's own writes, so nothing changes in between.
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        items::note_changes(&tx, computer, shared, now)?;
        for (id, _) in &read {
            folder::mark_seen(&tx, id)?;
        }
        let incoming = read.into_iter().flat_map(|(_, items)| items).collect();
        result.applied = items::merge(&tx, incoming)?;
        if !result.applied.deleted.is_empty() {
            set_setting(&tx, REPLACE_SETTING, "1")?;
        }
        tx.commit()?;
        if !round.receive_only {
            send(conn, round)?;
        }
    }
    if !round.receive_only {
        replace_files(conn, round)?;
    }
    Ok(result)
}

/// Writes what the folder doesn't have. If Handy stops halfway, the file is
/// read back as if from another computer, which changes nothing.
fn send(conn: &mut Connection, round: &Round) -> Result<Vec<String>> {
    let items = items::unsent(conn, round.shared)?;
    if items.is_empty() {
        return Ok(Vec::new());
    }
    let files = folder::write(round.folder, round.computer, &items, round.now)?;
    let tx = conn.transaction()?;
    for id in &files {
        folder::mark_seen(&tx, id)?;
    }
    items::mark_sent(&tx, &items)?;
    let deletes = |i: &items::Item| i.value.as_ref().is_some_and(|v| v["deleted"] == true);
    if items.iter().any(deletes) {
        set_setting(&tx, REPLACE_SETTING, "1")?;
    }
    tx.commit()?;
    info!("Sync: sent {} changes", items.len());
    Ok(files)
}

/// Replaces this computer's files with one that has everything, when there
/// are many or one has the text of a deleted conversation. The old ones go a
/// day later.
fn replace_files(conn: &mut Connection, round: &Round) -> Result<()> {
    let own = |conn: &Connection| -> Result<Vec<(String, Option<i64>)>> {
        Ok(folder::files_seen(conn)?
            .into_iter()
            .filter(|(id, _)| id.split_once('/').is_some_and(|(c, _)| c == round.computer))
            .collect())
    };
    let files = own(conn)?;
    for (id, _) in files
        .iter()
        .filter(|(_, at)| at.is_some_and(|at| at < round.now - OBSOLETE_MS))
    {
        folder::remove_change(round.folder, id)?;
        folder::forget_file(conn, id)?;
    }
    let current: Vec<&String> = files
        .iter()
        .filter(|(_, at)| at.is_none())
        .map(|(id, _)| id)
        .collect();
    let asked = setting(conn, REPLACE_SETTING)?.is_some();
    // One replacement at a time, so many deletions don't each send it all.
    let underway = files.len() > current.len();
    if current.is_empty() || underway || !(asked || current.len() > MAX_FILES) {
        return Ok(());
    }
    items::mark_all_unsent(conn)?;
    if send(conn, round)?.is_empty() {
        return Ok(());
    }
    let tx = conn.transaction()?;
    for id in current {
        tx.execute(
            "UPDATE sync_files SET obsolete_at = ?2 WHERE name = ?1",
            params![id, round.now],
        )?;
    }
    tx.execute(
        "DELETE FROM fork_settings WHERE key = ?1",
        [REPLACE_SETTING],
    )?;
    Ok(tx.commit()?)
}

// ---- The rest of the app ------------------------------------------------

fn shared(app: &AppHandle) -> Shared {
    let settings = crate::settings::get_settings(app);
    Shared {
        words: settings.custom_words,
        prompts: settings.post_process_prompts,
    }
}

/// Adds the words and prompts that came from another computer.
fn add_shared(app: &AppHandle, applied: &Applied) {
    if applied.words.is_empty() && applied.prompts.is_empty() {
        return;
    }
    let mut settings = crate::settings::get_settings(app);
    for word in &applied.words {
        if !settings.custom_words.contains(word) {
            settings.custom_words.push(word.clone());
        }
    }
    for (id, name, prompt) in &applied.prompts {
        if !settings.post_process_prompts.iter().any(|p| p.id == *id) {
            settings.post_process_prompts.push(LLMPrompt {
                id: id.clone(),
                name: name.clone(),
                prompt: prompt.clone(),
            });
        }
    }
    crate::settings::write_settings(app, settings);
    let _ = app.emit(
        "settings-changed",
        serde_json::json!({ "setting": "custom_words" }),
    );
    crate::tray::update_tray_menu(app);
}

/// Deletes a conversation here: its text, recording, summary and separated
/// lines. Sync then deletes it on the other computers.
pub(super) fn delete_entry(app: &AppHandle, entry_id: i64) -> Result<()> {
    let conn = open(&db::path(app)?)?;
    summaries::forget(&conn, entry_id)?;
    dashboard::forget_text(&conn, entry_id)?;
    let file: Option<String> = conn
        .query_row(
            "SELECT file_name FROM dashboard_events WHERE entry_id = ?1",
            [entry_id],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    if let Some(file) = file.filter(|f| !f.is_empty()) {
        let path = history_paths(app)?.1.join(file);
        if path.is_file() {
            std::fs::remove_file(path)?;
        }
    }
    // Handy's history may not have it (it drops old ones, and never had those
    // from another computer), but this also tells the rest of the app.
    let history = app.state::<Arc<HistoryManager>>();
    tauri::async_runtime::block_on(history.delete_entry(entry_id))
}

/// What the thread remembers between rounds.
#[derive(Default)]
struct Watch {
    conn: Option<Connection>,
    /// SQLite's count of commits made by the rest of the app.
    data_version: i64,
    shared: String,
    dirty_since: Option<Instant>,
}

impl Watch {
    /// Whether the data changed and has now settled.
    fn changed(&mut self, shared: &Shared, now: Instant) -> Result<bool> {
        let Some(conn) = &self.conn else {
            return Ok(false);
        };
        let version = conn.pragma_query_value(None, "data_version", |r| r.get(0))?;
        let shared = format!("{shared:?}");
        let moving = version != self.data_version || shared != self.shared;
        (self.data_version, self.shared) = (version, shared);
        if moving {
            self.dirty_since.get_or_insert(now);
        }
        Ok(self
            .dirty_since
            .is_some_and(|since| !moving || now.duration_since(since) > MAX_SETTLE))
    }
}

fn sync_step(app: &AppHandle, config: &SyncConfig, watch: &mut Watch, asked: bool) -> Result<()> {
    let (Some(folder), Some(computer)) = (&config.sync_folder, &config.computer) else {
        return Ok(());
    };
    let folder = Path::new(folder);
    if !folder.is_dir() {
        bail!("folder_missing");
    }
    if watch.conn.is_none() {
        watch.conn = Some(open(&db::path(app)?)?);
        watch.dirty_since = Some(Instant::now());
    }
    let shared = shared(app);
    let changed_here = watch.changed(&shared, Instant::now())? || asked;
    let Some(conn) = watch.conn.as_mut() else {
        return Ok(());
    };
    let result = sync_round(
        conn,
        &Round {
            folder,
            computer,
            shared: &shared,
            receive_only: config.receive_only,
            changed_here,
            now: chrono::Utc::now().timestamp_millis(),
        },
    )?;
    if changed_here {
        watch.dirty_since = None;
    }
    add_shared(app, &result.applied);
    for id in &result.applied.deleted {
        if let Err(e) = delete_entry(app, *id) {
            warn!("Conversation {id}, deleted on another computer: {e}");
        }
    }
    {
        let mut live = lock(&LIVE);
        live.waiting = result.waiting;
        live.sync_problem = result.problem;
        live.computers = result.computers;
        live.last_sync = Some(chrono::Utc::now().timestamp());
    }
    let (_, recordings) = history_paths(app)?;
    let arrived = folder::sync_audio(
        conn,
        folder,
        computer,
        &recordings,
        (config.audio_enabled, !config.receive_only),
    )?;
    if result.applied.changed > 0 || arrived {
        info!("Sync: took in {} changes", result.applied.changed);
        let _ = app.emit(DATA_EVENT, ());
        let _ = app.emit(summaries::CHANGED_EVENT, ());
        iphone::mark_dirty();
    }
    Ok(())
}

fn backup_place(config: &SyncConfig) -> Option<PathBuf> {
    Some(Path::new(config.backup_folder.as_ref()?).join(config.computer.as_ref()?))
}

fn backup_step(app: &AppHandle, config: &SyncConfig, asked: bool) -> Result<()> {
    let (Some(folder), Some(place)) = (&config.backup_folder, backup_place(config)) else {
        return Ok(());
    };
    if !Path::new(folder).is_dir() {
        bail!("folder_missing");
    }
    let now = chrono::Utc::now().timestamp();
    let due = backup::last_auto(&place).is_none_or(|at| now - at > BACKUP_EVERY_SECS);
    if due || asked {
        let version = app.package_info().version.to_string();
        backup::auto_backup(&crate::portable::app_data_dir(app)?, &place, &version)?;
        info!("Automatic backup made");
    }
    Ok(())
}

/// Start the background thread. Call once, after `dashboard::init`.
pub fn init(app: &AppHandle) {
    let (tx, rx) = mpsc::channel();
    if WAKE.set(tx).is_err() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(STARTUP_DELAY);
        let mut watch = Watch::default();
        let mut backup_failed: Option<Instant> = None;
        let mut asked = false;
        loop {
            {
                let _working = lock(&WORKING);
                match load_config(&app) {
                    Ok(config) => {
                        if config.sync_enabled {
                            let result = sync_step(&app, &config, &mut watch, asked);
                            if let Err(e) = result {
                                warn!("Sync: {e}");
                                lock(&LIVE).sync_problem = Some(e.to_string());
                            }
                        } else {
                            watch = Watch::default();
                        }
                        let retry = backup_failed.is_none_or(|at| at.elapsed() > BACKUP_RETRY);
                        if config.backup_enabled && (retry || asked) {
                            let result = backup_step(&app, &config, asked);
                            if let Err(e) = &result {
                                warn!("Automatic backup: {e}");
                            }
                            backup_failed = result.is_err().then(Instant::now);
                            lock(&LIVE).backup_problem = result.err().map(|e| e.to_string());
                        }
                    }
                    Err(e) => warn!("{CONFIG_FILE} can't be read: {e}"),
                }
            }
            let _ = app.emit(STATUS_EVENT, ());
            asked = match rx.recv_timeout(POLL) {
                Ok(()) => {
                    while rx.try_recv().is_ok() {}
                    true
                }
                Err(RecvTimeoutError::Timeout) => false,
                Err(RecvTimeoutError::Disconnected) => return,
            };
        }
    });
}

/// Waits for the work underway and holds off more, for as long as the result
/// is kept.
pub fn hold() -> MutexGuard<'static, ()> {
    lock(&WORKING)
}

/// Data was imported. If sync went on, it would at once delete again what an
/// old backup was imported to bring back, so the user turns it on again.
pub fn data_imported(app: &AppHandle) -> Result<()> {
    let mut config = load_config(app)?;
    if config.sync_enabled {
        config.sync_enabled = false;
        config.paused_by_import = true;
        save_config(app, &config)?;
    }
    Ok(())
}

// ---- Commands -----------------------------------------------------------

fn status(app: &AppHandle) -> Result<SyncStatus> {
    let config = load_config(app)?;
    let conn = open(&db::path(app)?)?;
    let received = conn.query_row(
        "SELECT COUNT(*) FROM dashboard_events WHERE entry_id < 0 AND deleted_at IS NULL",
        [],
        |r| r.get(0),
    )?;
    let audio_bytes = if config.sync_enabled && !config.receive_only {
        folder::audio_bytes(&conn, &history_paths(app)?.1)?
    } else {
        0
    };
    let live = lock(&LIVE);
    let when = |on: bool, problem: &Option<String>| problem.clone().filter(|_| on);
    Ok(SyncStatus {
        icloud_available: iphone::icloud_drive(app).is_some(),
        sync_problem: when(config.sync_enabled, &live.sync_problem),
        backup_problem: when(config.backup_enabled, &live.backup_problem),
        waiting: live.waiting,
        last_sync: live.last_sync.filter(|_| config.sync_enabled),
        last_backup: backup_place(&config).and_then(|p| backup::last_auto(&p)),
        computers: live
            .computers
            .iter()
            .map(|(dir, last)| SyncComputer {
                name: folder::display_name(dir).to_string(),
                this_one: config.computer.as_deref() == Some(dir),
                last_change: last / 1000,
            })
            .collect(),
        received,
        audio_bytes,
        config,
    })
}

#[tauri::command]
#[specta::specta]
pub fn fork_sync_status(app: AppHandle) -> Result<SyncStatus, String> {
    status(&app).map_err(|e| e.to_string())
}

/// Save the switches and folders. One turned on without a folder gets one in
/// iCloud Drive; `"no_icloud"` is returned when that isn't possible, and
/// `"bad_folder"` for a folder inside Handy's own data.
#[tauri::command]
#[specta::specta]
pub fn fork_sync_configure(app: AppHandle, mut config: SyncConfig) -> Result<SyncStatus, String> {
    let mut run = || -> Result<SyncStatus> {
        // The same on both computers, whatever their language.
        if config.sync_enabled && config.sync_folder.is_none() {
            config.sync_folder = Some(iphone::suggested_folder(&app, "Sincronia", "Sincronia")?);
        }
        if config.backup_enabled && config.backup_folder.is_none() {
            config.backup_folder = Some(iphone::suggested_folder(&app, "Backup", "Backup")?);
        }
        let data = crate::portable::app_data_dir(&app)?;
        for folder in [&config.sync_folder, &config.backup_folder]
            .into_iter()
            .flatten()
        {
            if Path::new(folder).starts_with(&data) {
                bail!("bad_folder");
            }
        }
        // Not the screen's to choose.
        config.computer = load_config(&app)?.computer;
        if config.computer.is_none() && (config.sync_enabled || config.backup_enabled) {
            config.computer = Some(folder::new_computer(&computer_name()));
        }
        if config.sync_enabled {
            config.paused_by_import = false;
        }
        save_config(&app, &config)?;
        status(&app)
    };
    run().map_err(|e| e.to_string())
}

/// Sync and back up now.
#[tauri::command]
#[specta::specta]
pub fn fork_sync_now() {
    wake();
}

#[cfg(test)]
mod tests;
