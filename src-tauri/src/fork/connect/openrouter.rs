//! Signing in to OpenRouter gives this app an API key of its own, paid with
//! the user's OpenRouter credits. The key goes where a typed one would.
//! https://openrouter.ai/docs/guides/overview/auth/oauth

use serde_json::Value;

use super::loopback::Loopback;
use super::{http, random, s256};
use crate::fork::brand::APP_NAME;

pub const ID: &str = "openrouter";
const SITE: &str = "https://openrouter.ai";
const RETURN_PATH: &str = "/callback";

/// Signs in with `open` showing the page, and returns the new key.
pub async fn connect(
    open: impl FnOnce(&str) -> Result<(), String>,
    lang: &str,
) -> Result<String, String> {
    connect_at(SITE, open, lang).await
}

async fn connect_at(
    site: &str,
    open: impl FnOnce(&str) -> Result<(), String>,
    lang: &str,
) -> Result<String, String> {
    let (state, verifier) = (random()?, random()?);
    let server = Loopback::open().await?;
    let url = reqwest::Url::parse_with_params(
        &format!("{site}/auth"),
        [
            (
                "callback_url",
                format!("http://localhost:{}{RETURN_PATH}", server.port).as_str(),
            ),
            ("code_challenge", &s256(&verifier)),
            ("code_challenge_method", "S256"),
            ("state", &state),
            ("key_label", APP_NAME),
        ],
    )
    .map_err(|e| e.to_string())?;
    open(url.as_str())?;
    let answer = server.wait(RETURN_PATH, &state, lang).await?;
    let code = answer.get("code").ok_or("denied")?;
    let response = http()?
        .post(format!("{site}/api/v1/auth/keys"))
        .json(&serde_json::json!({
            "code": code,
            "code_verifier": verifier,
            "code_challenge_method": "S256",
        }))
        .send()
        .await
        .map_err(|e| e.without_url().to_string())?;
    let status = response.status();
    let body: Value = response.json().await.unwrap_or_default();
    match body["key"].as_str() {
        Some(key) if status.is_success() && !key.is_empty() => Ok(key.to_string()),
        _ => Err(format!("OpenRouter: {status}")),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{come_back, FakeServer};
    use super::*;

    #[tokio::test]
    async fn the_code_becomes_a_key() {
        let server = FakeServer::start(|request| {
            assert!(request.starts_with("POST /api/v1/auth/keys"));
            assert!(request.contains(r#""code":"abc""#));
            (200, r#"{"key":"sk-or-v1-test"}"#.into())
        })
        .await;
        let open = |url: &str| {
            assert!(url.contains("code_challenge_method=S256"));
            come_back(url, "callback_url", "code=abc");
            Ok(())
        };
        let key = connect_at(&server.url, open, "pt").await.unwrap();
        assert_eq!(key, "sk-or-v1-test");
    }
}
