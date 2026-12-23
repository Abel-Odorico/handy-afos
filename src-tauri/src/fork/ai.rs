//! The language model behind the fork's summaries.
//!
//! It reuses the providers, keys and models of Handy's post-processing, but
//! has its own choice of provider and its own consent. Nothing runs until the
//! user picks a provider, and a provider outside this computer also needs the
//! user to allow that exact host. The check lives here, next to the request,
//! so no screen can skip it: if the address changes, the consent no longer
//! matches and the text stays put.

use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::time::Duration;
use tauri::AppHandle;

use super::connect::chatgpt;
use super::db::{self, open};
use crate::settings::{
    get_settings, AppSettings, PostProcessProvider, APPLE_INTELLIGENCE_PROVIDER_ID,
};

const KEY_PROVIDER: &str = "ai_provider";
const KEY_ALLOWED_HOST: &str = "ai_allowed_host";
const KEY_AUTO: &str = "ai_auto";

/// How much text goes in one request. Apple's on-device model reads 4096
/// tokens in all, instructions and answer included, and Ollama's default
/// context is the same size and silently drops what doesn't fit.
const APPLE_CHARS: usize = 6_000;
const LOCAL_CHARS: usize = 9_000;
const EXTERNAL_CHARS: usize = 60_000;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(300);

/// A provider the user can choose for summaries.
#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct AiProviderOption {
    pub id: String,
    pub label: String,
    pub model: String,
    /// Where the text would be sent; `None` when it stays on this computer.
    pub external_host: Option<String>,
    pub has_key: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct AiStatus {
    /// The chosen provider; `None` while summaries are off.
    pub provider: Option<AiProviderOption>,
    pub options: Vec<AiProviderOption>,
    /// Why summaries can't run yet: `not_configured`, `no_model`, `no_key`,
    /// `needs_consent`, `chatgpt_sign_in` or `apple_unavailable`. `None` when
    /// they can.
    pub problem: Option<String>,
    /// Summarize new long conversations without asking.
    pub auto: bool,
    /// What went wrong the last time that happened, if it did.
    pub auto_error: Option<String>,
}

/// Everything one request needs, once it's allowed to go out.
#[derive(Debug)]
pub struct Target {
    provider: PostProcessProvider,
    model: String,
    api_key: String,
    pub external_host: Option<String>,
}

impl Target {
    /// Characters of text per request.
    pub fn chunk_chars(&self) -> usize {
        if self.provider.id == APPLE_INTELLIGENCE_PROVIDER_ID {
            APPLE_CHARS
        } else if self.external_host.is_none() {
            LOCAL_CHARS
        } else {
            EXTERNAL_CHARS
        }
    }

    /// What to show as the summary's author.
    pub fn label(&self) -> String {
        if self.provider.id == APPLE_INTELLIGENCE_PROVIDER_ID {
            self.provider.label.clone()
        } else {
            format!("{} · {}", self.provider.label, self.model)
        }
    }
}

fn get(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT value FROM fork_settings WHERE key = ?1",
            [key],
            |r| r.get(0),
        )
        .optional()?)
}

fn set(conn: &Connection, key: &str, value: Option<&str>) -> Result<()> {
    match value {
        Some(v) => conn.execute(
            "INSERT OR REPLACE INTO fork_settings (key, value) VALUES (?1, ?2)",
            params![key, v],
        )?,
        None => conn.execute("DELETE FROM fork_settings WHERE key = ?1", [key])?,
    };
    Ok(())
}

pub fn auto_enabled(conn: &Connection) -> bool {
    matches!(get(conn, KEY_AUTO), Ok(Some(v)) if v == "1")
}

/// Where a provider sends text: `None` for this computer. An address that
/// can't be read counts as external.
pub(super) fn external_host(provider: &PostProcessProvider, model: &str) -> Option<String> {
    if provider.id == APPLE_INTELLIGENCE_PROVIDER_ID {
        return None;
    }
    let host = reqwest::Url::parse(&provider.base_url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
        .unwrap_or_else(|| provider.base_url.clone());
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    let loopback = bare == "localhost"
        || bare.ends_with(".localhost")
        || bare
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback());
    if !loopback {
        return Some(host);
    }
    // Ollama serves its cloud models through the local address.
    let model = model.trim().to_ascii_lowercase();
    if model.ends_with("-cloud") || model.ends_with(":cloud") {
        return Some("ollama.com".to_string());
    }
    None
}

