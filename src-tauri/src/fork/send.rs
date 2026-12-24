//! Sending a text the user has just read to a place they connected: a Slack
//! channel or an agent. Nothing here runs by itself; each message is one click.
//!
//! Both are plain HTTPS addresses that the service gives the user: an incoming
//! webhook for Slack (one per channel) and a webhook for agents, such as a
//! routine of Grok Bot. There is no account to sign in to and Vozerio can't
//! read anything back from them.
//!
//! The addresses let anyone who has them post, so they're treated like keys:
//! `destinations.json` is readable by the user only, stays out of exports,
//! backups, sync and logs, and the UI gets just the name and the host.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use specta::Type;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use tauri::AppHandle;

use super::brand::APP_NAME;
use super::connect::http;
use super::files::write_private;

pub const FILE: &str = "destinations.json";
const TIMEOUT: Duration = Duration::from_secs(30);
/// Slack's limits for a section's text and for blocks in a message.
const SECTION_CHARS: usize = 3000;
const MAX_BLOCKS: usize = 50;

/// Held while the file is read and written back.
static FILE_LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum DestinationKind {
    /// An incoming webhook, which posts to one channel.
    Slack,
    /// Any address that takes JSON, with an optional key.
    Agent,
}

#[derive(Clone, Serialize, Deserialize)]
struct Saved {
    id: String,
    kind: DestinationKind,
    name: String,
    url: String,
    key: Option<String>,
}

/// What the UI knows about a destination: never its address or key.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct Destination {
    pub id: String,
    pub kind: DestinationKind,
    pub name: String,
    pub host: String,
}

impl From<&Saved> for Destination {
    fn from(saved: &Saved) -> Self {
        let url = reqwest::Url::parse(&saved.url).ok();
        Self {
            id: saved.id.clone(),
            kind: saved.kind,
            name: saved.name.clone(),
            host: url
                .and_then(|u| u.host_str().map(str::to_string))
                .unwrap_or_default(),
        }
    }
}

fn file(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = crate::portable::app_data_dir(app).map_err(|e| e.to_string())?;
    Ok(dir.join(FILE))
}

fn read(path: &Path) -> Result<Vec<Saved>, String> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e.to_string()),
    }
}

fn change<T>(path: &Path, edit: impl FnOnce(&mut Vec<Saved>) -> T) -> Result<T, String> {
    let _lock = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut all = read(path)?;
    let result = edit(&mut all);
    let bytes = serde_json::to_vec(&all).map_err(|e| e.to_string())?;
    write_private(path, &bytes).map_err(|e| e.to_string())?;
    Ok(result)
}

/// The address, if text may be sent there.
fn check_url(kind: DestinationKind, url: &str) -> Result<String, String> {
    let url = reqwest::Url::parse(url.trim()).map_err(|_| "bad_url")?;
    let host = url.host_str().unwrap_or_default();
    match kind {
        DestinationKind::Slack => {
            let slack = ["hooks.slack.com", "hooks.slack-gov.com"].contains(&host);
            // Workflow addresses are on the same host but take other fields.
            if url.scheme() != "https" || !slack || !url.path().starts_with("/services/") {
                return Err("bad_slack_url".into());
            }
        }
        DestinationKind::Agent => {
            let local = ["localhost", "127.0.0.1", "[::1]"].contains(&host);
            if url.scheme() != "https" && !(url.scheme() == "http" && local) {
                return Err("bad_url".into());
            }
        }
    }
    Ok(url.into())
}

fn new_destination(
    kind: DestinationKind,
    name: &str,
    url: &str,
    key: Option<String>,
) -> Result<Saved, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("no_name".into());
    }
    // Copied whole from Grok Bot, the header comes with these words.
    let key = key.map(|k| {
        let k = k.trim();
        let k = k.strip_prefix("Authorization:").unwrap_or(k).trim();
        k.strip_prefix("Bearer ").unwrap_or(k).trim().to_string()
    });
    Ok(Saved {
        id: uuid::Uuid::new_v4().to_string(),
        kind,
        name: name.into(),
        url: check_url(kind, url)?,
        key: key.filter(|k| !k.is_empty() && kind == DestinationKind::Agent),
    })
}

