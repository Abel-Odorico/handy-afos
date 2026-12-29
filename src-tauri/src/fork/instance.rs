//! One Vozerio at a time on macOS, also when earlier copies are still open.
//!
//! The single-instance plugin finds a running app through a socket file, and
//! any copy that closes or restarts removes that file, whoever made it. So once
//! two copies are open, or one hangs while closing, each update leaves the
//! others behind and opens one more window next to them. Here the newest copy
//! ends the older ones, and a copy that is closing gets a time limit.

#[cfg(target_os = "macos")]
pub use macos::{end_older_copies, limit_closing};

use std::time::{Duration, Instant};

#[derive(Debug, PartialEq)]
enum Outcome {
    LeftByItself,
    Quit,
    Forced,
}

/// Waits for processes that may be leaving, then asks the rest to quit, then
/// ends what still remains.
fn end(
    pids: &[i32],
    waits: [Duration; 2],
    ask: impl Fn(i32),
    force: impl Fn(i32),
) -> Vec<(i32, Outcome)> {
    let mut ended = Vec::new();
    let mut left = pids.to_vec();
    let mut wait = |left: &mut Vec<i32>, limit, outcome: fn() -> Outcome| {
        let started = Instant::now();
        loop {
            left.retain(|&pid| {
                let open = is_open(pid);
                if !open {
                    ended.push((pid, outcome()));
                }
                open
            });
            if left.is_empty() || started.elapsed() >= limit {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    wait(&mut left, waits[0], || Outcome::LeftByItself);
    left.iter().for_each(|&pid| ask(pid));
    wait(&mut left, waits[1], || Outcome::Quit);
    for pid in left {
        force(pid);
        ended.push((pid, Outcome::Forced));
    }
    ended
}

fn is_open(pid: i32) -> bool {
    // SAFETY: signal 0 only checks that the process exists.
    unsafe { libc::kill(pid, 0) == 0 }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use objc2_app_kit::NSRunningApplication;
    use objc2_foundation::NSBundle;
    use std::path::{Path, PathBuf};

    /// How long closing may take after the event loop ended. Long enough for an
    /// update to start the next copy, which ends this one sooner if it hangs.
    const CLOSING_LIMIT: Duration = Duration::from_secs(20);
    /// A copy that restarts starts the next one just before it ends.
    const LEAVING: Duration = Duration::from_secs(3);
    /// How long a copy asked to quit has before it is ended.
    const QUITTING: Duration = Duration::from_secs(5);
    /// Copies started at the same moment don't see each other yet.
    const LOOK_AGAIN: Duration = Duration::from_secs(10);

    /// Call when the event loop has ended: the process ends even if something
    /// in it hangs on the way out.
    pub fn limit_closing() {
        std::thread::spawn(|| {
            std::thread::sleep(CLOSING_LIMIT);
            // SAFETY: `_exit` only ends the process; nothing runs afterwards.
            unsafe { libc::_exit(0) }
        });
    }

    /// Ends the copies of this app opened before this one. Call after the
    /// single-instance plugin: a working copy that it finds makes this process
    /// exit there instead.
    pub fn end_older_copies(app: &tauri::AppHandle) {
        // Where the single-instance plugin puts it.
        let id = app.config().identifier.replace(['.', '-'], "_");
        let socket = PathBuf::from(format!("/tmp/{id}_si.sock"));
        end_older(&socket);
        std::thread::spawn(move || {
            std::thread::sleep(LOOK_AGAIN);
            end_older(&socket);
        });
    }

    fn end_older(socket: &Path) {
        let Some(id) = NSBundle::mainBundle().bundleIdentifier() else {
            return; // Not run from an app bundle, as in `tauri dev`.
        };
        let me = std::process::id() as i32;
        let Some(mine) = started_at(me) else {
            return;
        };
        // Only older ones, so that two that start together don't end each other.
        let older: Vec<i32> = NSRunningApplication::runningApplicationsWithBundleIdentifier(&id)
            .iter()
            .map(|app| app.processIdentifier())
            .filter(|&pid| pid > 0 && pid != me)
            .filter(|&pid| started_at(pid).is_some_and(|at| (at, pid) < (mine, me)))
            .filter(|&pid| !is_transcribing_a_file(pid))
            .collect();
        if older.is_empty() {
            return;
        }
        // A copy that quits removes the socket by its path, and by now that is
        // this one's. Out of its way until they are gone.
        let aside = socket.with_extension("aside");
        let moved = std::fs::rename(socket, &aside).is_ok();
        let app = NSRunningApplication::runningApplicationWithProcessIdentifier;
        let ended = end(
            &older,
            [LEAVING, QUITTING],
            |pid| {
                if let Some(app) = app(pid) {
                    app.terminate();
                }
            },
            |pid| {
                if let Some(app) = app(pid) {
                    app.forceTerminate();
                }
            },
        );
        if moved {
            if let Err(e) = std::fs::rename(&aside, socket) {
                log::warn!("The single-instance socket did not come back: {e}");
            }
        }
        log::info!("Older copies of the app were open: {ended:?}");
    }

    /// `--transcribe-file` from a terminal runs beside the app on purpose.
    fn is_transcribing_a_file(pid: i32) -> bool {
        std::process::Command::new("/bin/ps")
            .args(["-o", "args=", "-p", &pid.to_string()])
            .output()
            .is_ok_and(|out| {
                String::from_utf8_lossy(&out.stdout)
                    .split_whitespace()
                    .any(|arg| arg == "-f" || arg.starts_with("--transcribe-file"))
            })
    }

    /// When a process started: seconds and microseconds.
    fn started_at(pid: i32) -> Option<(u64, u64)> {
        let mut info = std::mem::MaybeUninit::<libc::proc_bsdinfo>::zeroed();
        let size = std::mem::size_of::<libc::proc_bsdinfo>() as i32;
        // SAFETY: the buffer is as large as the size given, and it is only
        // read when all of it was written.
        let info = unsafe {
            let written = libc::proc_pidinfo(
                pid,
                libc::PROC_PIDTBSDINFO,
                0,
                info.as_mut_ptr().cast(),
                size,
            );
            if written != size {
                return None;
            }
            info.assume_init()
        };
        Some((info.pbi_start_tvsec, info.pbi_start_tvusec))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_child_started_after_its_parent() {
            let mut child = std::process::Command::new("sleep")
                .arg("5")
                .spawn()
                .unwrap();
            let parent = started_at(std::process::id() as i32).unwrap();
            assert!(started_at(child.id() as i32).unwrap() > parent);
            child.kill().unwrap();
            child.wait().unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::process::Command;

    const SHORT: Duration = Duration::from_millis(300);
    const LONG: Duration = Duration::from_secs(10);

    /// Starts `sleep`, and reaps it, or its pid would still count as open.
    fn sleeping(seconds: &str) -> i32 {
        let mut child = Command::new("sleep").arg(seconds).spawn().unwrap();
        let pid = child.id() as i32;
        std::thread::spawn(move || child.wait());
        pid
    }

    fn signal(pid: i32, signal: i32) {
        unsafe { libc::kill(pid, signal) };
    }

    #[test]
    fn a_copy_that_is_leaving_is_left_alone() {
        let pid = sleeping("0.2");
        let touched = RefCell::new(Vec::new());
        let touch = |pid| touched.borrow_mut().push(pid);
        let ended = end(&[pid], [LONG, LONG], touch, touch);
        assert_eq!(ended, [(pid, Outcome::LeftByItself)]);
        assert!(touched.borrow().is_empty());
    }

    #[test]
    fn only_a_copy_that_does_not_answer_is_forced() {
        let (answers, hangs) = (sleeping("60"), sleeping("60"));
        let ended = end(
            &[answers, hangs],
            [SHORT, Duration::from_secs(1)],
            |pid| {
                if pid == answers {
                    signal(pid, libc::SIGTERM);
                }
            },
            |pid| signal(pid, libc::SIGKILL),
        );
        assert_eq!(ended, [(answers, Outcome::Quit), (hangs, Outcome::Forced)]);
        let started = Instant::now();
        while is_open(hangs) && started.elapsed() < LONG {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!is_open(hangs));
    }
}
