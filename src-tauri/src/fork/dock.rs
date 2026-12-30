//! Keeps one Vozerio icon in the macOS Dock.
//!
//! The Dock can keep icons of an app that has already closed, with nothing
//! behind them. Two habits of the app can lead to that:
//!
//! - Leaving the Dock while running, when the window closes. macOS 27 no longer
//!   does it properly, so there the app stays in the Dock once it was shown.
//! - Starting the next copy from the one that ends, as Tauri does after an
//!   update. macOS then counts the new process as part of the old app and keeps
//!   the old one listed. A copy started that way asks macOS to open it instead.

/// The first macOS where an app can't go back to having no Dock icon.
#[cfg(any(target_os = "macos", test))]
const STAYS_SINCE: isize = 27;

#[cfg(any(target_os = "macos", test))]
fn stays(major: isize) -> bool {
    major >= STAYS_SINCE
}

/// How a process came to be.
#[cfg(any(target_os = "macos", test))]
struct Start {
    /// Opened by macOS itself: Finder, Dock, login, `open`.
    by_macos: bool,
    /// This process was already opened again once.
    again: bool,
    /// The parent ended or is another copy of the app, not a terminal.
    after_a_copy: bool,
}

#[cfg(any(target_os = "macos", test))]
fn should_reopen(start: &Start) -> bool {
    !start.by_macos && !start.again && start.after_a_copy
}

#[cfg(target_os = "macos")]
pub use macos::{open, reopen_by_macos, stays_in_dock};

#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use objc2_app_kit::NSRunningApplication;
    use objc2_foundation::{NSBundle, NSProcessInfo};
    use std::path::Path;
    use std::process::Command;
    use tauri::AppHandle;

    /// Set for the copy that macOS opened in place of this one.
    const REOPENED_ENV: &str = "VOZERIO_FORK_REOPENED";

    /// Whether the app keeps its Dock icon when the window closes.
    pub fn stays_in_dock() -> bool {
        stays(
            NSProcessInfo::processInfo()
                .operatingSystemVersion()
                .majorVersion,
        )
    }

    /// Has macOS open a new copy of the app, with this process's arguments.
    pub fn open(bundle: &Path, env: &str) -> std::io::Result<()> {
        let status = Command::new("/usr/bin/open")
            .arg("-n")
            .args(["--env", &format!("{env}=1")])
            .args(["--env", &format!("{REOPENED_ENV}=1")])
            .arg(bundle)
            .arg("--args")
            .args(std::env::args_os().skip(1))
            .status()?;
        if status.success() {
            return Ok(());
        }
        Err(std::io::Error::other(format!("open ended with {status}")))
    }

    /// Call at startup, before any window and after the older copies are gone.
    pub fn reopen_by_macos(app: &AppHandle) {
        let again = std::env::var_os(REOPENED_ENV).is_some();
        std::env::remove_var(REOPENED_ENV);
        let bundle = NSBundle::mainBundle();
        let Some(id) = bundle.bundleIdentifier() else {
            return; // Not run from an app bundle, as in `tauri dev`.
        };
        let parent = std::os::unix::process::parent_id() as i32;
        let start = Start {
            by_macos: NSRunningApplication::currentApplication()
                .launchDate()
                .is_some(),
            again,
            after_a_copy: parent == 1
                || NSRunningApplication::runningApplicationWithProcessIdentifier(parent)
                    .and_then(|app| app.bundleIdentifier())
                    .is_some_and(|parent| parent == id),
        };
        if !should_reopen(&start) {
            return;
        }
        log::info!("Started by the copy before it: asking macOS to open the app instead");
        // Or the new copy would find this one and leave.
        tauri_plugin_single_instance::destroy(app);
        match open(Path::new(&bundle.bundlePath().to_string()), REOPENED_ENV) {
            Ok(()) => std::process::exit(0),
            Err(e) => log::warn!("macOS did not open the app, going on as it is: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_stays_where_macos_cannot_take_it_back() {
        assert!(!stays(15));
        assert!(!stays(26));
        assert!(stays(27));
        assert!(stays(28));
    }

    #[test]
    fn only_a_copy_started_by_another_is_opened_again() {
        let start = |by_macos, again, after_a_copy| Start {
            by_macos,
            again,
            after_a_copy,
        };
        assert!(should_reopen(&start(false, false, true)));
        assert!(!should_reopen(&start(true, false, true)), "opened by macOS");
        assert!(!should_reopen(&start(false, true, true)), "never twice");
        assert!(
            !should_reopen(&start(false, false, false)),
            "from a terminal"
        );
    }
}
