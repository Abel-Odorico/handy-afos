//! Post-processing prompts: picking one from the tray, and trying the picked
//! one on a text from the settings.

use log::{error, info};
use tauri::menu::{CheckMenuItem, Submenu};
use tauri::{AppHandle, Emitter};

use super::long_text::{self, LongOutcome};
use crate::actions::PostProcessOutcome;
use crate::settings::{get_settings, AppSettings};
use crate::{shortcut, tray};

/// Prefix of the tray items' ids; the prompt's id follows.
pub const MENU_ID: &str = "fork_prompt:";

/// What the tray's prompt submenu shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptMenu {
    active: Option<String>,
    /// `(id, name)`, in the order of the settings.
    prompts: Vec<(String, String)>,
}

/// The submenu for these settings; `None` when there's nothing to choose.
pub fn menu(settings: &AppSettings) -> Option<PromptMenu> {
    if !settings.post_process_enabled || settings.post_process_prompts.len() < 2 {
        return None;
    }
    Some(PromptMenu {
        active: settings.post_process_selected_prompt_id.clone(),
        prompts: settings
            .post_process_prompts
            .iter()
            .map(|p| (p.id.clone(), p.name.clone()))
            .collect(),
    })
}

pub fn submenu(app: &AppHandle, menu: &PromptMenu) -> tauri::Result<Submenu<tauri::Wry>> {
    let is_active = |id: &String| menu.active.as_ref() == Some(id);
    // "Prompt" is the word in both of the fork's languages.
    let label = match menu.prompts.iter().find(|(id, _)| is_active(id)) {
        Some((_, name)) => format!("Prompt ({name})"),
        None => "Prompt".to_string(),
    };
    let submenu = Submenu::with_id(app, "fork_prompts", label, true)?;
    for (id, name) in &menu.prompts {
        submenu.append(&CheckMenuItem::with_id(
            app,
            format!("{MENU_ID}{id}"),
            name,
            true,
            is_active(id),
            None::<&str>,
        )?)?;
    }
    Ok(submenu)
}

/// A click on one of the submenu's items.
pub fn picked(app: &AppHandle, item_id: &str) {
    let id = item_id.trim_start_matches(MENU_ID).to_string();
    match shortcut::set_post_process_selected_prompt(app.clone(), id) {
        Ok(()) => {
            info!("Post-processing prompt switched via tray.");
            // Keep an open settings window in sync.
            let _ = app.emit(
                "settings-changed",
                serde_json::json!({ "setting": "post_process_selected_prompt_id" }),
            );
        }
        Err(e) => error!("Failed to switch prompt via tray: {e}"),
    }
    tray::rebuild_tray_menu(app);
}

/// The prompts or the choice changed in the settings: refresh the tray.
#[tauri::command]
#[specta::specta]
pub fn fork_prompts_changed(app: AppHandle) {
    tray::update_tray_menu(&app);
}

/// Run the selected prompt on `text`, exactly as a dictation would.
#[tauri::command]
#[specta::specta]
pub async fn fork_try_prompt(app: AppHandle, text: String) -> Result<String, String> {
    let settings = get_settings(&app);
    match long_text::post_process(&settings, &text).await {
        LongOutcome::Processed(PostProcessOutcome::Done(result)) if !result.trim().is_empty() => {
            Ok(result)
        }
        LongOutcome::Processed(PostProcessOutcome::Skipped) => Ok(String::new()),
        LongOutcome::Processed(_) => Err("failed".into()),
        LongOutcome::TimedOut => Err("timeout".into()),
        LongOutcome::TooLong => Err("too_long".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{get_default_settings, LLMPrompt};

    fn settings(prompts: usize) -> AppSettings {
        let mut s = get_default_settings();
        s.post_process_enabled = true;
        s.post_process_prompts = (0..prompts)
            .map(|i| LLMPrompt {
                id: format!("p{i}"),
                name: format!("Prompt {i}"),
                prompt: "x".into(),
            })
            .collect();
        s.post_process_selected_prompt_id = Some("p1".into());
        s
    }

    #[test]
    fn the_submenu_needs_a_choice_and_post_processing_on() {
        assert_eq!(menu(&settings(1)), None);
        let mut s = settings(2);
        let shown = menu(&s).expect("menu");
        assert_eq!(shown.active.as_deref(), Some("p1"));
        assert_eq!(shown.prompts[0], ("p0".into(), "Prompt 0".into()));
        s.post_process_enabled = false;
        assert_eq!(menu(&s), None);
    }
}
