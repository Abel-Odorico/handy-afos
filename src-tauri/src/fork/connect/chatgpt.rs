//! Sign in with ChatGPT: the user's Plus or Pro plan pays for the requests.
//!
//! Written from OpenAI's documentation for open-source apps that run on the
//! user's computer (https://developers.openai.com/siwc/token-sharing-open-source).
//! The first sign-in registers this app for that account and returns a client
//! id, which later ones reuse; there is no secret to ship. Requests go to the
//! public Responses API, never to ChatGPT's private addresses.
//!
//! The tokens are in `chatgpt.json` in the app data folder, readable by the
//! user only, like the API keys next to it. They stay out of exports, backups,
//! logs and the UI.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use log::{info, warn};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use specta::Type;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tauri::AppHandle;

use super::loopback::Loopback;
use super::{http, random, s256};
use crate::fork::brand::APP_NAME;
use crate::settings::{PostProcessApiFormat, PostProcessProvider};

/// Also the provider's id in Handy's settings.
pub const ID: &str = "chatgpt";
pub const FILE: &str = "chatgpt.json";

const ISSUER: &str = "https://auth.openai.com";
const API: &str = "https://api.openai.com/v1";
/// What OpenAI calls the API in a sign-in, whatever address we use.
const RESOURCE: &str = "https://api.openai.com/v1";
const NEW_CLIENT: &str = "dynamic_agent_client";
const PLAN_SCOPE: &str = "chatgpt.tokens.use.direct";
const SCOPES: &str =
    "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";
const RETURN_PATH: &str = "/auth/callback";
/// Refresh this many seconds before the token ends.
const MARGIN: i64 = 60;
const SHORT_TIMEOUT: Duration = Duration::from_secs(20);

/// Refusals that end a session; anything else may be a passing failure.
const ENDED: &[&str] = &[
    "invalid_grant",
    "invalid_refresh_token",
    "token_expired",
    "refresh_token_expired",
    "refresh_token_invalidated",
    "refresh_token_reused",
];

/// What the user sees about the account.
#[derive(Clone, Debug, Default, Serialize, Deserialize, Type)]
pub struct Account {
    pub connected: bool,
    /// The account's e-mail, kept after disconnecting to offer it again.
    pub email: Option<String>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    /// This installation, for OpenAI to tell the user's computers apart.
    host_id: String,
    client_id: Option<String>,
    subject: Option<String>,
    email: Option<String>,
    access_token: Option<String>,
    refresh_token: Option<String>,
    expires_at: i64,
    /// The user signed in without allowing the plan, so ask again next time.
    declined: bool,
}

impl Saved {
    fn end_session(&mut self) {
        self.access_token = None;
        self.refresh_token = None;
        self.expires_at = 0;
    }
}

struct ChatGpt {
    path: PathBuf,
    issuer: String,
    api: String,
    /// Held while the file changes: a refresh token works only once.
    lock: tokio::sync::Mutex<()>,
    /// `signed_by`, except in tests, which have no key to sign with.
    signed_by: fn(&str, &Value) -> bool,
}

static CHATGPT: OnceLock<Arc<ChatGpt>> = OnceLock::new();

pub fn init(app: &AppHandle) {
    match crate::portable::app_data_dir(app) {
        Ok(dir) => {
            let _ = CHATGPT.set(Arc::new(ChatGpt::new(&dir, ISSUER, API)));
        }
        Err(e) => warn!("ChatGPT sign-in is unavailable: {e}"),
    }
}

fn get() -> Result<&'static Arc<ChatGpt>, String> {
    CHATGPT.get().ok_or_else(|| "chatgpt_sign_in".into())
}

/// The entry in Handy's list of providers.
pub fn provider() -> PostProcessProvider {
    PostProcessProvider {
        id: ID.to_string(),
        label: "ChatGPT (Plus/Pro)".to_string(),
        base_url: API.to_string(),
        allow_base_url_edit: false,
        models_endpoint: None,
        supports_structured_output: false,
        api_format: PostProcessApiFormat::OpenAi,
    }
}

pub fn account() -> Account {
    let saved = get().ok().and_then(|c| c.read().ok()).unwrap_or_default();
    Account {
        connected: saved.refresh_token.is_some(),
        email: saved.email,
    }
}

