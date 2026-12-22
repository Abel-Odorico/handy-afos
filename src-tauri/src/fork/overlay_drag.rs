//! Lets the user drag the recording overlay, and keeps it where they left it.
//!
//! Upstream always places the overlay at the top or bottom center of the
//! screen with the cursor. It still picks the screen and the window size; this
//! module only replaces the resulting spot, through [`adjust`].
//!
//! The spot is the center of the pill (the control row), saved as a fraction
//! of the screen. So it means the same on any screen, a disconnected one can't
//! strand the overlay, and it survives the window changing size between states.
//! The card is drawn flush to one edge of its window, which grows away from
//! it: an overlay in the upper half of the screen grows down, otherwise up.

use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use log::warn;
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::settings::{self, OverlayPosition};
use crate::{input, overlay, portable};

const FILE: &str = "overlay_position.json";

/// Height of the pill with its borders: `--ov-base-h` in RecordingOverlay.css.
const PILL_HEIGHT: f64 = 42.0;

/// Position and size, in the units the platform places windows with: logical
/// on macOS and Linux, physical on Windows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The center of the pill, from 0 to 1 across and down the screen.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Spot {
    x: f64,
    y: f64,
}

struct State {
    /// Read from disk on first use.
    loaded: bool,
    spot: Option<Spot>,
    /// From the cursor to the center of the pill when it was last pressed.
    grab: Option<(f64, f64)>,
    /// While dragging, where the center of the pill is being taken.
    drag: Option<(f64, f64)>,
    /// Center of the pill where the overlay was last placed. `None` where Handy
    /// doesn't choose the coordinates (Wayland), so there is nothing to drag.
    placed: Option<(f64, f64)>,
    edge: OverlayPosition,
}

