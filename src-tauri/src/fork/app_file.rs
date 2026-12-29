//! Gives an app installed as `Handy.app` its own name, `Vozerio.app`.
//!
//! An update replaces what is inside the app and keeps the file's name, so
//! apps installed before the new name still show up as "Handy" in Finder and
//! Spotlight. The first start after an update renames the file, tries whether
//! macOS runs it from there, and puts the old name back if not.
//!
//! A Mac managed by a company is left as it is: its rules may know the app by
//! its file, and a new name could leave the user without it.

use std::path::{Path, PathBuf};

const OLD_NAME: &str = "Handy.app";
const NEW_NAME: &str = "Vozerio.app";
/// Hidden first argument: the app only says that it can run.
#[cfg(target_os = "macos")]
const PROBE_FLAG: &str = "--fork-can-run";

/// Whether this process was only started to see if the app runs.
#[cfg(target_os = "macos")]
pub fn is_probe() -> bool {
    std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == PROBE_FLAG)
}

/// The app bundle of an executable, when it still has the old name.
fn old_bundle(exe: &Path) -> Option<&Path> {
    let bundle = exe.ancestors().nth(3)?;
    let inside = exe.strip_prefix(bundle).ok()?;
    (inside.parent()? == Path::new("Contents/MacOS") && bundle.file_name()? == OLD_NAME)
        .then_some(bundle)
}

#[derive(Debug, PartialEq)]
enum NotRenamed {
    /// Nothing was tried, or the file could not be moved: worth trying again.
    Now(String),
    /// macOS did not run the app with its new name.
    Refused(String),
}

/// Renames the bundle of `exe` and returns the executable's new path. The old
/// name is back if `runs` says no to the new one.
fn rename(exe: &Path, runs: impl FnOnce(&Path) -> bool) -> Result<PathBuf, NotRenamed> {
    let now = |why: String| NotRenamed::Now(why);
    let bundle = old_bundle(exe).ok_or_else(|| now(format!("not named {OLD_NAME}")))?;
    let renamed = bundle.with_file_name(NEW_NAME);
    if renamed.symlink_metadata().is_ok() {
        return Err(now(format!("{} already exists", renamed.display())));
    }
    let inside = exe.strip_prefix(bundle).map_err(|e| now(e.to_string()))?;
    let new_exe = renamed.join(inside);
    std::fs::rename(bundle, &renamed).map_err(|e| now(e.to_string()))?;
    if runs(&new_exe) {
        return Ok(new_exe);
    }
    std::fs::rename(&renamed, bundle).map_err(|e| {
        NotRenamed::Refused(format!("it did not run, and the old name is not back: {e}"))
    })?;
    Err(NotRenamed::Refused(
        "it did not run with the new name".into(),
    ))
}

#[cfg(target_os = "macos")]
pub use macos::rename_and_restart;

