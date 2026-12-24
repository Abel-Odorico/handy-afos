//! Export and import of the user's Handy data, to move it to another
//! computer: history, recordings, the dashboard log and settings.
//!
//! An export is a plain folder (easy to AirDrop, zip or put on a drive) with a
//! `handy-backup.json` manifest. Downloaded models are left out: they are
//! large and the app downloads them again. An import first moves the data it
//! replaces into `backups-before-import/<time>/` in the app data folder, so
//! nothing is lost, then restarts the app.
//!
//! An automatic backup is the same kind of folder, made once a day (see
//! [`super::sync`]). It leaves out recordings, which are large, and API keys,
//! since it may go to a cloud drive. Importing one keeps both as they are.

use anyhow::{anyhow, bail, Context, Result};
use chrono::{Datelike, Local, NaiveDateTime};
use log::{info, warn};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::AppHandle;
use tauri_plugin_store::StoreExt;

const MANIFEST: &str = "handy-backup.json";
const BACKUPS_DIR: &str = "backups-before-import";
/// Entries of the app data folder that are never exported or replaced.
const SKIPPED: &[&str] = &[
    "models",
    "logs",
    BACKUPS_DIR,
    MANIFEST,
    super::iphone::CONFIG_FILE,
    super::sync::CONFIG_FILE,
    super::connect::chatgpt::FILE,
    super::send::FILE,
];
const API_KEYS: &str = "post_process_api_keys";
const AUTO_PREFIX: &str = "Handy-backup-";
const STAMP: &str = "%Y-%m-%d-%H%M%S";
/// Automatic backups kept: the last ones, and one a week before those.
const KEEP_LAST: usize = 7;
const KEEP_WEEKS: usize = 4;

#[derive(Debug, Serialize, Deserialize)]
struct Manifest {
    app: String,
    app_version: String,
    created_at: String,
    entries: Vec<String>,
    /// What this backup left out and an import must not touch.
    #[serde(default)]
    kept: Vec<String>,
    /// API keys were left out; an import keeps the ones that are there.
    #[serde(default)]
    without_keys: bool,
}

/// What an export wrote, for the UI to show.
#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct ExportResult {
    /// The folder that was created.
    pub path: String,
    pub files: u32,
    pub bytes: u64,
}

fn data_dir(app: &AppHandle) -> Result<PathBuf> {
    Ok(crate::portable::app_data_dir(app)?)
}

/// The data folder's entries that a backup carries.
fn entries(dir: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        let is_temp =
            name.ends_with("-journal") || name.ends_with("-wal") || name.ends_with("-shm");
        if !SKIPPED.contains(&name.as_str()) && !name.starts_with('.') && !is_temp {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

/// Copy `src` to `dst`, recursing into folders; returns (files, bytes).
fn copy_tree(src: &Path, dst: &Path) -> Result<(u32, u64)> {
    if src.is_dir() {
        fs::create_dir_all(dst)?;
        let mut total = (0, 0);
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            let (f, b) = copy_tree(&entry.path(), &dst.join(entry.file_name()))?;
            total.0 += f;
            total.1 += b;
        }
        Ok(total)
    } else {
        let bytes = fs::copy(src, dst).with_context(|| format!("copying {}", src.display()))?;
        Ok((1, bytes))
    }
}

/// A consistent copy of an SQLite database, even while the app has it open.
fn copy_database(src: &Path, dst: &Path) -> Result<u64> {
    let conn = rusqlite::Connection::open(src)?;
    conn.execute("VACUUM INTO ?1", [dst.to_string_lossy()])?;
    Ok(fs::metadata(dst)?.len())
}

fn export_to(source: &Path, parent: &Path, app_version: &str) -> Result<ExportResult> {
    if !parent.is_dir() {
        bail!("{} is not a folder", parent.display());
    }
    let stamp = Local::now().format(STAMP);
    let target = parent.join(format!("Handy-dados-{stamp}"));
    write_backup(source, &target, app_version, false)
}

/// The settings file without the API keys in it.
fn without_keys(settings: &str) -> Result<String> {
    let mut json: serde_json::Value = serde_json::from_str(settings)?;
    if let Some(settings) = json.get_mut("settings").and_then(|s| s.as_object_mut()) {
        settings.remove(API_KEYS);
    }
    Ok(serde_json::to_string_pretty(&json)?)
}

/// Puts the API keys of the settings file `from` into `to`.
fn carry_keys(from: &Path, to: &Path) -> Result<()> {
    let read = |p: &Path| -> Result<serde_json::Value> {
        Ok(serde_json::from_str(&fs::read_to_string(p)?)?)
    };
    let (old, mut new) = (read(from)?, read(to)?);
    let keys = old.get("settings").and_then(|s| s.get(API_KEYS));
    let settings = new.get_mut("settings").and_then(|s| s.as_object_mut());
    if let (Some(keys), Some(settings)) = (keys, settings) {
        settings.insert(API_KEYS.into(), keys.clone());
        fs::write(to, serde_json::to_string_pretty(&new)?)?;
    }
    Ok(())
}

fn is_sound(database: &Path) -> Result<bool> {
    let answer: String =
        rusqlite::Connection::open(database)?
            .query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
    Ok(answer == "ok")
}

/// The time in an automatic backup's name.
fn auto_time(name: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(name.strip_prefix(AUTO_PREFIX)?, STAMP).ok()
}

/// The automatic backups in `parent`, newest first.
fn auto_backups(parent: &Path) -> Result<Vec<(NaiveDateTime, PathBuf)>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(parent)? {
        let entry = entry?;
        if let Some(time) = auto_time(&entry.file_name().to_string_lossy()) {
            found.push((time, entry.path()));
        }
    }
    found.sort();
    found.reverse();
    Ok(found)
}

