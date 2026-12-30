//! The small card in the corner of the screen that offers to transcribe a
//! call and stays up while one is being recorded. It never takes the focus
//! from the call.

use std::sync::Mutex;
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager};

const LABEL: &str = "fork_call";
const WIDTH: f64 = 340.0;
const MARGIN: f64 = 12.0;

/// Where the card is, while it stays up. Kept so it doesn't jump between
/// screens when only its contents change.
static CORNER: Mutex<Option<(f64, f64)>> = Mutex::new(None);

/// The next time it shows, the card goes to the screen the user is on.
pub fn move_to_user() {
    *CORNER.lock().unwrap_or_else(|p| p.into_inner()) = None;
}

/// Creates the card, hidden, so it shows at once when a call starts.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn prepare(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if handle.get_webview_window(LABEL).is_none() {
            create(&handle, 64.0);
            if let Some(window) = handle.get_webview_window(LABEL) {
                let _ = window.hide();
            }
        }
    });
}

/// A short sound of the system's, so an offer isn't missed. Handy's own
/// sounds are left out of a call's recording.
pub fn chime(app: &AppHandle) {
    let _ = app.run_on_main_thread(|| {
        #[cfg(target_os = "macos")]
        if let Some(sound) =
            objc2_app_kit::NSSound::soundNamed(&objc2_foundation::NSString::from_str("Glass"))
        {
            sound.play();
        }
    });
}

/// Shows the card at `height`, or hides it with `None`.
pub fn update(app: &AppHandle, height: Option<f64>) {
    let handle = app.clone();
    // Windows are created, moved and shown on the main thread only.
    let _ = app.run_on_main_thread(move || {
        let Some(height) = height else {
            if let Some(window) = handle.get_webview_window(LABEL) {
                let _ = window.hide();
            }
            move_to_user();
            return;
        };
        if handle.get_webview_window(LABEL).is_none() {
            create(&handle, height);
        }
        let Some(window) = handle.get_webview_window(LABEL) else {
            return;
        };
        let _ = window.set_size(LogicalSize::new(WIDTH, height));
        if let Some((x, y)) = corner(&handle) {
            let _ = window.set_position(LogicalPosition::new(x, y));
        }
        let shown = window.show();
        // Handy is seldom the app in front, and macOS may then ignore the
        // plain request.
        #[cfg(target_os = "macos")]
        {
            use tauri_nspanel::ManagerExt;
            if let Ok(panel) = handle.get_webview_panel(LABEL) {
                panel.show();
            }
        }
        log::debug!(
            "Call card: show {shown:?}, visible {:?}, at {:?}, size {:?}",
            window.is_visible(),
            window.outer_position(),
            window.outer_size()
        );
    });
}

/// Top right of the screen the user is on, below the menu bar.
fn corner(app: &AppHandle) -> Option<(f64, f64)> {
    let mut corner = CORNER.lock().unwrap_or_else(|p| p.into_inner());
    if corner.is_none() {
        *corner = corner_of_user_screen(app);
    }
    *corner
}

fn corner_of_user_screen(app: &AppHandle) -> Option<(f64, f64)> {
    let monitor = crate::overlay::get_monitor_with_cursor(app)?;
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let x = (area.position.x as f64 + area.size.width as f64) / scale - WIDTH - MARGIN;
    Some((x, area.position.y as f64 / scale + MARGIN))
}

#[cfg(target_os = "macos")]
mod panel {
    use tauri::Manager;
    tauri_nspanel::tauri_panel! {
        panel!(CallPanel {
            config: {
                can_become_key_window: false,
                is_floating_panel: true
            }
        })
    }
}

#[cfg(target_os = "macos")]
fn create(app: &AppHandle, height: f64) {
    use tauri_nspanel::{CollectionBehavior, PanelBuilder, PanelLevel, StyleMask};
    let built = PanelBuilder::<_, panel::CallPanel>::new(app, LABEL)
        .url(tauri::WebviewUrl::App("src/fork/calls/index.html".into()))
        .title(crate::fork::brand::APP_NAME)
        .level(PanelLevel::Status)
        .size(tauri::Size::Logical(LogicalSize::new(WIDTH, height)))
        .has_shadow(false)
        .transparent(true)
        .no_activate(crate::fork::dock::no_activate())
        .corner_radius(0.0)
        .style_mask(StyleMask::empty().borderless().nonactivating_panel())
        .with_window(|w| {
            w.decorations(false)
                .transparent(true)
                .focusable(false)
                .accept_first_mouse(true)
        })
        .collection_behavior(
            CollectionBehavior::new()
                .can_join_all_spaces()
                .full_screen_auxiliary(),
        )
        .build();
    if let Err(e) = built {
        log::error!("Failed to create the call card: {e}");
    }
    crate::fork::screen_privacy::apply(app, LABEL);
}

/// Calls are only detected on macOS; this keeps the card working in
/// development elsewhere.
#[cfg(not(target_os = "macos"))]
fn create(app: &AppHandle, height: f64) {
    let built = tauri::WebviewWindowBuilder::new(
        app,
        LABEL,
        tauri::WebviewUrl::App("src/fork/calls/index.html".into()),
    )
    .title(crate::fork::brand::APP_NAME)
    .inner_size(WIDTH, height)
    .decorations(false)
    .transparent(true)
    .always_on_top(true)
    .skip_taskbar(true)
    .focused(false)
    .visible(false)
    .build();
    if let Err(e) = built {
        log::error!("Failed to create the call card: {e}");
    }
    crate::fork::screen_privacy::apply(app, LABEL);
}
