//! The page a browser returns to after a sign-in: a server on this computer
//! only, that answers one request and is gone.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

/// How long the user has to finish in the browser.
const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(600);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_REQUEST: usize = 16 * 1024;

pub type Answer = HashMap<String, String>;

pub struct Loopback {
    listener: TcpListener,
    pub port: u16,
}

impl Loopback {
    pub async fn open() -> Result<Self, String> {
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        Ok(Self { listener, port })
    }

    /// Waits for the browser to come back to `path` with our `state`, and
    /// returns what it brought. Anything else gets an error page and doesn't
    /// end the wait, so another program can't use up the sign-in.
    pub async fn wait(self, path: &str, state: &str, lang: &str) -> Result<Answer, String> {
        let expected = Arc::new((path.to_string(), state.to_string(), page(lang)));
        let (found, mut answers) = mpsc::channel(1);
        let accept = async {
            loop {
                // Browsers open spare connections and leave them silent, so
                // each one is read on its own.
                if let Ok((stream, _)) = self.listener.accept().await {
                    let (expected, found) = (expected.clone(), found.clone());
                    tokio::spawn(async move {
                        let read = serve(stream, &expected.0, &expected.1, &expected.2);
                        if let Ok(Some(answer)) = tokio::time::timeout(REQUEST_TIMEOUT, read).await
                        {
                            let _ = found.send(answer).await;
                        }
                    });
                }
            }
        };
        tokio::select! {
            answer = answers.recv() => answer.ok_or_else(|| "cancelled".into()),
            () = accept => unreachable!("the loop above never ends"),
            () = tokio::time::sleep(SIGN_IN_TIMEOUT) => Err("sign_in_timeout".into()),
        }
    }
}

fn page(lang: &str) -> String {
    let (title, text) = if lang.starts_with("pt") {
        (
            "Pode voltar ao Vozerio",
            "O Vozerio termina a conexão sozinho. Feche esta aba.",
        )
    } else {
        (
            "You can go back to Vozerio",
            "Vozerio finishes connecting by itself. Close this tab.",
        )
    };
    format!(
        "<!doctype html><meta charset=utf-8><title>{title}</title>\
         <body style=\"font:17px system-ui;max-width:30rem;margin:18vh auto;padding:24px\">\
         <h1 style=\"font-size:24px\">{title}</h1><p>{text}</p>"
    )
}

/// What the request brought, if it is the one we wait for.
fn parse(head: &str, path: &str, state: &str) -> Option<Answer> {
    let target = head.strip_prefix("GET ")?.split(' ').next()?;
    let url = reqwest::Url::parse("http://127.0.0.1")
        .ok()?
        .join(target)
        .ok()?;
    let answer: Answer = url.query_pairs().into_owned().collect();
    (url.path() == path && answer.get("state").map(String::as_str) == Some(state)).then_some(answer)
}

async fn serve(mut stream: TcpStream, path: &str, state: &str, page: &str) -> Option<Answer> {
    let mut head = Vec::new();
    let mut buffer = [0u8; 2048];
    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = stream.read(&mut buffer).await.ok()?;
        if n == 0 || head.len() + n > MAX_REQUEST {
            return None;
        }
        head.extend_from_slice(&buffer[..n]);
    }
    let answer = parse(&String::from_utf8_lossy(&head), path, state);
    let (status, body) = match &answer {
        Some(_) => ("200 OK", page),
        None => ("404 Not Found", ""),
    };
    let reply = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(reply.as_bytes()).await;
    let _ = stream.shutdown().await;
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_the_right_return_ends_the_wait() {
        let server = Loopback::open().await.unwrap();
        let base = format!("http://127.0.0.1:{}", server.port);
        let wait = tokio::spawn(async move { server.wait("/back", "s1", "pt-BR").await });
        // A silent connection must not hold up the others.
        let _silent = TcpStream::connect(base.trim_start_matches("http://"))
            .await
            .unwrap();
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let get = |path: &str| client.get(format!("{base}{path}")).send();
        assert_eq!(get("/back?state=other&code=x").await.unwrap().status(), 404);
        assert_eq!(get("/favicon.ico").await.unwrap().status(), 404);
        let page = get("/back?state=s1&code=a%2Fb").await.unwrap();
        assert!(page.text().await.unwrap().contains("voltar ao Vozerio"));
        assert_eq!(wait.await.unwrap().unwrap()["code"], "a/b");
    }
}