/// Unix seconds of the last automatic backup in `parent`.
pub fn last_auto(parent: &Path) -> Option<i64> {
    let (time, _) = auto_backups(parent).ok()?.into_iter().next()?;
    Some(time.and_local_timezone(Local).latest()?.timestamp())
}

/// Which backups to delete, given their times, newest first.
fn outdated(times: &[NaiveDateTime]) -> Vec<usize> {
    let mut weeks = Vec::new();
    let mut old = Vec::new();
    for (i, time) in times.iter().enumerate().skip(KEEP_LAST) {
        let week = time.iso_week();
        if !weeks.contains(&week) && weeks.len() < KEEP_WEEKS {
            weeks.push(week);
        } else {
            old.push(i);
        }
    }
    old
}

/// Makes an automatic backup in `parent`, then deletes the ones too old.
pub fn auto_backup(source: &Path, parent: &Path, app_version: &str) -> Result<()> {
    fs::create_dir_all(parent)?;
    let name = format!("{AUTO_PREFIX}{}", Local::now().format(STAMP));
    // Only gets its name once whole, so half a backup never counts as one.
    let partial = parent.join(".writing-backup");
    if partial.exists() {
        fs::remove_dir_all(&partial)?;
    }
    let result = write_backup(source, &partial, app_version, true).and_then(|_| {
        for entry in fs::read_dir(&partial)? {
            let path = entry?.path();
            if path.extension().is_some_and(|e| e == "db") && !is_sound(&path)? {
                bail!("damaged_copy");
            }
        }
        Ok(fs::rename(&partial, parent.join(name))?)
    });
    if result.is_err() {
        let _ = fs::remove_dir_all(&partial);
        return result;
    }
    let backups = auto_backups(parent)?;
    let times: Vec<_> = backups.iter().map(|(time, _)| *time).collect();
    for i in outdated(&times) {
        fs::remove_dir_all(&backups[i].1)?;
    }
    Ok(())
}

fn write_backup(
    source: &Path,
    target: &Path,
    app_version: &str,
    automatic: bool,
) -> Result<ExportResult> {
    fs::create_dir(target)?;
    let mut names = entries(source)?;
    let mut kept = Vec::new();
    if automatic {
        // Databases and settings; the rest is recordings and browser caches.
        (names, kept) = names
            .into_iter()
            .partition(|n| n.ends_with(".db") || n.ends_with(".json"));
    }
    let (mut files, mut bytes) = (0, 0);
    for name in &names {
        let (src, dst) = (source.join(name), target.join(name));
        if name.ends_with(".db") && src.is_file() {
            bytes += copy_database(&src, &dst)?;
            files += 1;
        } else if automatic && name == crate::settings::SETTINGS_STORE_PATH {
            let settings = without_keys(&fs::read_to_string(&src)?)?;
            fs::write(&dst, &settings)?;
            files += 1;
            bytes += settings.len() as u64;
        } else {
            let (f, b) = copy_tree(&src, &dst)?;
            files += f;
            bytes += b;
        }
    }

    let manifest = Manifest {
        app: "Handy".into(),
        app_version: app_version.into(),
        created_at: Local::now().to_rfc3339(),
        entries: names,
        kept,
        without_keys: automatic,
    };
    fs::write(
        target.join(MANIFEST),
        serde_json::to_string_pretty(&manifest)?,
    )?;

    Ok(ExportResult {
        path: target.to_string_lossy().into_owned(),
        files,
        bytes,
    })
}