/// Slack reads `<...>` as links and mentions, such as `<!channel>`.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Splits `text` into pieces of at most `max` characters once escaped,
/// between paragraphs if possible, then lines, then anywhere.
fn pieces(text: &str, max: usize) -> Vec<String> {
    let mut pieces: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut size = 0;
    let mut add = |part: &str, joint: &str| {
        let length = part.chars().count();
        if size > 0 && size + joint.len() + length > max {
            pieces.push(std::mem::take(&mut current));
            size = 0;
        }
        if size > 0 {
            current.push_str(joint);
            size += joint.len();
        }
        current.push_str(part);
        size += length;
    };
    for paragraph in text.split("\n\n").filter(|p| !p.trim().is_empty()) {
        let whole = escape(paragraph);
        if whole.chars().count() <= max {
            add(&whole, "\n\n");
            continue;
        }
        for (i, line) in paragraph.lines().enumerate() {
            let joint = if i == 0 { "\n\n" } else { "\n" };
            // Cut before escaping, so that no `&amp;` is broken in two.
            let mut rest = String::new();
            let mut length = 0;
            let mut first = true;
            for c in line.chars() {
                let c = escape(&c.to_string());
                if length + c.chars().count() > max {
                    add(&rest, if first { joint } else { "" });
                    first = false;
                    rest.clear();
                    length = 0;
                }
                length += c.chars().count();
                rest.push_str(&c);
            }
            add(&rest, if first { joint } else { "" });
        }
    }
    if !current.is_empty() {
        pieces.push(current);
    }
    pieces
}

/// `text` has the marks Slack reads: `*bold*` and "• ".
fn slack_message(title: &str, text: &str) -> Result<Value, String> {
    let sections = pieces(text, SECTION_CHARS);
    if sections.len() > MAX_BLOCKS {
        return Err("too_long".into());
    }
    let blocks: Vec<Value> = sections
        .iter()
        .map(|section| {
            json!({
                "type": "section",
                "expand": true,
                // `verbatim`: an "@everyone" in the text is just text.
                "text": { "type": "mrkdwn", "text": section, "verbatim": true },
            })
        })
        .collect();
    // `text` is what the notification shows.
    Ok(json!({ "text": escape(title), "blocks": blocks }))
}

fn agent_message(title: &str, text: &str) -> Value {
    json!({ "source": APP_NAME, "title": title, "text": text })
}

/// What an answer other than 2xx means to the user.
fn refusal(status: u16, body: &str) -> String {
    let body = body.trim();
    match (status, body) {
        (_, "channel_is_archived") => "archived".into(),
        (_, "action_prohibited" | "posting_to_general_channel_denied") => "prohibited".into(),
        (_, "no_service" | "no_service_id" | "no_team" | "team_disabled" | "invalid_token")
        | (_, "channel_not_found")
        | (401 | 403 | 404 | 410, _) => "gone".into(),
        (413, _) => "too_long".into(),
        (429, _) => "too_many".into(),
        _ => format!("HTTP {status}"),
    }
}

async fn send(to: &Saved, title: &str, text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err("no_text".into());
    }
    let message = match to.kind {
        DestinationKind::Slack => slack_message(title, text)?,
        DestinationKind::Agent => agent_message(title, text),
    };
    let mut request = http()?.post(&to.url).timeout(TIMEOUT).json(&message);
    if let Some(key) = &to.key {
        request = request.bearer_auth(key);
    }
    // Never tried again: it might post twice. The error isn't shown as it
    // came because it may carry the address.
    let response =
        request
            .send()
            .await
            .map_err(|e| if e.is_connect() { "offline" } else { "unsure" })?;
    let status = response.status();
    if status.is_success() {
        return Ok(());
    }
    let body = response.text().await.unwrap_or_default();
    Err(refusal(status.as_u16(), &body))
}

