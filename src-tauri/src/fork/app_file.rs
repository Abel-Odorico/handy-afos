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
const PROBE_FLAG: &str = "--fork-can-run";

/// Whether this process was only started to see if the app runs.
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

/// Renames the bundle of `exe` and returns the executable's new path. The old
/// name is back if `runs` says no to the new one.
fn rename(exe: &Path, runs: impl FnOnce(&Path) -> bool) -> Result<PathBuf, String> {
    let bundle = old_bundle(exe).ok_or("not named Handy.app")?;
    let renamed = bundle.with_file_name(NEW_NAME);
    if renamed.symlink_metadata().is_ok() {
        return Err(format!("{} already exists", renamed.display()));
    }
    let inside = exe.strip_prefix(bundle).map_err(|e| e.to_string())?;
    let new_exe = renamed.join(inside);
    std::fs::rename(bundle, &renamed).map_err(|e| e.to_string())?;
    if runs(&new_exe) {
        return Ok(new_exe);
    }
    std::fs::rename(&renamed, bundle)
        .map_err(|e| format!("it did not run, and the old name did not come back: {e}"))?;
    Err("it did not run with the new name".into())
}

#[cfg(target_os = "macos")]
pub use macos::rename_and_restart;

#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    use tauri::AppHandle;

    /// The first run of a renamed app may be checked by macOS first.
    const PROBE_LIMIT: Duration = Duration::from_secs(15);
    /// Kept beside the settings after a try that failed, which isn't repeated.
    const FAILED_MARK: &str = "fork-rename-failed";

    /// Call at startup, before any window. Restarts the app if it was renamed.
    pub fn rename_and_restart(app: &AppHandle) {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        if old_bundle(&exe).is_none() {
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
        // The login item points at the file; the new start registers it again.
        crate::autostart::forget_login_item();
        match rename(&exe, runs) {
            Ok(new_exe) => {
                log::info!("Renamed the app to {}", new_exe.display());
                // Or the new start would find this one and leave.
                tauri_plugin_single_instance::destroy(app);
                match Command::new(&new_exe)
                    .args(std::env::args_os().skip(1))
                    .spawn()
                {
                    Ok(_) => std::process::exit(0),
                    Err(e) => log::error!("Could not restart after the new name: {e}"),
                }
            }
            Err(e) => {
                log::warn!("Keeping the name {OLD_NAME}: {e}");
                if let Err(e) = std::fs::write(&mark, e) {
                    log::warn!("Could not note that the new name failed: {e}");
                }
            }
        }
    }

    /// Whether a company manages this Mac. Not knowing counts as yes.
    fn is_managed() -> bool {
        let answer = Command::new("/usr/bin/profiles")
            .args(["status", "-type", "enrollment"])
            .output();
        match answer {
            Ok(out) => !says_unmanaged(&String::from_utf8_lossy(&out.stdout)),
            Err(_) => true,
        }
    }

    fn runs(exe: &Path) -> bool {
        let Ok(mut child) = Command::new(exe)
            .arg(PROBE_FLAG)
            .stdin(Stdio::null())
            .spawn()
        else {
            return false;
        };
        let started = Instant::now();
        while started.elapsed() < PROBE_LIMIT {
            match child.try_wait() {
                Ok(Some(status)) => return status.success(),
                Ok(None) => std::thread::sleep(Duration::from_millis(50)),
                Err(_) => break,
            }
        }
        let _ = child.kill();
        let _ = child.wait();
        false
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
        assert!(rename(&exe, |_| false).is_err());
        assert!(exe.exists());
        assert!(!dir.path().join(NEW_NAME).exists());
    }

    #[test]
    fn another_vozerio_is_never_replaced() {
        let (dir, exe) = installed(OLD_NAME);
        fs::create_dir(dir.path().join(NEW_NAME)).unwrap();
        assert!(rename(&exe, |_| panic!("nothing to try")).is_err());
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
