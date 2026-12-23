//! Where each task that reads the user's words runs: on this computer, or at
//! which service. It reads the same settings the tasks do, so the screen can't
//! say one thing while another happens.

use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::Arc;
use tauri::{AppHandle, Manager};

use super::ai::{self, AiProviderOption};
use crate::managers::model::ModelManager;
use crate::settings::{get_settings, AppSettings};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum Task {
    /// Speech to text, and telling the voices apart.
    Transcription,
    /// Post-processing a dictation.
    Dictation,
    Summaries,
    Questions,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct Place {
    pub task: Task,
    /// `false` while the user hasn't turned it on.
    pub on: bool,
    /// Who does it, such as `Whisper Large` or `OpenAI`.
    pub provider: Option<String>,
    /// The provider's model, when that says more than its name.
    pub model: Option<String>,
    /// Where the text goes; `None` when it stays on this computer.
    pub host: Option<String>,
    /// Why it can't work yet: a code from `AiStatus::problem`, or `no_prompt`.
    pub problem: Option<String>,
}

impl Place {
    fn new(task: Task, on: bool, who: Option<AiProviderOption>, problem: Option<String>) -> Self {
        let who = who.filter(|_| on);
        let named = |o: &AiProviderOption| {
            let same = o.model.is_empty() || o.model.eq_ignore_ascii_case(&o.label);
            let apple = o.id == crate::settings::APPLE_INTELLIGENCE_PROVIDER_ID;
            (!same && !apple).then(|| o.model.clone())
        };
        Self {
            task,
            on,
            model: who.as_ref().and_then(named),
            host: who.as_ref().and_then(|o| o.external_host.clone()),
            provider: who.map(|o| o.label),
            problem: problem.filter(|_| on),
        }
    }
}

fn dictation(settings: &AppSettings) -> Place {
    let provider = settings.active_post_process_provider();
    let prompt = settings
        .post_process_selected_prompt_id
        .as_ref()
        .and_then(|id| settings.post_process_prompts.iter().find(|p| &p.id == id));
    let problem = match provider {
        None => Some("not_configured".into()),
        Some(p) => ai::missing(settings, p).or_else(|| {
            let empty = prompt.is_none_or(|p| p.prompt.trim().is_empty());
            empty.then(|| "no_prompt".into())
        }),
    };
    Place::new(
        Task::Dictation,
        settings.post_process_enabled,
        provider.map(|p| ai::option_of(settings, p)),
        problem,
    )
}

/// Where each task runs with the settings as they are now.
#[tauri::command]
#[specta::specta]
pub fn fork_places(app: AppHandle) -> Result<Vec<Place>, String> {
    let settings = get_settings(&app);
    let status = ai::with_db(&app, |conn| ai::status(conn, &settings))?;
    let writer = |task| {
        Place::new(
            task,
            status.provider.is_some(),
            status.provider.clone(),
            status.problem.clone(),
        )
    };
    let model = app
        .try_state::<Arc<ModelManager>>()
        .and_then(|m| m.get_model_info(&settings.selected_model));
    Ok(vec![
        // Handy only transcribes on this computer.
        Place {
            task: Task::Transcription,
            on: true,
            problem: model.is_none().then(|| "no_voice_model".into()),
            provider: model.map(|m| m.name),
            model: None,
            host: None,
        },
        dictation(&settings),
        writer(Task::Summaries),
        writer(Task::Questions),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fork::ai::tests::settings_for;

    #[test]
    fn a_dictation_goes_where_its_provider_is() {
        let mut s = settings_for("https://a.example/v1", "m");
        s.post_process_provider_id = "custom".into();
        s.post_process_selected_prompt_id = Some(s.post_process_prompts[0].id.clone());
        s.post_process_enabled = true;
        let place = dictation(&s);
        assert_eq!(place.host.as_deref(), Some("a.example"));
        assert_eq!(place.problem, None);

        s.post_process_selected_prompt_id = None;
        assert_eq!(dictation(&s).problem.as_deref(), Some("no_prompt"));

        // Off, nothing goes anywhere, whatever is set up.
        s.post_process_enabled = false;
        let place = dictation(&s);
        assert!(!place.on && place.host.is_none() && place.problem.is_none());
    }

    #[test]
    fn a_service_without_a_key_shows_as_a_problem() {
        let mut s = settings_for("http://localhost:1/v1", "m");
        s.post_process_enabled = true;
        s.post_process_provider_id = "anthropic".into();
        s.post_process_models
            .insert("anthropic".into(), "claude".into());
        let place = dictation(&s);
        assert_eq!(place.problem.as_deref(), Some("no_key"));
        assert_eq!(place.host.as_deref(), Some("api.anthropic.com"));
    }
}
