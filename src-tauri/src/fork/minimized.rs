//! What the user minimized to the menu bar: the call card and the window with
//! the live text. The tray menu brings them back, and a word next to the icon
//! says that a call is waiting for an answer or being recorded.

use std::sync::{Mutex, PoisonError};

use tauri::menu::MenuItem;
use tauri::{tray::TrayIcon, AppHandle, Manager};

use super::{calls, live};
use crate::{settings, tray};

/// Prefix of the tray items' ids.
pub const MENU_ID: &str = "fork_minimized:";
const CALL: &str = "fork_minimized:call";
const LIVE: &str = "fork_minimized:live";

/// The call card while it's away, with the app's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinimizedCall {
    Offer(Option<&'static str>),
    Recording(Option<&'static str>),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Minimized {
    call: Option<MinimizedCall>,
    live: bool,
}

/// What the menu bar shows now.
static SHOWN: Mutex<Minimized> = Mutex::new(Minimized {
    call: None,
    live: false,
});

pub fn current() -> Minimized {
    Minimized {
        call: calls::minimized_card(),
        live: live::is_minimized(),
    }
}

/// The tray's texts come from Handy's translation files, which the fork leaves
/// alone; these are in the fork's two languages.
fn portuguese(locale: &str) -> bool {
    locale.starts_with("pt")
}

fn call_label(call: MinimizedCall, pt: bool) -> String {
    match (call, pt) {
        (MinimizedCall::Offer(Some(app)), true) => format!("Transcrever a chamada em {app}…"),
        (MinimizedCall::Offer(Some(app)), false) => format!("Transcribe the call in {app}…"),
        (MinimizedCall::Offer(None), true) => "Transcrever a chamada…".into(),
        (MinimizedCall::Offer(None), false) => "Transcribe the call…".into(),
        (MinimizedCall::Recording(_), true) => "Mostrar a gravação da chamada".into(),
        (MinimizedCall::Recording(_), false) => "Show the call recording".into(),
    }
}

/// The tray menu's lines for what is minimized.
pub fn items(
    app: &AppHandle,
    minimized: &Minimized,
    locale: &str,
) -> tauri::Result<Vec<MenuItem<tauri::Wry>>> {
    let pt = portuguese(locale);
    let mut items = Vec::new();
    if let Some(call) = minimized.call {
        let label = call_label(call, pt);
        items.push(MenuItem::with_id(app, CALL, label, true, None::<&str>)?);
    }
    if minimized.live {
        let label = if pt {
            "Mostrar o texto ao vivo"
        } else {
            "Show the live text"
        };
        items.push(MenuItem::with_id(app, LIVE, label, true, None::<&str>)?);
    }
    Ok(items)
}

/// A click on one of those lines.
pub fn picked(app: &AppHandle, id: &str) {
    match id {
        CALL => calls::restore(app),
        LIVE => live::fork_live_show(app.clone(), true),
        _ => {}
    }
}

/// The word next to the icon.
fn title(minimized: &Minimized, pt: bool) -> Option<&'static str> {
    match (minimized.call?, pt) {
        (MinimizedCall::Offer(_), true) => Some("Chamada"),
        (MinimizedCall::Offer(_), false) => Some("Call"),
        (MinimizedCall::Recording(_), true) => Some("Gravando"),
        (MinimizedCall::Recording(_), false) => Some("Recording"),
    }
}

/// Something was minimized or came back: tell the menu bar.
pub fn refresh(app: &AppHandle) {
    let Some(icon) = app.try_state::<TrayIcon>() else {
        return;
    };
    let now = current();
    {
        let mut shown = SHOWN.lock().unwrap_or_else(PoisonError::into_inner);
        if *shown == now {
            return;
        }
        *shown = now.clone();
    }
    let locale = settings::get_settings(app).app_language;
    // On macOS `None` would leave the old text there.
    let word = title(&now, portuguese(&locale)).unwrap_or_default();
    if let Err(e) = icon.set_title(Some(word)) {
        log::warn!("Could not change the menu bar's text: {e}");
    }
    tray::update_tray_menu(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_bar_only_speaks_of_minimized_calls() {
        let mut m = Minimized {
            call: None,
            live: true,
        };
        assert_eq!(title(&m, true), None);
        m.call = Some(MinimizedCall::Offer(Some("Zoom")));
        assert_eq!(title(&m, true), Some("Chamada"));
        assert_eq!(
            call_label(m.call.unwrap(), true),
            "Transcrever a chamada em Zoom…"
        );
        m.call = Some(MinimizedCall::Recording(None));
        assert_eq!(title(&m, false), Some("Recording"));
    }
}