/// Replace the data in `dest` with the backup in `backup`, moving what it
/// replaces aside first. Returns where the replaced data went.
fn import_into(backup: &Path, dest: &Path) -> Result<PathBuf> {
    let manifest: Manifest = serde_json::from_str(
        &fs::read_to_string(backup.join(MANIFEST))
            .map_err(|_| anyhow!("This folder is not a Vozerio data export (no {MANIFEST})"))?,
    )?;
    let incoming: Vec<&String> = manifest
        .entries
        .iter()
        .filter(|n| {
            !SKIPPED.contains(&n.as_str()) && !n.contains(['/', '\\']) && n.as_str() != ".."
        })
        .filter(|n| backup.join(n).exists())
        .collect();
    if incoming.is_empty() {
        bail!("The export is empty");
    }

    // Copied whole before anything is replaced: a backup in a cloud drive may
    // have to be downloaded, and that can fail.
    let staging = dest.join(".importing");
    if staging.exists() {
        fs::remove_dir_all(&staging)?;
    }
    fs::create_dir(&staging)?;
    for name in &incoming {
        if let Err(e) = copy_tree(&backup.join(name), &staging.join(name)) {
            let _ = fs::remove_dir_all(&staging);
            return Err(e);
        }
    }

    let aside = dest
        .join(BACKUPS_DIR)
        .join(Local::now().format("%Y-%m-%d-%H%M%S").to_string());
    fs::create_dir_all(&aside)?;
    for name in entries(dest)? {
        if manifest.kept.contains(&name) {
            continue;
        }
        fs::rename(dest.join(&name), aside.join(&name))?;
    }
    for name in incoming {
        fs::rename(staging.join(name), dest.join(name))?;
    }
    fs::remove_dir(&staging)?;
    if manifest.without_keys {
        let settings = crate::settings::SETTINGS_STORE_PATH;
        if let Err(e) = carry_keys(&aside.join(settings), &dest.join(settings)) {
            warn!("API keys not kept: {e}");
        }
    }
    Ok(aside)
}

/// Export the app's data into a new folder inside `destination`.
#[tauri::command]
#[specta::specta]
pub fn fork_export_data(app: AppHandle, destination: String) -> Result<ExportResult, String> {
    let run = || -> Result<ExportResult> {
        let version = app.package_info().version.to_string();
        let result = export_to(&data_dir(&app)?, Path::new(&destination), &version)?;
        info!("Exported {} files to {}", result.files, result.path);
        Ok(result)
    };
    run().map_err(|e| e.to_string())
}

