//! Keeps the small windows that float over other apps (the live text, the call
//! card and the recording overlay) out of screen sharing, recordings and
//! screenshots. The user still sees them.
//!
//! The system does it: `NSWindow.sharingType` on macOS and
//! `SetWindowDisplayAffinity` on Windows. Linux has nothing alike.

use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::Result;
use log::{debug, warn};
use rusqlite::{Connection, OptionalExtension};
use tauri::{AppHandle, Emitter, Manager};

use super::db;

const SETTING: &str = "hide_from_screen_sharing";
/// Carries the setting to the windows that show it.
const CHANGED_EVENT: &str = "fork-screen-privacy";
const WINDOWS: [&str; 3] = ["fork_live", "fork_call", "recording_overlay"];

/// On unless the user turned it off, so nobody finds out in a meeting.
static HIDDEN: AtomicBool = AtomicBool::new(true);

fn read(conn: &Connection) -> Result<bool> {
    let value: Option<String> = conn
        .query_row(
            "SELECT value FROM fork_settings WHERE key = ?1",
            [SETTING],
            |r| r.get(0),
        )
        .optional()?;
    Ok(value.as_deref() != Some("0"))
}

fn write(conn: &Connection, hidden: bool) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO fork_settings (key, value) VALUES (?1, ?2)",
        [SETTING, if hidden { "1" } else { "0" }],
    )?;
    Ok(())
}

/// Reads the setting. Call once, before the windows are created.
pub fn init(app: &AppHandle) {
    match db::path(app)
        .and_then(|p| db::open(&p))
        .and_then(|c| read(&c))
    {
        Ok(hidden) => HIDDEN.store(hidden, Ordering::Release),
        Err(e) => warn!("Could not read whether to hide from screen sharing: {e}"),
    }
}

/// Applies the setting to a window. Each one calls it when it's created.
pub fn apply(app: &AppHandle, label: &str) {
    let Some(window) = app.get_webview_window(label) else {
        return;
    };
    let hidden = HIDDEN.load(Ordering::Acquire);
    match window.set_content_protected(hidden) {
        Ok(()) => debug!("{label}: hidden from screen sharing: {hidden}"),
        Err(e) => warn!("Could not change whether {label} shows in screen sharing: {e}"),
    }
}

/// Whether the floating windows stay out of screen sharing.
#[tauri::command]
#[specta::specta]
pub fn fork_screen_privacy() -> bool {
    HIDDEN.load(Ordering::Acquire)
}

/// Hide the floating windows from screen sharing, or let them show. Applies at
/// once, also in the middle of a share.
#[tauri::command]
#[specta::specta]
pub fn fork_set_screen_privacy(app: AppHandle, hidden: bool) -> Result<(), String> {
    db::path(&app)
        .and_then(|p| db::open(&p))
        .and_then(|c| write(&c, hidden))
        .map_err(|e| e.to_string())?;
    HIDDEN.store(hidden, Ordering::Release);
    for label in WINDOWS {
        apply(&app, label);
    }
    let _ = app.emit(CHANGED_EVENT, hidden);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_until_the_user_says_otherwise() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE fork_settings (key TEXT PRIMARY KEY, value TEXT)")
            .unwrap();
        assert!(read(&conn).unwrap());
        write(&conn, false).unwrap();
        assert!(!read(&conn).unwrap());
        write(&conn, true).unwrap();
        assert!(read(&conn).unwrap());
    }
}
