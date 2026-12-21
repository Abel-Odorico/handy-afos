//! Export and import of the user's Handy data, to move it to another
//! computer: history, recordings, the dashboard log and settings.
//!
//! An export is a plain folder (easy to AirDrop, zip or put on a drive) with a
//! `handy-backup.json` manifest. Downloaded models are left out: they are
//! large and the app downloads them again. An import first moves the data it
//! replaces into `backups-before-import/<time>/` in the app data folder, so
//! nothing is lost, then restarts the app.

use anyhow::{anyhow, bail, Context, Result};
use chrono::Local;
use log::info;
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
];

#[derive(Debug, Serialize, Deserialize)]
struct Manifest {
    app: String,
    app_version: String,
    created_at: String,
    entries: Vec<String>,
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
    let stamp = Local::now().format("%Y-%m-%d-%H%M%S");
    let target = parent.join(format!("Handy-dados-{stamp}"));
    fs::create_dir(&target)?;

    let names = entries(source)?;
    let (mut files, mut bytes) = (0, 0);
    for name in &names {
        let (src, dst) = (source.join(name), target.join(name));
        if name.ends_with(".db") && src.is_file() {
            bytes += copy_database(&src, &dst)?;
            files += 1;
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
            .map_err(|_| anyhow!("This folder is not a Handy data export (no {MANIFEST})"))?,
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

    let aside = dest
        .join(BACKUPS_DIR)
        .join(Local::now().format("%Y-%m-%d-%H%M%S").to_string());
    fs::create_dir_all(&aside)?;
    for name in entries(dest)? {
        fs::rename(dest.join(&name), aside.join(&name))?;
    }
    for name in incoming {
        copy_tree(&backup.join(name), &dest.join(name))?;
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
        let aside = import_into(Path::new(&source), &data_dir(&app)?)?;
        info!(
            "Imported data from {source}; previous data kept in {}",
            aside.display()
        );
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
    fn import_refuses_a_folder_that_is_not_an_export() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        seed(b.path(), "keep");
        assert!(import_into(a.path(), b.path()).is_err());
        assert_eq!(db_value(b.path()), "keep");
    }
}
