//! Keeps one Vozerio icon in the macOS Dock.
//!
//! On macOS 27, an app that leaves the Dock while it runs leaves its icon
//! behind, and gets one more when it comes back. The dead icons stay even after
//! the app quits, until the Dock restarts. The app left the Dock in two ways:
//!
//! - Creating a floating window with `no_activate`, which takes the whole app
//!   out of the Dock for that moment. Three are created at startup, so each
//!   start showed three icons.
//! - Closing the main window, to live only in the menu bar.
//!
//! So an app that is in the Dock stays there: always while a floating window is
//! created, and on macOS 27 also when the main window closes.

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use objc2_foundation::NSProcessInfo;

/// The first macOS that leaves the icon behind.
const LEAVES_ICONS_SINCE: isize = 27;

/// For `no_activate` of a floating window. Without a Dock icon (started
/// hidden), it keeps the new window from taking the focus. With one, the app
/// has just been opened and is in front anyway.
pub fn no_activate() -> bool {
    MainThreadMarker::new().is_none_or(|main| {
        NSApplication::sharedApplication(main).activationPolicy()
            != NSApplicationActivationPolicy::Regular
    })
}

/// Whether the app can go back to living only in the menu bar.
pub fn can_leave() -> bool {
    let version = NSProcessInfo::processInfo().operatingSystemVersion();
    version.majorVersion < LEAVES_ICONS_SINCE
}
