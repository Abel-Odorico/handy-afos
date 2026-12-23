//! Reads a call app's own mute through the Accessibility permission Handy
//! already has: the mute button (or Zoom's menu item) says what pressing it
//! would do. Read only; nothing is ever pressed.

use objc2_app_kit::{NSApplicationActivationPolicy, NSWorkspace};
use objc2_core_foundation::{CFArray, CFBoolean, CFRetained, CFString, CFType};
use std::ptr::NonNull;
use std::time::{Duration, Instant};

use super::tracker::{identify, is_meeting_window, meeting_code, CallApp, Meeting};
use super::voice::{read_label, Mute};

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXUIElementCreateApplication(pid: i32) -> *mut CFType;
    fn AXUIElementSetMessagingTimeout(element: &CFType, seconds: f32) -> i32;
    fn AXUIElementCopyAttributeValue(
        element: &CFType,
        attribute: &CFString,
        value: *mut *mut CFType,
    ) -> i32;
    fn AXUIElementSetAttributeValue(element: &CFType, attribute: &CFString, value: &CFType) -> i32;
}

/// A page can be huge; a reading may not take long.
const SCAN_FOR: Duration = Duration::from_millis(900);
const MAX_ELEMENTS: usize = 6000;
/// The button found is read directly; the whole window again this often.
const RESCAN_EVERY: Duration = Duration::from_secs(15);
/// Scanning in vain costs the call app something, so not on every reading.
const RETRY_EVERY: Duration = Duration::from_secs(1);

type Element = CFRetained<CFType>;

fn copy(element: &CFType, attribute: &str) -> Option<Element> {
    let mut value = std::ptr::null_mut();
    // SAFETY: valid element and out-pointer; a value comes back retained.
    unsafe {
        if AXUIElementCopyAttributeValue(element, &CFString::from_str(attribute), &mut value) != 0 {
            return None;
        }
        NonNull::new(value).map(|v| CFRetained::from_raw(v))
    }
}

fn text(element: &CFType, attribute: &str) -> Option<String> {
    let value = copy(element, attribute)?;
    value.downcast_ref::<CFString>().map(|s| s.to_string())
}

fn children(element: &CFType, attribute: &str) -> Vec<Element> {
    let Some(value) = copy(element, attribute) else {
        return Vec::new();
    };
    let Some(array) = value.downcast_ref::<CFArray>() else {
        return Vec::new();
    };
    // SAFETY: accessibility arrays of elements hold only CF objects.
    let array: &CFArray<CFType> = unsafe { array.cast_unchecked() };
    array.iter().collect()
}

/// What this element says about the mute, if it is that button.
fn read(element: &CFType) -> Mute {
    if !matches!(
        text(element, "AXRole").as_deref(),
        Some("AXButton" | "AXCheckBox" | "AXMenuItem")
    ) {
        return Mute::Unknown;
    }
    ["AXTitle", "AXDescription"]
        .into_iter()
        .filter_map(|a| text(element, a))
        .map(|label| read_label(&label))
        .find(|m| *m != Mute::Unknown)
        .unwrap_or(Mute::Unknown)
}

/// The accessibility elements of this app's running copies.
fn running(app: CallApp) -> Vec<Element> {
    let elements: Vec<Element> = NSWorkspace::sharedWorkspace()
        .runningApplications()
        .iter()
        .filter(|a| a.activationPolicy() == NSApplicationActivationPolicy::Regular)
        .filter(|a| {
            a.bundleIdentifier()
                .is_some_and(|id| identify(&id.to_string()) == Some(app))
        })
        .filter_map(|a| {
            // SAFETY: returns a retained element, or null.
            unsafe {
                NonNull::new(AXUIElementCreateApplication(a.processIdentifier()))
                    .map(|e| CFRetained::from_raw(e))
            }
        })
        .collect();
    for element in &elements {
        // SAFETY: a valid element. An app that hangs must not hang this.
        unsafe { AXUIElementSetMessagingTimeout(element, 0.5) };
    }
    elements
}