/// The places connected on this computer.
#[tauri::command]
#[specta::specta]
pub fn fork_destinations(app: AppHandle) -> Result<Vec<Destination>, String> {
    Ok(read(&file(&app)?)?.iter().map(Destination::from).collect())
}

/// Connect a place. Sends nothing.
#[tauri::command]
#[specta::specta]
pub fn fork_destination_add(
    app: AppHandle,
    kind: DestinationKind,
    name: String,
    url: String,
    key: Option<String>,
) -> Result<Destination, String> {
    let new = new_destination(kind, &name, &url, key)?;
    let shown = Destination::from(&new);
    change(&file(&app)?, |all| all.push(new))?;
    Ok(shown)
}

/// Forget a place. Its address keeps working for whoever else has it, until
/// the user deletes it at the service.
#[tauri::command]
#[specta::specta]
pub fn fork_destination_remove(app: AppHandle, id: String) -> Result<(), String> {
    change(&file(&app)?, |all| all.retain(|d| d.id != id))
}

/// Send `text`, as the user sees it, to one place.
#[tauri::command]
#[specta::specta]
pub async fn fork_send(
    app: AppHandle,
    id: String,
    title: String,
    text: String,
) -> Result<(), String> {
    let all = read(&file(&app)?)?;
    let to = all.iter().find(|d| d.id == id).ok_or("gone")?;
    send(to, &title, &text).await
}

#[cfg(test)]
mod tests {
    use super::super::connect::tests::FakeServer;
    use super::*;
    use std::sync::Arc;

    const HOOK: &str = "https://hooks.slack.com/services/T1/B1/secret";

    fn at(server: &FakeServer, kind: DestinationKind, key: Option<&str>) -> Saved {
        Saved {
            id: "1".into(),
            kind,
            name: "x".into(),
            url: server.url.clone(),
            key: key.map(Into::into),
        }
    }

    /// Answers `status` and `body`, and keeps the request.
    async fn server(status: u16, body: &'static str) -> (FakeServer, Arc<Mutex<String>>) {
        let seen = Arc::new(Mutex::new(String::new()));
        let keep = seen.clone();
        let server = FakeServer::start(move |request| {
            *keep.lock().unwrap() = request.to_string();
            (status, body.into())
        })
        .await;
        (server, seen)
    }

    fn body(request: &str) -> Value {
        serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap()
    }

    #[test]
    fn only_safe_addresses_are_accepted() {
        use DestinationKind::{Agent, Slack};
        assert_eq!(check_url(Slack, &format!(" {HOOK}\n")).unwrap(), HOOK);
        for bad in [
            "https://hooks.slack.com.evil.example/services/T1/B1/s",
            "https://evil.example/services/T1/B1/s",
            "http://hooks.slack.com/services/T1/B1/s",
            "https://hooks.slack.com/triggers/T1/1/s",
            "https://app.slack.com/client/T1/C1",
        ] {
            assert_eq!(check_url(Slack, bad).unwrap_err(), "bad_slack_url");
        }
        assert!(check_url(Agent, "https://agent.example/hook").is_ok());
        assert!(check_url(Agent, "http://localhost:5678/webhook/x").is_ok());
        for bad in ["http://agent.example/hook", "file:///etc/passwd", "oi"] {
            assert_eq!(check_url(Agent, bad).unwrap_err(), "bad_url");
        }
    }

    #[test]
    fn a_key_may_come_with_its_header() {
        let key = |k: &str| {
            new_destination(
                DestinationKind::Agent,
                "a",
                "https://a.example",
                Some(k.into()),
            )
            .unwrap()
            .key
        };
        assert_eq!(key("Authorization: Bearer k1").as_deref(), Some("k1"));
        assert_eq!(key(" k1 ").as_deref(), Some("k1"));
        assert_eq!(key("  "), None);
    }