static STATE: Mutex<State> = Mutex::new(State {
    loaded: false,
    spot: None,
    grab: None,
    drag: None,
    placed: None,
    edge: OverlayPosition::Bottom,
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Where upstream should put the overlay window, given the spot it chose
/// (`window`), the screen and the scale of the card in the units of `window`.
pub fn adjust(
    app: &AppHandle,
    screen: Rect,
    window: Rect,
    scale: f64,
    default_edge: OverlayPosition,
) -> (f64, f64) {
    let mut state = state();
    if !state.loaded {
        state.loaded = true;
        state.spot = load(app);
    }
    state.place(screen, window, PILL_HEIGHT * scale, default_edge)
}

impl State {
    fn place(
        &mut self,
        screen: Rect,
        window: Rect,
        pill: f64,
        default_edge: OverlayPosition,
    ) -> (f64, f64) {
        let wanted = match (self.drag, self.spot) {
            (Some(center), _) => Some(center),
            (None, Some(spot)) => Some((
                screen.x + spot.x * screen.width,
                screen.y + spot.y * screen.height,
            )),
            (None, None) => None,
        };

        let (x, y) = match wanted {
            None => {
                self.edge = default_edge;
                (window.x, window.y)
            }
            Some((center_x, center_y)) => {
                // Flipping the card under the user's hand would make it jump.
                if self.drag.is_none() {
                    self.edge = if center_y < screen.y + screen.height / 2.0 {
                        OverlayPosition::Top
                    } else {
                        OverlayPosition::Bottom
                    };
                }
                let y = match self.edge {
                    OverlayPosition::Top => center_y - pill / 2.0,
                    OverlayPosition::Bottom => center_y + pill / 2.0 - window.height,
                };
                (
                    within(
                        center_x - window.width / 2.0,
                        window.width,
                        screen.x,
                        screen.width,
                    ),
                    within(y, window.height, screen.y, screen.height),
                )
            }
        };

        let center = (
            x + window.width / 2.0,
            match self.edge {
                OverlayPosition::Top => y + pill / 2.0,
                OverlayPosition::Bottom => y + window.height - pill / 2.0,
            },
        );
        self.placed = Some(center);
        if self.drag.is_some() {
            self.spot = Some(Spot {
                x: (center.0 - screen.x) / screen.width,
                y: (center.1 - screen.y) / screen.height,
            });
        }
        (x, y)
    }
}

/// Keeps a window of `size` inside the screen.
fn within(at: f64, size: f64, start: f64, length: f64) -> f64 {
    at.min(start + length - size).max(start)
}

fn cursor(app: &AppHandle) -> Option<(f64, f64)> {
    let _ = input::get_cursor_position(app);
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_millis()
        % 2000;
    Some((300.0 + n as f64 / 10.0, 400.0 + n as f64 / 20.0))
}

#[tauri::command]
#[specta::specta]
pub fn fork_tmp_probe(text: String) {
    eprintln!("PROBE {text}");
}

/// The window edge the card is drawn against, for the overlay's layout.
#[tauri::command]
#[specta::specta]
pub fn fork_overlay_edge(app: AppHandle) -> OverlayPosition {
    let state = state();
    match state.placed {
        Some(_) => state.edge,
        None => settings::get_settings(&app).overlay_position,
    }
}

/// The overlay was pressed. It may be a click: only a move starts a drag, but
/// by then the cursor is no longer where it took hold of the pill.
#[tauri::command]
#[specta::specta]
pub fn fork_overlay_drag_start(app: AppHandle) {
    let cursor = cursor(&app);
    let mut state = state();
    state.grab = state
        .placed
        .zip(cursor)
        .map(|(center, cursor)| (center.0 - cursor.0, center.1 - cursor.1));
}

/// Follows the cursor. The page only says that it moved: its own coordinates
/// are relative to the window being moved.
#[tauri::command]
#[specta::specta]
pub fn fork_overlay_drag_move(app: AppHandle) {
    let Some(cursor) = cursor(&app) else { return };
    {
        let mut state = state();
        let Some(grab) = state.grab else { return };
        state.drag = Some((cursor.0 + grab.0, cursor.1 + grab.1));
    }
    overlay::update_overlay_position(&app);
}

/// Drops the overlay and remembers the spot. Returns the edge to draw against.
#[tauri::command]
#[specta::specta]
pub fn fork_overlay_drag_end(app: AppHandle) -> OverlayPosition {
    let dropped = {
        let mut state = state();
        state.grab = None;
        state.drag.take().and(state.spot)
    };
    if let Some(spot) = dropped {
        save(&app, spot);
        overlay::update_overlay_position(&app);
    }
    fork_overlay_edge(app)
}

/// Puts the overlay back where the Handy settings say.
#[tauri::command]
#[specta::specta]
pub fn fork_overlay_reset(app: AppHandle) -> OverlayPosition {
    forget(&app);
    overlay::update_overlay_position(&app);
    fork_overlay_edge(app)
}

/// Drops the saved spot, without moving the overlay yet.
pub fn forget(app: &AppHandle) {
    {
        let mut state = state();
        state.loaded = true;
        state.spot = None;
        state.grab = None;
        state.drag = None;
    }
    if let Some(path) = path(app) {
        if let Err(e) = fs::remove_file(path) {
            if e.kind() != std::io::ErrorKind::NotFound {
                warn!("Couldn't forget the overlay position: {e}");
            }
        }
    }
}

fn path(app: &AppHandle) -> Option<PathBuf> {
    portable::app_data_dir(app).ok().map(|dir| dir.join(FILE))
}

fn load(app: &AppHandle) -> Option<Spot> {
    let text = fs::read_to_string(path(app)?).ok()?;
    match serde_json::from_str(&text) {
        Ok(spot) => Some(spot),
        Err(e) => {
            warn!("Ignoring an unreadable overlay position: {e}");
            None
        }
    }
}

fn save(app: &AppHandle, spot: Spot) {
    let Some(path) = path(app) else { return };
    let written = serde_json::to_string(&spot)
        .map_err(std::io::Error::from)
        .and_then(|text| fs::write(path, text));
    if let Err(e) = written {
        warn!("Couldn't save the overlay position: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect {
        x: 0.0,
        y: 0.0,
        width: 1440.0,
        height: 900.0,
    };
    const COMPACT: (f64, f64) = (266.0, 50.0);
    const LIVE: (f64, f64) = (400.0, 120.0);

    fn fresh() -> State {
        State {
            loaded: true,
            spot: None,
            grab: None,
            drag: None,
            placed: None,
            edge: OverlayPosition::Bottom,
        }
    }

    fn place(state: &mut State, screen: Rect, size: (f64, f64)) -> (f64, f64) {
        let window = Rect {
            x: 587.0,
            y: 835.0,
            width: size.0,
            height: size.1,
        };
        state.place(screen, window, PILL_HEIGHT, OverlayPosition::Bottom)
    }

    fn drag_to(state: &mut State, screen: Rect, size: (f64, f64), center: (f64, f64)) {
        state.drag = Some(center);
        place(state, screen, size);
        state.drag = None;
    }

    #[test]
    fn stays_where_upstream_puts_it_until_dragged() {
        let mut state = fresh();
        assert_eq!(place(&mut state, SCREEN, COMPACT), (587.0, 835.0));
        assert_eq!(state.edge, OverlayPosition::Bottom);
        assert_eq!(state.spot, None);
    }

    #[test]
    fn pill_keeps_its_place_when_the_window_changes_size() {
        for y in [300.0, 700.0] {
            let mut state = fresh();
            place(&mut state, SCREEN, COMPACT);
            drag_to(&mut state, SCREEN, COMPACT, (500.0, y));
            for size in [COMPACT, LIVE, COMPACT] {
                place(&mut state, SCREEN, size);
                let (x, placed_y) = state.placed.unwrap();
                assert!((x - 500.0).abs() < 0.01 && (placed_y - y).abs() < 0.01);
            }
        }
    }

    #[test]
    fn grows_away_from_the_nearest_edge() {
        let mut state = fresh();
        drag_to(&mut state, SCREEN, COMPACT, (500.0, 100.0));
        place(&mut state, SCREEN, LIVE);
        assert_eq!(state.edge, OverlayPosition::Top);
        drag_to(&mut state, SCREEN, COMPACT, (500.0, 800.0));
        place(&mut state, SCREEN, LIVE);
        assert_eq!(state.edge, OverlayPosition::Bottom);
    }

    #[test]
    fn never_leaves_the_screen() {
        let mut state = fresh();
        for center in [(-300.0, -300.0), (5000.0, 5000.0)] {
            drag_to(&mut state, SCREEN, COMPACT, center);
            for size in [COMPACT, LIVE] {
                let (x, y) = place(&mut state, SCREEN, size);
                assert!(x >= 0.0 && x + size.0 <= SCREEN.width);
                assert!(y >= 0.0 && y + size.1 <= SCREEN.height);
            }
        }
    }

    #[test]
    fn keeps_the_same_relative_spot_on_another_screen() {
        let mut state = fresh();
        let second = Rect {
            x: -1920.0,
            y: -200.0,
            width: 1920.0,
            height: 1080.0,
        };
        drag_to(&mut state, second, COMPACT, (-960.0, 610.0));
        // The second screen is gone: same fraction of the one that is left.
        place(&mut state, SCREEN, COMPACT);
        let (x, y) = state.placed.unwrap();
        assert!((x - 720.0).abs() < 0.01 && (y - 675.0).abs() < 0.01);
    }
}
