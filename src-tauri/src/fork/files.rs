//! Small file helpers for the fork's tabs.

use std::path::Path;
use tauri::AppHandle;

/// Write `contents` to `path` (a file the user picked in a save dialog).
#[tauri::command]
#[specta::specta]
pub fn fork_write_text_file(path: String, contents: String) -> Result<(), String> {
    std::fs::write(&path, contents).map_err(|e| format!("{path}: {e}"))
}

/// The full path of a recording in Handy's recordings folder, or `None` once
/// Handy has deleted it.
#[tauri::command]
#[specta::specta]
pub fn fork_recording_path(app: AppHandle, file_name: String) -> Option<String> {
    if file_name.is_empty() || Path::new(&file_name).components().count() != 1 {
        return None;
    }
    let (_, recordings) = super::db::history_paths(&app).ok()?;
    let path = recordings.join(file_name);
    path.is_file().then(|| path.to_string_lossy().into_owned())
}