/// Replace the app's data with an export, then restart the app.
#[tauri::command]
#[specta::specta]
pub fn fork_import_data(app: AppHandle, source: String) -> Result<(), String> {
    let run = || -> Result<()> {
        // Not while syncing: the files it reads are about to be replaced.
        let _held = super::sync::hold();
        let aside = import_into(Path::new(&source), &data_dir(&app)?)?;
        info!(
            "Imported data from {source}; previous data kept in {}",
            aside.display()
        );
        super::sync::data_imported(&app)?;
        // The settings store lives in memory and is saved again on exit:
        // load the imported file into it so the restart keeps it.
        let store = app.store(crate::portable::store_path(
            crate::settings::SETTINGS_STORE_PATH,
        ))?;
        store.reload()?;
        Ok(())
    };
    run().map_err(|e| e.to_string())?;
    app.restart();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed(dir: &Path, marker: &str) {
        fs::write(dir.join("settings_store.json"), marker).unwrap();
        let conn = rusqlite::Connection::open(dir.join("history.db")).unwrap();
        conn.execute_batch(&format!(
            "CREATE TABLE t (v TEXT); INSERT INTO t VALUES ('{marker}');"
        ))
        .unwrap();
        fs::create_dir_all(dir.join("recordings")).unwrap();
        fs::write(dir.join("recordings/a.wav"), marker).unwrap();
        fs::create_dir_all(dir.join("models")).unwrap();
        fs::write(dir.join("models/big.bin"), "model").unwrap();
    }

    fn db_value(dir: &Path) -> String {
        rusqlite::Connection::open(dir.join("history.db"))
            .unwrap()
            .query_row("SELECT v FROM t", [], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn export_then_import_moves_data_and_keeps_the_old_copy() {
        let (a, b, out) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        seed(a.path(), "from-a");
        seed(b.path(), "from-b");

        let export = export_to(a.path(), out.path(), "0.0.0").unwrap();
        let exported = PathBuf::from(&export.path);
        assert!(!exported.join("models").exists(), "models are not exported");
        assert_eq!(export.files, 3);

        let aside = import_into(&exported, b.path()).unwrap();
        assert_eq!(db_value(b.path()), "from-a");
        assert_eq!(
            fs::read_to_string(b.path().join("recordings/a.wav")).unwrap(),
            "from-a"
        );
        assert_eq!(
            fs::read_to_string(b.path().join("settings_store.json")).unwrap(),
            "from-a"
        );
        assert!(b.path().join("models/big.bin").exists(), "models stay");
        assert_eq!(db_value(&aside), "from-b", "replaced data is kept aside");
    }

    #[test]
    fn an_automatic_backup_has_no_keys_or_recordings_and_restores_over_them() {
        let (a, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        seed(a.path(), "before");
        let settings = a.path().join("settings_store.json");
        let with = |lang: &str| {
            format!(
                r#"{{"settings":{{"app_language":"{lang}","{API_KEYS}":{{"openai":"sk-secret"}}}}}}"#
            )
        };
        fs::write(&settings, with("pt")).unwrap();
        fs::write(a.path().join(super::super::sync::CONFIG_FILE), "{}").unwrap();
        fs::create_dir(a.path().join("WebKitCache")).unwrap();
        auto_backup(a.path(), out.path(), "0.0.0").unwrap();
        let (_, made) = auto_backups(out.path()).unwrap().remove(0);
        assert!(!made.join("recordings").exists() && !made.join("WebKitCache").exists());
        assert!(!made.join(super::super::sync::CONFIG_FILE).exists());
        let copy = fs::read_to_string(made.join("settings_store.json")).unwrap();
        assert!(copy.contains("app_language") && !copy.contains("sk-secret"));
        assert!(last_auto(out.path()).unwrap() > 1_700_000_000);

        // Then the data goes bad, and the backup is imported.
        fs::write(&settings, with("en")).unwrap();
        rusqlite::Connection::open(a.path().join("history.db"))
            .unwrap()
            .execute("UPDATE t SET v = 'after'", [])
            .unwrap();
        import_into(&made, a.path()).unwrap();
        assert_eq!(db_value(a.path()), "before");
        assert!(a.path().join("recordings/a.wav").exists());
        let restored = fs::read_to_string(&settings).unwrap();
        assert!(restored.contains("\"pt\"") && restored.contains("sk-secret"));
    }

    #[test]
    fn old_backups_thin_out_to_one_a_week() {
        let day = |n: i64| {
            NaiveDateTime::parse_from_str("2026-12-22-120000", STAMP).unwrap()
                - chrono::Duration::days(n)
        };
        let times: Vec<_> = (0..60).map(day).collect();
        let old = outdated(&times);
        let kept: Vec<_> = (0..60).filter(|i| !old.contains(i)).collect();
        assert_eq!(kept.len(), KEEP_LAST + KEEP_WEEKS);
        assert_eq!(kept[..7], [0, 1, 2, 3, 4, 5, 6]);
        assert!(*kept.last().unwrap() >= 23);
        assert!(outdated(&times[..5]).is_empty());
        assert!(auto_time("Handy-dados-2026-12-22-120000").is_none());
    }

    #[test]
    fn import_refuses_a_folder_that_is_not_an_export() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        seed(b.path(), "keep");
        assert!(import_into(a.path(), b.path()).is_err());
        assert_eq!(db_value(b.path()), "keep");
    }
}
