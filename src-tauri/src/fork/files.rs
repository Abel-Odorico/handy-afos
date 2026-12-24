//! Small file helpers for the fork's tabs.

use std::path::Path;
use tauri::AppHandle;

/// Write `contents` to `path` (a file the user picked in a save dialog).
#[tauri::command]
#[specta::specta]
pub fn fork_write_text_file(path: String, contents: String) -> Result<(), String> {
    std::fs::write(&path, contents).map_err(|e| format!("{path}: {e}"))
}

/// Replaces the file whole, never readable by other users.
pub(super) fn write_private(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let partial = path.with_extension("json.tmp");
    let _ = std::fs::remove_file(&partial);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&partial)?;
    file.write_all(contents)?;
    file.sync_all()?;
    std::fs::rename(&partial, path)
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
