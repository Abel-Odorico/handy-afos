//! The small window with the text of what is being recorded. Like the call
//! card, it never takes the focus from the app in use, so a dictation is still
//! pasted where the user was typing.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, LogicalPosition, Manager};

const LABEL: &str = "fork_live";
const WIDTH: f64 = 420.0;
const HEIGHT: f64 = 480.0;
const MARGIN: f64 = 16.0;

/// Whether it has been given its first spot.
static PLACED: AtomicBool = AtomicBool::new(false);

/// Creates the window, hidden. While a panel is created, `no_activate` turns
/// the app into one without windows, and macOS hides all it has on screen,
/// the recording overlay included. So it's done at startup, not at the first
/// click.
#[cfg(target_os = "macos")]
pub fn prepare(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if handle.get_webview_window(LABEL).is_none() {
            create(&handle);
            if let Some(window) = handle.get_webview_window(LABEL) {
                let _ = window.hide();
            }
        }
    });
}

pub fn set_open(app: &AppHandle, open: bool) {
    let handle = app.clone();
    // Windows are created, moved and shown on the main thread only.
    let _ = app.run_on_main_thread(move || {
        if !open {
            if let Some(window) = handle.get_webview_window(LABEL) {
                let _ = window.hide();
            }
            return;
        }
        if handle.get_webview_window(LABEL).is_none() {
            create(&handle);
        }
        // Only placed once: after that it stays where the user left it.
        if !PLACED.swap(true, Ordering::Relaxed) {
            if let (Some(window), Some((x, y))) =
                (handle.get_webview_window(LABEL), right_side(&handle))
            {
                let _ = window.set_position(LogicalPosition::new(x, y));
            }
        }
        if let Some(window) = handle.get_webview_window(LABEL) {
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
                "Live text: show {shown:?}, at {:?}",
                window.outer_position()
            );
        }
    });
}

/// Halfway down the right side of the screen the cursor is on: clear of the
/// call card at the top and of the recording overlay in the middle.
fn right_side(app: &AppHandle) -> Option<(f64, f64)> {
    let monitor = crate::overlay::get_monitor_with_cursor(app)?;
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let (left, top) = (
        area.position.x as f64 / scale,
        area.position.y as f64 / scale,
    );
    let (width, height) = (
        area.size.width as f64 / scale,
        area.size.height as f64 / scale,
    );
    Some((
        left + width - WIDTH - MARGIN,
        top + ((height - HEIGHT) / 2.0).max(0.0),
    ))
}

#[cfg(target_os = "macos")]
mod panel {
    use tauri::Manager;
    tauri_nspanel::tauri_panel! {
        panel!(LivePanel {
            config: {
                can_become_key_window: false,
                is_floating_panel: true
            }
        })
    }
}

#[cfg(target_os = "macos")]
fn create(app: &AppHandle) {
    use tauri_nspanel::{CollectionBehavior, PanelBuilder, PanelLevel, StyleMask};
    let built = PanelBuilder::<_, panel::LivePanel>::new(app, LABEL)
        .url(tauri::WebviewUrl::App("src/fork/live/index.html".into()))
        .title(crate::fork::brand::APP_NAME)
        .level(PanelLevel::Status)
        .size(tauri::Size::Logical(tauri::LogicalSize::new(WIDTH, HEIGHT)))
        .has_shadow(true)
        .transparent(true)
        .no_activate(crate::fork::dock::no_activate())
        .corner_radius(12.0)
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
        log::error!("Failed to create the live text window: {e}");
    }
    crate::fork::screen_privacy::apply(app, LABEL);
}

#[cfg(not(target_os = "macos"))]
fn create(app: &AppHandle) {
    let mut builder = tauri::WebviewWindowBuilder::new(
        app,
        LABEL,
        tauri::WebviewUrl::App("src/fork/live/index.html".into()),
    )
    .title(crate::fork::brand::APP_NAME)
    .inner_size(WIDTH, HEIGHT)
    .decorations(false)
    .transparent(true)
    .always_on_top(true)
    .skip_taskbar(true)
    .focusable(false)
    .focused(false)
    .visible(false);
    if let Some(data_dir) = crate::portable::data_dir() {
        builder = builder.data_directory(data_dir.join("webview"));
    }
    if let Err(e) = builder.build() {
        log::error!("Failed to create the live text window: {e}");
    }
    crate::fork::screen_privacy::apply(app, LABEL);
}