fn model_of(settings: &AppSettings, id: &str) -> String {
    settings
        .post_process_models
        .get(id)
        .map(|m| m.trim().to_string())
        .unwrap_or_default()
}

fn key_of(settings: &AppSettings, id: &str) -> String {
    settings
        .post_process_api_keys
        .get(id)
        .map(|k| k.trim().to_string())
        .unwrap_or_default()
}

/// Whether there's a key, or a signed-in account in its place.
fn has_access(settings: &AppSettings, id: &str) -> bool {
    if id == chatgpt::ID {
        return chatgpt::account().connected;
    }
    !key_of(settings, id).is_empty()
}

/// What `provider` still lacks to be used, but for the consent.
pub(super) fn missing(settings: &AppSettings, provider: &PostProcessProvider) -> Option<String> {
    let id = provider.id.as_str();
    let code = if id == chatgpt::ID && !has_access(settings, id) {
        "chatgpt_sign_in"
    // Only the custom provider can be a server that takes no key. The key
    // comes first because the list of models needs it.
    } else if id != "custom" && id != APPLE_INTELLIGENCE_PROVIDER_ID && !has_access(settings, id) {
        "no_key"
    } else if model_of(settings, id).is_empty() {
        "no_model"
    } else if id == APPLE_INTELLIGENCE_PROVIDER_ID && !apple_available() {
        "apple_unavailable"
    } else {
        return None;
    };
    Some(code.into())
}

pub(super) fn option_of(
    settings: &AppSettings,
    provider: &PostProcessProvider,
) -> AiProviderOption {
    let model = model_of(settings, &provider.id);
    AiProviderOption {
        id: provider.id.clone(),
        label: provider.label.clone(),
        external_host: external_host(provider, &model),
        model,
        has_key: has_access(settings, &provider.id),
    }
}