#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use std::process::{Command, Output, Stdio};
    use std::time::{Duration, Instant};
    use tauri::AppHandle;

    /// The first run of a renamed app may be checked by macOS first.
    const PROBE_LIMIT: Duration = Duration::from_secs(15);
    const ASK_LIMIT: Duration = Duration::from_secs(3);
    /// Kept beside the settings after a try that failed, which isn't repeated.
    const FAILED_MARK: &str = "fork-rename-failed";

    /// Set for the start that follows the new name.
    const RENAMED_ENV: &str = "VOZERIO_FORK_RENAMED";

    /// Opening at login is registered for the app's file, so it is registered
    /// again after the new name. macOS can take half a minute to answer, so not
    /// on the main thread.
    fn follow_with_login_item(app: &AppHandle) {
        if std::env::var_os(RENAMED_ENV).is_none() {
            return;
        }
        std::env::remove_var(RENAMED_ENV);
        if crate::settings::get_settings(app).autostart_enabled {
            std::thread::spawn(crate::autostart::renew_login_item);
        }
    }

    /// Call at startup, before any window. Restarts the app if it was renamed.
    pub fn rename_and_restart(app: &AppHandle) {
        follow_with_login_item(app);
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let Some(bundle) = old_bundle(&exe) else {
            return;
        };
        if bundle.with_file_name(NEW_NAME).exists() {
            log::info!("Keeping the name {OLD_NAME}: there is a {NEW_NAME} beside it");
            return;
        }
        let Ok(data) = crate::portable::app_data_dir(app) else {
            return;
        };
        let mark = data.join(FAILED_MARK);
        if mark.exists() {
            return;
        }
        if is_managed() {
            log::info!("Keeping the name {OLD_NAME}: this Mac is managed, or it could not be told");
            return;
        }
        log::info!("Trying the name {NEW_NAME} for the app's file");
        match rename(&exe, runs) {
            Ok(new_exe) => {
                log::info!("Renamed the app to {}", new_exe.display());
                // Or the new start would find this one and leave.
                tauri_plugin_single_instance::destroy(app);
                match Command::new(&new_exe)
                    .args(std::env::args_os().skip(1))
                    .env(RENAMED_ENV, "1")
                    .spawn()
                {
                    Ok(_) => std::process::exit(0),
                    Err(e) => {
                        log::error!("Could not restart after the new name: {e}");
                        let _ = std::fs::rename(bundle.with_file_name(NEW_NAME), bundle);
                    }
                }
            }
            Err(NotRenamed::Now(e)) => log::warn!("Keeping the name {OLD_NAME} for now: {e}"),
            Err(NotRenamed::Refused(e)) => {
                log::warn!("Keeping the name {OLD_NAME}: {e}");
                if let Err(e) = std::fs::write(&mark, e) {
                    log::warn!("Could not note that the new name failed: {e}");
                }
            }
        }
    }

    /// Whether a company manages this Mac. Not knowing counts as yes.
    fn is_managed() -> bool {
        let mut command = Command::new("/usr/bin/profiles");
        command.args(["status", "-type", "enrollment"]);
        let answer = finish(command.stdout(Stdio::piped()), ASK_LIMIT);
        !answer.is_some_and(|out| says_unmanaged(&String::from_utf8_lossy(&out.stdout)))
    }

    fn runs(exe: &Path) -> bool {
        finish(Command::new(exe).arg(PROBE_FLAG), PROBE_LIMIT)
            .is_some_and(|out| out.status.success())
    }

    /// Runs a command that says little, for at most `limit`.
    fn finish(command: &mut Command, limit: Duration) -> Option<Output> {
        let mut child = command.stdin(Stdio::null()).spawn().ok()?;
        let started = Instant::now();
        while started.elapsed() < limit {
            match child.try_wait() {
                Ok(Some(_)) => return child.wait_with_output().ok(),
                Ok(None) => std::thread::sleep(Duration::from_millis(50)),
                Err(_) => break,
            }
        }
        let _ = child.kill();
        let _ = child.wait();
        None
    }
}

/// Reads `profiles status -type enrollment`.
fn says_unmanaged(answer: &str) -> bool {
    let says_no = |what: &str| {
        answer.lines().any(|line| {
            line.trim()
                .strip_prefix(what)
                .is_some_and(|rest| rest.trim() == "No")
        })
    };
    says_no("Enrolled via DEP:") && says_no("MDM enrollment:")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const INSIDE: &str = "Contents/MacOS/handy";

    fn installed(name: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join(name).join(INSIDE);
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        fs::write(&exe, "app").unwrap();
        (dir, exe)
    }

    #[test]
    fn the_app_gets_its_name() {
        let (dir, exe) = installed(OLD_NAME);
        let new_exe = rename(&exe, |new| new.exists()).unwrap();
        assert_eq!(new_exe, dir.path().join(NEW_NAME).join(INSIDE));
        assert_eq!(fs::read_to_string(new_exe).unwrap(), "app");
        assert!(!dir.path().join(OLD_NAME).exists());
    }

    #[test]
    fn the_old_name_comes_back_if_the_new_one_does_not_run() {
        let (dir, exe) = installed(OLD_NAME);
        assert!(matches!(
            rename(&exe, |_| false),
            Err(NotRenamed::Refused(_))
        ));
        assert!(exe.exists());
        assert!(!dir.path().join(NEW_NAME).exists());
    }

    #[test]
    fn another_vozerio_is_never_replaced() {
        let (dir, exe) = installed(OLD_NAME);
        fs::create_dir(dir.path().join(NEW_NAME)).unwrap();
        assert!(matches!(
            rename(&exe, |_| panic!("nothing to try")),
            Err(NotRenamed::Now(_))
        ));
        assert!(exe.exists());
    }

    #[test]
    fn other_names_stay() {
        for name in ["Vozerio.app", "Handy-anterior.app", "handy"] {
            let (_dir, exe) = installed(name);
            assert!(rename(&exe, |_| panic!("nothing to try")).is_err());
            assert!(exe.exists());
        }
        assert!(old_bundle(Path::new("/Handy.app/target/debug/handy")).is_none());
        assert!(old_bundle(Path::new("/usr/bin/handy")).is_none());
    }

    #[test]
    fn only_a_clear_no_means_unmanaged() {
        assert!(says_unmanaged("Enrolled via DEP: No\nMDM enrollment: No\n"));
        for managed in [
            "Enrolled via DEP: No\nMDM enrollment: Yes (User Approved)\nMDM server: https://x\n",
            "Enrolled via DEP: Yes\nMDM enrollment: No\n",
            "MDM enrollment: No\n",
            "",
        ] {
            assert!(!says_unmanaged(managed), "{managed}");
        }
    }
}
