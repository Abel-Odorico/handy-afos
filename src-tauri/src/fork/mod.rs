//! Fork-only features, kept apart from upstream Handy code so that syncing
//! with upstream stays a clean merge. Upstream files only gain the few lines
//! that register what lives here (see `FORK.md` at the repository root).

pub mod ai;
#[cfg(any(target_os = "macos", all(test, unix)))]
pub mod app_file;
pub mod ask;
pub mod backup;
pub mod brand;
pub mod calls;
pub mod connect;
pub mod dashboard;
pub mod db;
#[cfg(target_os = "macos")]
pub mod dock;
mod due;
pub mod files;
#[cfg(any(target_os = "macos", all(test, unix)))]
pub mod instance;
pub mod iphone;
mod iphone_export;
pub mod live;
pub mod long_text;
pub mod minimized;
mod names;
pub mod overlay_drag;
pub mod overlay_stop;
pub mod own_voice;
pub mod places;
pub mod prompts;
pub mod recall;
pub mod screen_privacy;
pub mod send;
pub mod speakers;
pub mod suggest;
pub mod summaries;
mod summary_prompts;
pub mod sync;
pub mod tags;
pub mod tasks;
pub mod turns;
pub mod voice_worker;
pub mod voices;