/// The chosen provider ready to use, or the code of what's missing.
pub fn resolve(conn: &Connection, settings: &AppSettings) -> Result<Target, String> {
    let id = get(conn, KEY_PROVIDER)
        .map_err(|e| e.to_string())?
        .ok_or("not_configured")?;
    let provider = settings
        .post_process_provider(&id)
        .ok_or("not_configured")?
        .clone();
    if let Some(problem) = missing(settings, &provider) {
        return Err(problem);
    }
    let model = model_of(settings, &id);
    let external_host = external_host(&provider, &model);
    if let Some(host) = &external_host {
        let allowed = get(conn, KEY_ALLOWED_HOST).map_err(|e| e.to_string())?;
        if allowed.as_ref() != Some(host) {
            return Err("needs_consent".into());
        }
    }
    Ok(Target {
        provider,
        model,
        api_key: key_of(settings, &id),
        external_host,
    })
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn apple_available() -> bool {
    crate::apple_intelligence::check_apple_intelligence_availability()
}

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
fn apple_available() -> bool {
    false
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
async fn ask_apple(instructions: &str, text: &str) -> Result<String, String> {
    let (instructions, text) = (instructions.to_string(), text.to_string());
    // The bridge blocks its thread until the model answers.
    tauri::async_runtime::spawn_blocking(move || {
        crate::apple_intelligence::process_text_with_system_prompt(&instructions, &text, 0)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
async fn ask_apple(_instructions: &str, _text: &str) -> Result<String, String> {
    Err("apple_unavailable".into())
}

/// Like `ask_apple`, in plain text. The request above fills in a field meant
/// for cleaned transcripts, which would push an answer towards repeating what
/// it read.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
async fn ask_apple_plainly(instructions: &str, text: &str) -> Result<String, String> {
    let (instructions, text) = (instructions.to_string(), text.to_string());
    tauri::async_runtime::spawn_blocking(move || {
        crate::apple_intelligence::clean_dictation(&instructions, &text)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
async fn ask_apple_plainly(_instructions: &str, _text: &str) -> Result<String, String> {
    Err("apple_unavailable".into())
}

/// Some models put their reasoning in the answer.
fn without_thinking(s: &str) -> &str {
    match s.trim_start().strip_prefix("<think>") {
        Some(rest) => rest.split_once("</think>").map_or(s, |(_, answer)| answer),
        None => s,
    }
    .trim()
}

/// One request: `instructions`, then `text` marked as data.
pub async fn ask(target: &Target, instructions: &str, text: &str) -> Result<String, String> {
    send(target, instructions, text, false).await
}

/// Like `ask`, for an answer in plain prose instead of a report.
pub async fn ask_plainly(
    target: &Target,
    instructions: &str,
    text: &str,
) -> Result<String, String> {
    send(target, instructions, text, true).await
}

async fn send(
    target: &Target,
    instructions: &str,
    text: &str,
    plainly: bool,
) -> Result<String, String> {
    let body = format!("<transcript>\n{text}\n</transcript>");
    let request = async {
        if target.provider.id == APPLE_INTELLIGENCE_PROVIDER_ID {
            if plainly {
                // It marks the text by itself.
                return ask_apple_plainly(instructions, text).await.map(Some);
            }
            return ask_apple(instructions, &body).await.map(Some);
        }
        // Same providers for which Handy's post-processing skips reasoning.
        let no_reasoning = matches!(target.provider.id.as_str(), "custom" | "openrouter");
        crate::llm_client::send_chat_completion(
            &target.provider,
            target.api_key.clone(),
            &target.model,
            format!("{instructions}\n\n{body}"),
            no_reasoning,
        )
        .await
    };
    let answer = tokio::time::timeout(REQUEST_TIMEOUT, request)
        .await
        .map_err(|_| "timeout".to_string())??
        .unwrap_or_default();
    let answer = without_thinking(&answer);
    if answer.is_empty() {
        return Err("empty_answer".into());
    }
    Ok(answer.to_string())
}

pub(super) fn status(conn: &Connection, settings: &AppSettings) -> Result<AiStatus> {
    let chosen = get(conn, KEY_PROVIDER)?;
    Ok(AiStatus {
        provider: chosen
            .and_then(|id| settings.post_process_provider(&id))
            .map(|p| option_of(settings, p)),
        options: settings
            .post_process_providers
            .iter()
            .map(|p| option_of(settings, p))
            .collect(),
        problem: resolve(conn, settings).err(),
        auto: auto_enabled(conn),
        auto_error: super::summaries::last_auto_error(),
    })
}

/// Changing provider withdraws the consent and turns automatic summaries off,
/// so neither carries over from a local model to a service.
fn choose(conn: &Connection, provider_id: Option<&str>) -> Result<()> {
    set(conn, KEY_PROVIDER, provider_id)?;
    set(conn, KEY_ALLOWED_HOST, None)?;
    set(conn, KEY_AUTO, None)
}

pub(super) fn with_db<T>(
    app: &AppHandle,
    run: impl FnOnce(&Connection) -> Result<T>,
) -> Result<T, String> {
    db::path(app)
        .and_then(|p| open(&p))
        .and_then(|conn| run(&conn))
        .map_err(|e| e.to_string())
}

/// How summaries are set up, and what's missing for them to run.
#[tauri::command]
#[specta::specta]
pub fn fork_ai_status(app: AppHandle) -> Result<AiStatus, String> {
    with_db(&app, |conn| status(conn, &get_settings(&app)))
}

/// Choose the provider for summaries; `None` turns them off.
#[tauri::command]
#[specta::specta]
pub fn fork_ai_set_provider(app: AppHandle, provider_id: Option<String>) -> Result<(), String> {
    with_db(&app, |conn| choose(conn, provider_id.as_deref()))
}

/// Allow sending conversations to `host`, or withdraw that with `None`.
#[tauri::command]
#[specta::specta]
pub fn fork_ai_allow_host(app: AppHandle, host: Option<String>) -> Result<(), String> {
    with_db(&app, |conn| {
        if host.is_none() {
            set(conn, KEY_AUTO, None)?;
        }
        set(conn, KEY_ALLOWED_HOST, host.as_deref())
    })
}

/// Summarize new long conversations without asking.
#[tauri::command]
#[specta::specta]
pub fn fork_ai_set_auto(app: AppHandle, enabled: bool) -> Result<(), String> {
    with_db(&app, |conn| set(conn, KEY_AUTO, enabled.then_some("1")))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::settings::get_default_settings;

    /// Settings whose custom provider points at `url`.
    pub fn settings_for(url: &str, model: &str) -> AppSettings {
        let mut s = get_default_settings();
        s.post_process_provider_mut("custom").unwrap().base_url = url.into();
        s.post_process_models.insert("custom".into(), model.into());
        s
    }

    pub fn choose_custom(conn: &Connection) {
        choose(conn, Some("custom")).unwrap();
    }

    fn db() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = open(&dir.path().join("d.db")).unwrap();
        (dir, conn)
    }

    #[test]
    fn nothing_runs_until_a_provider_is_chosen() {
        let (_dir, conn) = db();
        let s = settings_for("http://localhost:11434/v1", "llama");
        assert_eq!(resolve(&conn, &s).unwrap_err(), "not_configured");
        choose_custom(&conn);
        assert_eq!(resolve(&conn, &s).unwrap().external_host, None);
    }

    #[test]
    fn an_external_host_needs_its_own_consent() {
        let (_dir, conn) = db();
        choose_custom(&conn);
        let a = settings_for("https://a.example/v1", "m");
        assert_eq!(resolve(&conn, &a).unwrap_err(), "needs_consent");
        set(&conn, KEY_ALLOWED_HOST, Some("a.example")).unwrap();
        assert!(resolve(&conn, &a).is_ok());
        // Another address, even with the same provider, asks again.
        let b = settings_for("https://b.example/v1", "m");
        assert_eq!(resolve(&conn, &b).unwrap_err(), "needs_consent");
        // So does choosing the provider again.
        set(&conn, KEY_AUTO, Some("1")).unwrap();
        choose_custom(&conn);
        assert_eq!(resolve(&conn, &a).unwrap_err(), "needs_consent");
        assert!(!auto_enabled(&conn));
    }

    #[test]
    fn only_this_computer_counts_as_local() {
        let host = |url: &str, model: &str| {
            let s = settings_for(url, model);
            external_host(s.post_process_provider("custom").unwrap(), model)
        };
        assert_eq!(host("http://localhost:1/v1", "m"), None);
        assert_eq!(host("http://127.0.0.1:1/v1", "m"), None);
        assert_eq!(host("http://[::1]:1/v1", "m"), None);
        assert_eq!(
            host("http://192.168.0.5:1/v1", "m").as_deref(),
            Some("192.168.0.5")
        );
        assert_eq!(
            host("http://localhost.evil.com/v1", "m").as_deref(),
            Some("localhost.evil.com")
        );
        assert_eq!(
            host("http://localhost:1/v1", "gpt-oss:120b-cloud").as_deref(),
            Some("ollama.com")
        );
        assert!(host("not a url", "m").is_some());
    }

    #[test]
    fn a_service_needs_a_key() {
        let (_dir, conn) = db();
        choose(&conn, Some("openai")).unwrap();
        let mut s = get_default_settings();
        assert_eq!(resolve(&conn, &s).unwrap_err(), "no_key");
        s.post_process_api_keys.insert("openai".into(), "k".into());
        assert_eq!(resolve(&conn, &s).unwrap_err(), "no_model");
        choose(&conn, Some(chatgpt::ID)).unwrap();
        assert_eq!(resolve(&conn, &s).unwrap_err(), "chatgpt_sign_in");
    }

    #[test]
    fn thinking_is_dropped() {
        assert_eq!(without_thinking("<think>a</think>\nb"), "b");
        assert_eq!(without_thinking(" b "), "b");
    }
}
