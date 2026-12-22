//! The recording overlay's button that ends the recording and transcribes it,
//! for when the shortcut isn't at hand.

use tauri::{AppHandle, Manager};

use crate::TranscriptionCoordinator;

/// Ends the current recording, as its shortcut would. Does nothing if there is
/// none.
#[tauri::command]
#[specta::specta]
pub fn fork_overlay_stop(app: AppHandle) {
    if let Some(coordinator) = app.try_state::<TranscriptionCoordinator>() {
        coordinator.stop_recording();
    }
}