    #[test]
    fn addresses_are_saved_for_the_user_only_and_not_shown() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        let new = new_destination(DestinationKind::Slack, " #vendas ", HOOK, None).unwrap();
        let id = new.id.clone();
        change(&path, |all| all.push(new)).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let shown = Destination::from(&read(&path).unwrap()[0]);
        assert_eq!((&*shown.name, &*shown.host), ("#vendas", "hooks.slack.com"));
        assert!(!serde_json::to_string(&shown).unwrap().contains("secret"));
        change(&path, |all| all.retain(|d| d.id != id)).unwrap();
        assert!(read(&path).unwrap().is_empty());
    }

    #[tokio::test]
    async fn slack_gets_the_text_with_nothing_to_act_on() {
        let (server, seen) = server(200, "ok").await;
        let to = at(&server, DestinationKind::Slack, None);
        send(&to, "Reunião", "*Reunião*\n\n• P&D <!channel>")
            .await
            .unwrap();
        let sent = body(&seen.lock().unwrap());
        assert_eq!(sent["text"], "Reunião");
        let text = &sent["blocks"][0]["text"];
        assert_eq!(text["text"], "*Reunião*\n\n• P&amp;D &lt;!channel&gt;");
        assert_eq!(text["verbatim"], true);
    }

    #[tokio::test]
    async fn an_agent_gets_json_and_the_key() {
        let (server, seen) = server(200, "{}").await;
        let to = at(&server, DestinationKind::Agent, Some("k1"));
        send(&to, "Reunião", "a < b").await.unwrap();
        let request = seen.lock().unwrap().clone();
        assert!(request.to_lowercase().contains("authorization: bearer k1"));
        let sent = body(&request);
        assert_eq!(sent["source"], "Vozerio");
        assert_eq!(sent["text"], "a < b");
    }

    #[tokio::test]
    async fn failures_say_what_to_do_and_hide_the_address() {
        for (status, answer, code) in [
            (404, "no_service", "gone"),
            (410, "channel_is_archived", "archived"),
            (403, "action_prohibited", "prohibited"),
            (429, "", "too_many"),
            (302, "", "HTTP 302"),
            (500, "boom", "HTTP 500"),
        ] {
            let (server, _) = server(status, answer).await;
            let to = at(&server, DestinationKind::Slack, None);
            assert_eq!(send(&to, "t", "x").await.unwrap_err(), code);
        }
        let mut to = at(&server(200, "ok").await.0, DestinationKind::Slack, None);
        to.url = "http://127.0.0.1:1/services/secret".into();
        assert_eq!(send(&to, "t", "x").await.unwrap_err(), "offline");
        assert_eq!(send(&to, "t", "  ").await.unwrap_err(), "no_text");
    }

    #[test]
    fn long_texts_are_split_without_losing_or_breaking_anything() {
        let text = format!(
            "*T*\n\n{}\n\n• um\n• dois\n\n{}",
            "&".repeat(1500),
            vec!["• uma linha <qualquer> da lista"; 300].join("\n")
        );
        let parts = pieces(&text, SECTION_CHARS);
        assert!(parts.len() > 2);
        assert!(parts.iter().all(|p| p.chars().count() <= SECTION_CHARS));
        let letters = |s: &str| s.split_whitespace().collect::<String>();
        assert_eq!(letters(&parts.concat()), letters(&escape(&text)));
        for part in &parts {
            assert!(!part
                .replace("&amp;", "")
                .replace("&lt;", "")
                .replace("&gt;", "")
                .contains('&'));
        }
        assert_eq!(pieces("a\n\nb", 100), ["a\n\nb"]);
        assert!(slack_message("t", &"x".repeat(SECTION_CHARS * 51)).is_err());
    }
}