pub async fn connect(
    open: impl FnOnce(&str) -> Result<(), String>,
    another: bool,
    lang: &str,
) -> Result<(), String> {
    get()?.connect(open, another, lang).await
}

pub async fn disconnect() -> Result<bool, String> {
    get()?.disconnect().await
}

/// The models this account may use, best first, as OpenAI orders them.
pub async fn models() -> Result<Vec<String>, String> {
    get()?.models().await
}

/// One request, with the whole answer. Errors are codes the UI explains, or
/// the service's own words.
pub async fn answer(model: &str, prompt: &str) -> Result<Option<String>, String> {
    get()?.answer(model, prompt).await.map(Some)
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn network(e: reqwest::Error) -> String {
    // Without the address, which may carry a token.
    format!("ChatGPT: {}", e.without_url())
}

/// The error's code, in the shapes OpenAI's sign-in and API use.
fn code_of(body: &Value) -> Option<&str> {
    let error = &body["error"];
    error["code"]
        .as_str()
        .or_else(|| error["type"].as_str())
        .or_else(|| error.as_str())
        .or_else(|| body["code"].as_str())
}

fn explain(body: &Value, status: u16) -> String {
    match code_of(body) {
        Some("subscription_sharing_usage_limit_exceeded") => "chatgpt_limit".into(),
        Some("subscription_sharing_user_not_eligible") => "chatgpt_not_eligible".into(),
        Some(
            "subscription_sharing_usage_unavailable" | "subscription_sharing_user_unavailable",
        ) => "chatgpt_unavailable".into(),
        Some(code) => format!("ChatGPT: {code} ({status})"),
        None if status == 503 => "chatgpt_unavailable".into(),
        None => format!("ChatGPT: {status}"),
    }
}

/// The text of a streamed answer. Only `response.completed` means it's whole.
fn read_stream(body: &str) -> Result<String, String> {
    let mut text = String::new();
    for line in body.lines() {
        let Some(data) = line.strip_prefix("data:") else {
            continue;
        };
        let Ok(event) = serde_json::from_str::<Value>(data.trim()) else {
            continue;
        };
        match event["type"].as_str().unwrap_or_default() {
            "response.output_text.delta" => {
                text.push_str(event["delta"].as_str().unwrap_or_default())
            }
            "response.completed" => return Ok(text),
            "response.failed" => return Err(explain(&event["response"], 200)),
            "response.incomplete" => return Err("chatgpt_cut".into()),
            "error" => return Err(explain(&event, 200)),
            _ => {}
        }
    }
    Err("chatgpt_cut".into())
}

fn decode(part: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(part).ok()
}

/// Whether one of `keys` signed the token.
fn signed_by(token: &str, keys: &Value) -> bool {
    let check = || {
        let (signed, signature) = token.rsplit_once('.')?;
        let header: Value = serde_json::from_slice(&decode(signed.split_once('.')?.0)?).ok()?;
        if header["alg"] != "RS256" {
            return None;
        }
        let key = keys["keys"]
            .as_array()?
            .iter()
            .find(|k| k["kid"] == header["kid"] && k["kty"] == "RSA")?;
        ring::signature::RsaPublicKeyComponents {
            n: decode(key["n"].as_str()?)?,
            e: decode(key["e"].as_str()?)?,
        }
        .verify(
            &ring::signature::RSA_PKCS1_2048_8192_SHA256,
            signed.as_bytes(),
            &decode(signature)?,
        )
        .ok()
    };
    check().is_some()
}

/// What the token says about the user, if it's meant for this sign-in.
fn claims_for(token: &str, issuer: &str, client: &str, nonce: &str) -> Option<Value> {
    let claims: Value = serde_json::from_slice(&decode(token.split('.').nth(1)?)?).ok()?;
    let for_us = match &claims["aud"] {
        Value::Array(all) => all.iter().any(|a| a == client) && claims["azp"] == client,
        one => one == client,
    };
    let good = claims["iss"] == issuer
        && for_us
        && claims["nonce"] == nonce
        && claims["exp"].as_i64()? > now() - MARGIN
        && !claims["sub"].as_str()?.is_empty();
    good.then_some(claims)
}

impl ChatGpt {
    fn new(dir: &Path, issuer: &str, api: &str) -> Self {
        Self {
            path: dir.join(FILE),
            issuer: issuer.into(),
            api: api.into(),
            lock: tokio::sync::Mutex::new(()),
            signed_by,
        }
    }

    fn read(&self) -> Result<Saved, String> {
        match std::fs::read(&self.path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Saved::default()),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Replaces the file whole, never readable by other users.
    fn write(&self, saved: &Saved) -> Result<(), String> {
        use std::io::Write;
        let partial = self.path.with_extension("json.tmp");
        let run = || -> std::io::Result<()> {
            let _ = std::fs::remove_file(&partial);
            let mut options = std::fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
            let mut file = options.open(&partial)?;
            file.write_all(&serde_json::to_vec(saved)?)?;
            file.sync_all()?;
            std::fs::rename(&partial, &self.path)
        };
        run().map_err(|e| e.to_string())
    }

    async fn configuration(&self) -> Result<Value, String> {
        let url = format!("{}/.well-known/openid-configuration", self.issuer);
        self.get_json(&url).await
    }

    async fn get_json(&self, url: &str) -> Result<Value, String> {
        let request = http()?.get(url).timeout(SHORT_TIMEOUT);
        let response = request.send().await.map_err(network)?;
        let response = response.error_for_status().map_err(network)?;
        response.json().await.map_err(network)
    }

    /// An address from OpenAI's configuration, only if it's OpenAI's own.
    fn own_address<'a>(&self, configuration: &'a Value, name: &str) -> Option<&'a str> {
        let url = configuration[name].as_str()?;
        url.starts_with(&format!("{}/", self.issuer)).then_some(url)
    }

    /// Asks for tokens: (status, body).
    async fn token(&self, form: &[(&str, &str)]) -> Result<(u16, Value), String> {
        let response = http()?
            .post(format!("{}/api/accounts/oauth/token", self.issuer))
            .timeout(SHORT_TIMEOUT)
            .form(form)
            .send()
            .await
            .map_err(network)?;
        let status = response.status().as_u16();
        Ok((status, response.json().await.unwrap_or_default()))
    }

    async fn connect(
        &self,
        open: impl FnOnce(&str) -> Result<(), String>,
        another: bool,
        lang: &str,
    ) -> Result<(), String> {
        let mut saved = {
            let _held = self.lock.lock().await;
            let mut saved = self.read().unwrap_or_default();
            if saved.host_id.is_empty() {
                saved.host_id = format!("urn:uuid:{}", uuid::Uuid::new_v4());
                self.write(&saved)?;
            }
            saved
        };
        if another {
            saved = Saved {
                host_id: saved.host_id,
                ..Default::default()
            };
        }
        let (state, nonce, verifier) = (random()?, random()?, random()?);
        let server = Loopback::open().await?;
        let redirect = format!("http://127.0.0.1:{}{RETURN_PATH}", server.port);
        let challenge = s256(&verifier);
        let mut query = vec![
            (
                "client_id",
                saved.client_id.as_deref().unwrap_or(NEW_CLIENT),
            ),
            ("response_type", "code"),
            ("redirect_uri", &redirect),
            ("scope", SCOPES),
            ("resource", RESOURCE),
            ("state", &state),
            ("nonce", &nonce),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
            ("ext_agent_host_id", &saved.host_id),
        ];
        if saved.client_id.is_none() {
            query.push(("agent_name_hint", APP_NAME));
        }
        if let Some(email) = &saved.email {
            query.push(("login_hint", email));
        }
        if saved.declined {
            query.push(("prompt", "consent"));
        }
        let page = format!("{}/api/accounts/authorize", self.issuer);
        let page = reqwest::Url::parse_with_params(&page, query).map_err(|e| e.to_string())?;
        open(page.as_str())?;

        let answer = server.wait(RETURN_PATH, &state, lang).await?;
        if let Some(error) = answer.get("error") {
            return Err(match error.as_str() {
                "access_denied" => "denied".into(),
                other => format!("ChatGPT: {other}"),
            });
        }
        let client = answer
            .get("client_id")
            .or(saved.client_id.as_ref())
            .filter(|c| *c != NEW_CLIENT)
            .ok_or("ChatGPT: client_id")?
            .clone();
        let code = answer.get("code").ok_or("ChatGPT: code")?;
        let (status, tokens) = self
            .token(&[
                ("grant_type", "authorization_code"),
                ("client_id", &client),
                ("code", code),
                ("code_verifier", &verifier),
                ("redirect_uri", &redirect),
                ("resource", RESOURCE),
            ])
            .await?;
        if status != 200 {
            return Err(explain(&tokens, status));
        }

        let configuration = self.configuration().await?;
        let keys = self
            .own_address(&configuration, "jwks_uri")
            .ok_or("ChatGPT: jwks_uri")?;
        let keys = self.get_json(keys).await?;
        let claims = tokens["id_token"]
            .as_str()
            .filter(|t| (self.signed_by)(t, &keys))
            .and_then(|t| claims_for(t, &self.issuer, &client, &nonce))
            .ok_or("ChatGPT: id_token")?;
        let subject = claims["sub"].as_str().map(str::to_string);
        if saved.subject.is_some() && saved.subject != subject {
            return Err("chatgpt_other_account".into());
        }

        let text = |name: &str| tokens[name].as_str().map(str::to_string);
        let granted = tokens["scope"]
            .as_str()
            .is_some_and(|s| s.split_whitespace().any(|s| s == PLAN_SCOPE));
        saved.client_id = Some(client);
        saved.subject = subject;
        saved.email = claims["email"].as_str().map(str::to_string);
        saved.declined = !granted;
        saved.access_token = text("access_token");
        saved.refresh_token = text("refresh_token");
        saved.expires_at = now() + tokens["expires_in"].as_i64().unwrap_or(0);
        let whole = saved.access_token.is_some() && saved.refresh_token.is_some();
        if !granted || !whole {
            // Knowing who the user is has no use here without the plan.
            self.revoke(&saved).await;
            saved.end_session();
        }
        let _held = self.lock.lock().await;
        self.write(&saved)?;
        if !granted {
            return Err("chatgpt_plan_not_allowed".into());
        }
        if !whole {
            return Err("ChatGPT: tokens".into());
        }
        info!("Signed in with ChatGPT");
        Ok(())
    }

    /// Asks OpenAI to end the session; whether it said yes.
    async fn revoke(&self, saved: &Saved) -> bool {
        let (Some(token), Some(client)) = (&saved.refresh_token, &saved.client_id) else {
            return true;
        };
        let run = async {
            let configuration = self.configuration().await?;
            let url = self
                .own_address(&configuration, "revocation_endpoint")
                .ok_or("no address")?;
            let response = http()?
                .post(url)
                .timeout(SHORT_TIMEOUT)
                .form(&[
                    ("token", token.as_str()),
                    ("token_type_hint", "refresh_token"),
                    ("client_id", client),
                ])
                .send()
                .await
                .map_err(network)?;
            Ok::<_, String>(response.status().is_success())
        };
        run.await.unwrap_or_else(|e| {
            warn!("Couldn't end the ChatGPT session: {e}");
            false
        })
    }

    async fn disconnect(&self) -> Result<bool, String> {
        let _held = self.lock.lock().await;
        let mut saved = self.read()?;
        let revoked = self.revoke(&saved).await;
        saved.end_session();
        self.write(&saved)?;
        Ok(revoked)
    }

    /// A token that works now. `refused` is one the service just turned down.
    async fn access(self: &Arc<Self>, refused: Option<String>) -> Result<String, String> {
        let this = self.clone();
        // On its own task: a cancelled dictation must not lose the new refresh
        // token between the answer and the file.
        tokio::spawn(async move { this.access_now(refused).await })
            .await
            .map_err(|e| e.to_string())?
    }

    async fn access_now(&self, refused: Option<String>) -> Result<String, String> {
        let _held = self.lock.lock().await;
        let mut saved = self.read()?;
        let (Some(refresh), Some(client)) = (saved.refresh_token.clone(), saved.client_id.clone())
        else {
            return Err("chatgpt_sign_in".into());
        };
        if let Some(token) = &saved.access_token {
            if saved.expires_at > now() + MARGIN && refused.as_ref() != Some(token) {
                return Ok(token.clone());
            }
        }
        let (status, tokens) = self
            .token(&[
                ("grant_type", "refresh_token"),
                ("client_id", &client),
                ("refresh_token", &refresh),
                ("resource", RESOURCE),
            ])
            .await?;
        if status != 200 {
            if code_of(&tokens).is_some_and(|c| ENDED.contains(&c)) {
                saved.end_session();
                self.write(&saved)?;
                return Err("chatgpt_sign_in".into());
            }
            return Err(explain(&tokens, status));
        }
        let token = tokens["access_token"]
            .as_str()
            .ok_or("ChatGPT: access_token")?;
        saved.access_token = Some(token.into());
        if let Some(next) = tokens["refresh_token"].as_str() {
            saved.refresh_token = Some(next.into());
        }
        saved.expires_at = now() + tokens["expires_in"].as_i64().unwrap_or(0);
        self.write(&saved)?;
        Ok(token.into())
    }

    /// Sends what `request` builds, once more with a new token if refused.
    async fn send(
        self: &Arc<Self>,
        request: impl Fn(&reqwest::Client) -> reqwest::RequestBuilder,
    ) -> Result<(u16, String), String> {
        let mut refused = None;
        loop {
            let token = self.access(refused.clone()).await?;
            let response = request(http()?)
                .bearer_auth(&token)
                .send()
                .await
                .map_err(network)?;
            let status = response.status().as_u16();
            if status == 401 && refused.is_none() {
                refused = Some(token);
                continue;
            }
            return Ok((status, response.text().await.map_err(network)?));
        }
    }

    async fn models(self: &Arc<Self>) -> Result<Vec<String>, String> {
        let url = format!("{}/models", self.api);
        let (status, body) = self.send(|c| c.get(&url).timeout(SHORT_TIMEOUT)).await?;
        let body: Value = serde_json::from_str(&body).unwrap_or_default();
        if status != 200 {
            return Err(explain(&body, status));
        }
        Ok(body["models"]
            .as_array()
            .ok_or("ChatGPT: models")?
            .iter()
            .filter(|m| m["visibility"] == "list")
            .filter_map(|m| m["slug"].as_str().map(str::to_string))
            .collect())
    }

    async fn answer(self: &Arc<Self>, model: &str, prompt: &str) -> Result<String, String> {
        let url = format!("{}/responses", self.api);
        // Both are required: nothing is kept there, and it only streams.
        let request = serde_json::json!({
            "model": model,
            "input": [{ "role": "user", "content": prompt }],
            "store": false,
            "stream": true,
        });
        let (status, body) = self.send(|c| c.post(&url).json(&request)).await?;
        if status != 200 {
            let body: Value = serde_json::from_str(&body).unwrap_or_default();
            return Err(explain(&body, status));
        }
        read_stream(&body)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{come_back, param, FakeServer};
    use super::*;
    use std::sync::Mutex;

    /// A signed token and its public key. The private one was thrown away.
    const SIGNED: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsifQ.eyJzdWIiOiJ1c2VyLTEifQ.yZIFaZv26CiHInZyab7FudD8rTEvXnr6owxX2gn-zmzXyhVC3Co72dGGsCpvB-Zt9HaQX0OHea2uTlltIpnJksSNs18RGBA7uauxcs-dIfEYEC9VFEQYbmB6IZRkdTIGZNcybC8k-BfDXJz9tw06_S5bQXd1uymkK_N71vTsq23sIyFExbpIFoZf0wQvNd26Dg47iWgD4T7CsfBzSPlyTLyewnst43tho_hyN4gPEcsW9TzfSlEvP4PtJ9LfUX1fvznFJ1UJqsNUGlsPsUMNore_bivlam7rnm4J1Qi2grc3u8ZjriH2DCD3W9WtDmnPKTw-bnuE15XUgiD5gusgug";
    const PUBLIC_KEY: &str = "9E5m2IuQnJyuTXIDY43Lh_LJoA_-kU_qu2bLNcK2pdM4ah5rVLG6OfOFeD5cwTB5plvxw7YwGe50lE1rVDh236DTDpD2uWF7UsZ5rXAHW9v99bb5qPiEwrqaFI8tUw-5fEhroXOoUL9AweELGwuXMty7zSr79QD1WrnFaTq2ObTsCuqSBBEWzJ9SCqWCtXoL-Ok4IndP4kuvZ5Q4nvM48h7sZXXFAEnNo3I_KYpGJsbsdST0vWqJ2qDWS_kGQfJXKknRvN99PUmLS_iLgvOB_Y76QJVRS25SihahWm1Ou4Q2C3a023jwLys6emu2PjrVl7SPvdjAJiSa21uSRs9GHw";

    /// An ID token with a signature that isn't one.
    fn id_token(issuer: &str, client: &str, nonce: &str) -> String {
        let claims = serde_json::json!({
            "iss": issuer, "aud": client, "nonce": nonce, "sub": "user-1",
            "email": "ana@example.com", "exp": now() + 60,
        });
        format!("e30.{}.AA", URL_SAFE_NO_PAD.encode(claims.to_string()))
    }

    /// OpenAI, played by this computer: sign-in, refresh and one model.
    async fn fake(scope: &'static str) -> (tempfile::TempDir, Arc<ChatGpt>, Arc<Mutex<String>>) {
        let nonce = Arc::new(Mutex::new(String::new()));
        let (seen, address) = (nonce.clone(), Arc::new(OnceLock::<String>::new()));
        let own = address.clone();
        let server = FakeServer::start(move |r| {
            let base = own.get().unwrap();
            let path = r.split(' ').nth(1).unwrap();
            let body = match path {
                "/.well-known/openid-configuration" => serde_json::json!({
                    "jwks_uri": format!("{base}/keys"),
                    "revocation_endpoint": format!("{base}/revoke"),
                }),
                "/keys" => serde_json::json!({ "keys": [] }),
                "/revoke" => serde_json::json!({}),
                "/api/accounts/oauth/token" if r.contains("grant_type=refresh_token") => {
                    if r.contains("refresh_token=r1") {
                        serde_json::json!({
                            "access_token": "a2", "refresh_token": "r2", "expires_in": 3600,
                        })
                    } else {
                        return (400, r#"{"error":"invalid_grant"}"#.into());
                    }
                }
                "/api/accounts/oauth/token" => {
                    assert!(r.contains("client_id=app_1"));
                    serde_json::json!({
                        "access_token": "a1", "refresh_token": "r1", "expires_in": 3600,
                        "scope": scope,
                        "id_token": id_token(base, "app_1", &seen.lock().unwrap()),
                    })
                }
                // The first access token stops working, to see it renewed.
                _ if r.contains("Bearer a1") => return (401, "{}".into()),
                "/v1/models" => serde_json::json!({ "models": [
                    { "slug": "hidden", "visibility": "hide" },
                    { "slug": "gpt-a", "visibility": "list" },
                ]}),
                "/v1/responses" => {
                    assert!(r.contains(r#""store":false"#) && r.contains(r#""stream":true"#));
                    return (
                        200,
                        "event: x\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"Oi, \"}\n\n\
                         data: {\"type\":\"response.output_text.delta\",\"delta\":\"Ana\"}\n\n\
                         data: {\"type\":\"response.completed\"}\n\n"
                            .into(),
                    );
                }
                other => panic!("unexpected {other}"),
            };
            (200, body.to_string())
        })
        .await;
        address.set(server.url.clone()).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut chatgpt = ChatGpt::new(dir.path(), &server.url, &format!("{}/v1", server.url));
        chatgpt.signed_by = |_, _| true;
        (dir, Arc::new(chatgpt), nonce)
    }

    async fn sign_in(chatgpt: &ChatGpt, nonce: &Mutex<String>) -> Result<String, String> {
        let mut opened = String::new();
        let open = |url: &str| {
            opened = url.to_string();
            *nonce.lock().unwrap() = param(url, "nonce").unwrap();
            come_back(url, "redirect_uri", "code=c1&client_id=app_1");
            Ok(())
        };
        chatgpt.connect(open, false, "pt").await?;
        Ok(opened)
    }

    #[tokio::test]
    async fn signs_in_asks_and_disconnects() {
        let (_dir, chatgpt, nonce) = fake(SCOPES).await;
        let url = sign_in(&chatgpt, &nonce).await.unwrap();
        assert_eq!(param(&url, "client_id").unwrap(), NEW_CLIENT);
        assert_eq!(param(&url, "agent_name_hint").unwrap(), "Vozerio");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&chatgpt.path).unwrap().permissions();
            assert_eq!(mode.mode() & 0o777, 0o600);
        }
        // "a1" is refused, so both of these go through a renewed token.
        assert_eq!(chatgpt.models().await.unwrap(), ["gpt-a"]);
        assert_eq!(chatgpt.answer("gpt-a", "oi").await.unwrap(), "Oi, Ana");
        assert_eq!(chatgpt.read().unwrap().refresh_token.unwrap(), "r2");

        // The next sign-in reuses the registration.
        let url = sign_in(&chatgpt, &nonce).await.unwrap();
        assert_eq!(param(&url, "client_id").unwrap(), "app_1");
        assert_eq!(param(&url, "login_hint").unwrap(), "ana@example.com");

        assert!(chatgpt.disconnect().await.unwrap());
        let saved = chatgpt.read().unwrap();
        assert!(saved.access_token.is_none() && saved.refresh_token.is_none());
        assert_eq!(
            chatgpt.answer("gpt-a", "oi").await.unwrap_err(),
            "chatgpt_sign_in"
        );
    }

    #[tokio::test]
    async fn a_session_ended_by_openai_asks_to_sign_in() {
        let (_dir, chatgpt, _) = fake(SCOPES).await;
        let saved = Saved {
            client_id: Some("app_1".into()),
            access_token: Some("old".into()),
            refresh_token: Some("gone".into()),
            ..Default::default()
        };
        chatgpt.write(&saved).unwrap();
        assert_eq!(chatgpt.models().await.unwrap_err(), "chatgpt_sign_in");
        assert!(chatgpt.read().unwrap().refresh_token.is_none());
    }

    #[tokio::test]
    async fn signing_in_without_the_plan_keeps_no_tokens() {
        let (_dir, chatgpt, nonce) = fake("openid email").await;
        let error = sign_in(&chatgpt, &nonce).await.unwrap_err();
        assert_eq!(error, "chatgpt_plan_not_allowed");
        let saved = chatgpt.read().unwrap();
        assert!(saved.declined && saved.access_token.is_none());
    }

    #[test]
    fn a_token_for_someone_else_is_refused() {
        let token = id_token("iss", "app", "n");
        assert!(claims_for(&token, "iss", "app", "n").is_some());
        assert!(claims_for(&token, "other", "app", "n").is_none());
        assert!(claims_for(&token, "iss", "other", "n").is_none());
        assert!(claims_for(&token, "iss", "app", "other").is_none());
    }

    #[test]
    fn a_token_someone_else_signed_is_refused() {
        let keys = |kid: &str| {
            serde_json::json!({
                "keys": [{ "kty": "RSA", "kid": kid, "n": PUBLIC_KEY, "e": "AQAB" }]
            })
        };
        assert!(signed_by(SIGNED, &keys("k")));
        assert!(!signed_by(SIGNED, &keys("another")));
        let (header, rest) = SIGNED.split_once('.').unwrap();
        let (_, signature) = rest.split_once('.').unwrap();
        let forged = URL_SAFE_NO_PAD.encode(r#"{"sub":"user-2"}"#);
        assert!(!signed_by(
            &format!("{header}.{forged}.{signature}"),
            &keys("k")
        ));
    }

    #[test]
    fn half_an_answer_is_an_error() {
        let delta = r#"data: {"type":"response.output_text.delta","delta":"a"}"#;
        assert_eq!(read_stream(delta).unwrap_err(), "chatgpt_cut");
        let failed = r#"data: {"type":"response.failed","response":{"error":{"code":"subscription_sharing_usage_limit_exceeded"}}}"#;
        assert_eq!(
            read_stream(&format!("{delta}\n\n{failed}")).unwrap_err(),
            "chatgpt_limit"
        );
    }
}