/// The app's meeting window, if it has one. Titles need nothing extra
/// from the app, unlike the contents of its pages.
pub fn meeting_window(app: CallApp) -> Option<Meeting> {
    // SAFETY: no arguments.
    if unsafe { AXIsProcessTrusted() } == 0 {
        return None;
    }
    let titles: Vec<String> = running(app)
        .iter()
        .flat_map(|e| children(e, "AXWindows"))
        .filter_map(|window| text(&window, "AXTitle"))
        .filter(|title| is_meeting_window(app, title))
        .collect();
    (!titles.is_empty()).then(|| Meeting {
        app,
        code: titles.iter().find_map(|title| meeting_code(title)),
    })
}

pub struct MuteReader {
    app: CallApp,
    elements: Vec<Element>,
    button: Option<Element>,
    scanned: Option<Instant>,
}

// SAFETY: accessibility elements are immutable references that any thread may
// use; the reader itself is used by one thread at a time.
unsafe impl Send for MuteReader {}

impl MuteReader {
    pub fn new(app: CallApp) -> Self {
        let elements = running(app);
        let reader = Self {
            app,
            elements,
            button: None,
            scanned: None,
        };
        reader.expose_pages(true);
        reader
    }

    /// Browsers and web-based apps only describe their pages when asked to.
    fn expose_pages(&self, on: bool) {
        if self.app.id == "zoom" {
            return;
        }
        for element in &self.elements {
            for attribute in ["AXManualAccessibility", "AXEnhancedUserInterface"] {
                // SAFETY: valid objects; apps without the attribute refuse it.
                unsafe {
                    AXUIElementSetAttributeValue(
                        element,
                        &CFString::from_str(attribute),
                        CFBoolean::new(on),
                    )
                };
            }
        }
    }

    pub fn read(&mut self) -> Mute {
        // SAFETY: no arguments.
        if unsafe { AXIsProcessTrusted() } == 0 {
            return Mute::Unknown;
        }
        let since_scan = self.scanned.map(|t| t.elapsed());
        if let Some(button) = &self.button {
            let mute = read(button);
            if mute != Mute::Unknown && since_scan.is_some_and(|t| t < RESCAN_EVERY) {
                return mute;
            }
        } else if since_scan.is_some_and(|t| t < RETRY_EVERY) {
            return Mute::Unknown;
        }
        self.scan()
    }

    /// Looks for the button everywhere. "Muted" anywhere wins: a wrong
    /// "muted" loses some speech, a wrong "open" records what it must not.
    fn scan(&mut self) -> Mute {
        let began = Instant::now();
        self.button = None;
        let mut queue: std::collections::VecDeque<Element> = self
            .elements
            .iter()
            .flat_map(|e| {
                if self.app.id == "zoom" {
                    copy(e, "AXMenuBar").into_iter().collect()
                } else {
                    children(e, "AXWindows")
                }
            })
            .collect();
        let mut found = Mute::Unknown;
        let mut seen = 0;
        while let Some(element) = queue.pop_front() {
            seen += 1;
            if seen > MAX_ELEMENTS || began.elapsed() > SCAN_FOR {
                // Part of the window went unread, a "muted" button maybe.
                found = Mute::Unknown;
                self.button = None;
                break;
            }
            match read(&element) {
                Mute::Unknown => queue.extend(children(&element, "AXChildren")),
                mute => {
                    found = mute;
                    self.button = Some(element);
                    if mute == Mute::Muted {
                        break;
                    }
                }
            }
        }
        self.scanned = Some(Instant::now());
        found
    }
}

impl Drop for MuteReader {
    fn drop(&mut self) {
        self.expose_pages(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs the Accessibility permission and Chrome showing
    /// `scripts/fork-fake-meet.html`, whose button changes every 5 seconds.
    #[test]
    #[ignore]
    fn follows_the_mute_button_of_a_page_in_chrome() {
        // SAFETY: no arguments.
        println!("trusted {}", unsafe { AXIsProcessTrusted() });
        let mut reader = MuteReader::new(super::super::tracker::by_id("chrome").unwrap());
        println!("{} app(s)", reader.elements.len());
        let mut seen = Vec::new();
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(25) {
            let began = Instant::now();
            let mute = reader.read();
            if seen.last() != Some(&mute) {
                println!(
                    "{:?}: {mute:?}, read in {:?}",
                    start.elapsed(),
                    began.elapsed()
                );
                seen.push(mute);
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        assert!(seen.contains(&Mute::Open) && seen.contains(&Mute::Muted));
    }
}
