//! Reads a call app's own mute through the Accessibility permission Handy
//! already has: the mute button (or Zoom's menu item) says what pressing it
//! would do. Read only; nothing is ever pressed.

use objc2_app_kit::{NSApplicationActivationPolicy, NSWorkspace};
use objc2_core_foundation::{CFArray, CFBoolean, CFRetained, CFString, CFType};
use objc2_foundation::{NSDictionary, NSNumber, NSObject, NSString};
use std::collections::VecDeque;
use std::ptr::NonNull;
use std::time::{Duration, Instant};

use super::tracker::{identify, is_meeting_window, meeting_code, CallApp, Meeting};
use super::voice::{read_label, without_names, Mute};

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
    fn AXUIElementCopyParameterizedAttributeValue(
        element: &CFType,
        attribute: &CFString,
        parameter: &CFType,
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
    copy(element, attribute).map_or_else(Vec::new, elements)
}

/// The page's buttons that speak of a microphone. The browser looks for them
/// itself, in one request, however big the page. `None` if it can't.
fn microphone_buttons(page: &CFType) -> Option<Vec<Element>> {
    let key = NSString::from_str;
    let keys = [
        key("AXDirection"),
        key("AXResultsLimit"),
        key("AXSearchKey"),
        key("AXSearchText"),
    ];
    let keys: Vec<&NSString> = keys.iter().map(|k| &**k).collect();
    let (next, limit) = (key("AXDirectionNext"), NSNumber::new_i32(200));
    // "Mic" is in every label `read_label` knows from web pages.
    let (button, text) = (key("AXButtonSearchKey"), key("mic"));
    let query = NSDictionary::from_slices(
        &keys,
        &[
            &next as &NSObject,
            &limit as &NSObject,
            &button as &NSObject,
            &text as &NSObject,
        ],
    );
    let mut value = std::ptr::null_mut();
    // SAFETY: NSDictionary and CFDictionary, a CFType, are toll-free bridged;
    // valid element and out-pointer; a value comes back retained.
    let found = unsafe {
        let status = AXUIElementCopyParameterizedAttributeValue(
            page,
            &CFString::from_static_str("AXUIElementsForSearchPredicate"),
            &*(objc2::rc::Retained::as_ptr(&query) as *const CFType),
            &mut value,
        );
        if status != 0 {
            return None;
        }
        CFRetained::from_raw(NonNull::new(value)?)
    };
    Some(elements(found))
}

fn elements(value: Element) -> Vec<Element> {
    let Some(array) = value.downcast_ref::<CFArray>() else {
        return Vec::new();
    };
    // SAFETY: accessibility arrays of elements hold only CF objects.
    let array: &CFArray<CFType> = unsafe { array.cast_unchecked() };
    array.iter().collect()
}

/// What this element says about the mute, if it is that button.
fn read(element: &CFType) -> Mute {
    match text(element, "AXRole") {
        Some(role) => read_as(element, &role),
        None => Mute::Unknown,
    }
}

fn labels(element: &CFType) -> impl Iterator<Item = String> + '_ {
    ["AXTitle", "AXDescription"]
        .into_iter()
        .filter_map(|a| text(element, a))
}

fn read_as(element: &CFType, role: &str) -> Mute {
    if !matches!(role, "AXButton" | "AXCheckBox" | "AXMenuItem") {
        return Mute::Unknown;
    }
    labels(element)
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
    /// What the last scan went through, for the log.
    report: String,
    /// Off, the page is read element by element, as when a browser can't
    /// search it.
    search: bool,
}

/// One scan's work.
struct Scan {
    began: Instant,
    seen: usize,
    pages: usize,
    /// Labels of microphone buttons that said nothing about the user's own.
    doubtful: Vec<String>,
}

impl Scan {
    fn over(&self) -> bool {
        self.seen > MAX_ELEMENTS || self.began.elapsed() > SCAN_FOR
    }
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
            report: String::new(),
            search: true,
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

    /// Looks for the button in the meeting's window, and in the others only
    /// if it isn't there. A person may have dozens of windows and tabs, too
    /// many to go through in the time a reading has.
    fn scan(&mut self) -> Mute {
        self.button = None;
        let mut scan = Scan {
            began: Instant::now(),
            seen: 0,
            pages: 0,
            doubtful: Vec::new(),
        };
        let (meeting, others): (Vec<Element>, Vec<Element>) = if self.app.id == "zoom" {
            let menus = self.elements.iter().filter_map(|e| copy(e, "AXMenuBar"));
            (menus.collect(), Vec::new())
        } else {
            self.elements
                .iter()
                .flat_map(|e| children(e, "AXWindows"))
                .partition(|window| {
                    text(window, "AXTitle").is_some_and(|t| is_meeting_window(self.app, &t))
                })
        };
        let windows = (meeting.len(), others.len());
        let mut found = Mute::Unknown;
        for group in [meeting, others] {
            if found == Mute::Unknown && !scan.over() {
                found = self.look_in(group, &mut scan);
            }
        }
        self.report = format!(
            "{} meeting and {} other windows, {} pages, {} elements in {:?}{}; microphone buttons not understood: {:?}",
            windows.0,
            windows.1,
            scan.pages,
            scan.seen,
            scan.began.elapsed(),
            if scan.over() { " (gave up)" } else { "" },
            scan.doubtful,
        );
        self.scanned = Some(Instant::now());
        found
    }

    /// "Muted" anywhere wins: a wrong "muted" loses some speech, a wrong
    /// "open" records what it must not.
    fn look_in(&mut self, roots: Vec<Element>, scan: &mut Scan) -> Mute {
        let mut queue = VecDeque::from(roots);
        let mut found = Mute::Unknown;
        while let Some(element) = queue.pop_front() {
            scan.seen += 1;
            if scan.over() {
                // Part of the window went unread, a "muted" button maybe.
                self.button = None;
                return Mute::Unknown;
            }
            let role = text(&element, "AXRole").unwrap_or_default();
            if role == "AXWebArea" && self.search {
                if let Some(buttons) = microphone_buttons(&element) {
                    scan.pages += 1;
                    for button in buttons {
                        match read(&button) {
                            Mute::Unknown if scan.doubtful.len() < 5 => scan
                                .doubtful
                                .extend(labels(&button).map(|l| without_names(&l))),
                            Mute::Unknown => {}
                            mute => {
                                found = mute;
                                self.button = Some(button);
                                if mute == Mute::Muted {
                                    return found;
                                }
                            }
                        }
                    }
                    continue;
                }
            }
            match read_as(&element, &role) {
                // A browser may have hundreds of tabs; there's nothing in them.
                Mute::Unknown
                    if matches!(role.as_str(), "AXRadioButton" | "AXStaticText" | "AXImage") => {}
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
        found
    }

    /// What the last scan went through.
    pub fn report(&self) -> &str {
        &self.report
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
    /// `scripts/fork-fake-meet.html#meet-big`, whose button changes every 5
    /// seconds, on a page too big to go through one element at a time.
    #[test]
    #[ignore]
    fn follows_the_mute_button_of_a_page_in_chrome() {
        // SAFETY: no arguments.
        println!("trusted {}", unsafe { AXIsProcessTrusted() });
        let mut reader = MuteReader::new(super::super::tracker::by_id("chrome").unwrap());
        println!("{} app(s)", reader.elements.len());
        std::thread::sleep(Duration::from_secs(4));
        reader.search = false;
        println!("one by one: {:?}, {}", reader.scan(), reader.report());
        reader.search = true;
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
        println!("{}", reader.report());
        assert!(seen.contains(&Mute::Open) && seen.contains(&Mute::Muted));
    }
}
