//! Connecting the user's own accounts, instead of typing API keys.
//!
//! Only services whose rules let another company's app do this are here:
//! OpenAI ("Sign in with ChatGPT", for open-source apps that run on the
//! user's computer) and OpenRouter. Anthropic and Google forbid it for Claude
//! and Gemini subscriptions, and xAI only opened it to chosen partners. The
//! sources are in FORK.md; read them again before adding one.

pub mod chatgpt;
mod loopback;
mod openrouter;

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use specta::Type;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use crate::settings::{get_settings, write_settings};

/// The sign-in waiting for the browser, if any.
static PENDING: Mutex<Option<tokio::task::AbortHandle>> = Mutex::new(None);

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct Connections {
    pub chatgpt: chatgpt::Account,
    /// An OpenRouter key is saved, from a sign-in or typed.
    pub openrouter: bool,
}

pub fn init(app: &AppHandle) {
    chatgpt::init(app);
}

fn random() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| e.to_string())?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// The PKCE challenge for `verifier`.
fn s256(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier))
}

/// Follows no redirects: one could carry a token or a conversation elsewhere.
pub(super) fn http() -> Result<&'static reqwest::Client, String> {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    if let Some(client) = CLIENT.get() {
        return Ok(client);
    }
    let builder = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .pool_idle_timeout(Duration::from_secs(30))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(300));
    // The tests' servers are on this computer.
    #[cfg(test)]
    let builder = builder.no_proxy().pool_max_idle_per_host(0);
    let client = builder.build().map_err(|e| e.to_string())?;
    Ok(CLIENT.get_or_init(|| client))
}

fn set_pending(handle: Option<tokio::task::AbortHandle>) {
    let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(old) = std::mem::replace(&mut *pending, handle) {
        old.abort();
    }
}

/// The accounts connected on this computer.
#[tauri::command]
#[specta::specta]
pub fn fork_connections(app: AppHandle) -> Connections {
    let settings = get_settings(&app);
    Connections {
        chatgpt: chatgpt::account(),
        openrouter: settings
            .post_process_api_keys
            .get(openrouter::ID)
            .is_some_and(|k| !k.trim().is_empty()),
    }
}

/// Sign in to `service` (`chatgpt` or `openrouter`) in the browser. Ends when
/// the user is back, gives up or takes too long. `another` leaves the ChatGPT
/// account used before.
#[tauri::command]
#[specta::specta]
pub async fn fork_connect(app: AppHandle, service: String, another: bool) -> Result<(), String> {
    let lang = get_settings(&app).app_language;
    let browser = app.clone();
    let open = move |url: &str| {
        browser
            .opener()
            .open_url(url, None::<String>)
            .map_err(|_| "no_browser".to_string())
    };
    let task = tokio::spawn(async move {
        match service.as_str() {
            chatgpt::ID => {
                chatgpt::connect(open, another, &lang).await?;
                // The sign-in worked even if the list of models doesn't come.
                let models = chatgpt::models().await.unwrap_or_default();
                let mut settings = get_settings(&app);
                let model = settings
                    .post_process_models
                    .entry(chatgpt::ID.into())
                    .or_default();
                if let (true, Some(first)) = (model.is_empty(), models.into_iter().next()) {
                    *model = first;
                    write_settings(&app, settings);
                }
                Ok(())
            }
            openrouter::ID => {
                let key = openrouter::connect(open, &lang).await?;
                let mut settings = get_settings(&app);
                settings
                    .post_process_api_keys
                    .insert(openrouter::ID.into(), key);
                write_settings(&app, settings);
                Ok(())
            }
            _ => Err(format!("unknown service: {service}")),
        }
    });
    set_pending(Some(task.abort_handle()));
    task.await.unwrap_or_else(|_| Err("cancelled".into()))
}

/// Stop waiting for the browser.
#[tauri::command]
#[specta::specta]
pub fn fork_connect_cancel() {
    set_pending(None);
}

/// Forget an account's access on this computer. `false` when the service
/// didn't confirm that it ended the access too, so the user may want to end it
/// there; OpenRouter has no way to ask, so for it this is always `false`.
#[tauri::command]
#[specta::specta]
pub async fn fork_disconnect(app: AppHandle, service: String) -> Result<bool, String> {
    match service.as_str() {
        chatgpt::ID => chatgpt::disconnect().await,
        openrouter::ID => {
            let mut settings = get_settings(&app);
            settings
                .post_process_api_keys
                .insert(openrouter::ID.into(), String::new());
            write_settings(&app, settings);
            Ok(false)
        }
        _ => Err(format!("unknown service: {service}")),
    }
}

#[cfg(test)]
pub mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// A service on this computer. `answer` gets each request whole.
    pub struct FakeServer {
        pub url: String,
    }

    impl FakeServer {
        pub async fn start(
            answer: impl Fn(&str) -> (u16, String) + Send + Sync + 'static,
        ) -> FakeServer {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}", listener.local_addr().unwrap());
            tokio::spawn(async move {
                loop {
                    let (mut stream, _) = listener.accept().await.unwrap();
                    let mut request = Vec::new();
                    let mut buffer = [0u8; 4096];
                    loop {
                        let n = stream.read(&mut buffer).await.unwrap();
                        request.extend_from_slice(&buffer[..n]);
                        let text = String::from_utf8_lossy(&request).into_owned();
                        let Some((head, body)) = text.split_once("\r\n\r\n") else {
                            continue;
                        };
                        let length = head
                            .lines()
                            .filter_map(|l| l.split_once(": "))
                            .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
                            .map_or(0, |(_, v)| v.parse().unwrap());
                        if body.len() >= length || n == 0 {
                            break;
                        }
                    }
                    let (status, body) = answer(&String::from_utf8_lossy(&request));
                    let reply = format!(
                        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\n\
                         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(reply.as_bytes()).await;
                }
            });
            FakeServer { url }
        }
    }

    pub fn param(url: &str, name: &str) -> Option<String> {
        let url = reqwest::Url::parse(url).unwrap();
        let found = url.query_pairs().find(|(k, _)| k == name);
        found.map(|(_, v)| v.into_owned())
    }

    /// Plays the browser: goes back to the address in `back`, with `query`.
    pub fn come_back(url: &str, back: &str, query: &str) {
        let back = param(url, back).unwrap().replace("localhost", "127.0.0.1");
        let state = param(url, "state").unwrap();
        let target = format!("{back}?state={state}&{query}");
        tokio::spawn(async move { super::http().unwrap().get(target).send().await });
    }
}
