//! Post-processing of long texts, such as a meeting's transcript.
//!
//! A model on this computer reads little at a time and writes slowly, while a
//! dictation waits for its answer before anything is pasted. So the time limit
//! follows the text's length, a text that doesn't fit is processed in parts,
//! and one that would take too long goes out as it was transcribed, at once.

use std::future::Future;
use std::time::Duration;

use log::{info, warn};

use super::{ai::external_host, names};
use crate::actions::{post_process_transcription, PostProcessOutcome, POST_PROCESS_TIMEOUT};
use crate::settings::AppSettings;

/// About three and a half minutes of speech. Apple's model reads 4096 tokens
/// on some Macs, with the prompt and the answer included.
const PART_CHARS: usize = 3_000;

/// The most a model on this computer gets, about 15 minutes of speech.
const ON_DEVICE_CHARS: usize = 12_000;

/// Longest wait, as a multiple of `POST_PROCESS_TIMEOUT`.
const MAX_WAIT: usize = 4;

/// Detail of the notice for a text over the limit (src/fork/prompts/notice.ts).
const TOO_LONG: &str = "fork:too_long";

pub(crate) enum LongOutcome {
    Processed(PostProcessOutcome),
    TimedOut,
    /// Over the limit, so nothing was asked of the model.
    TooLong,
}

pub fn notice_detail(too_long: bool) -> Option<String> {
    too_long.then(|| TOO_LONG.to_string())
}

fn on_device(settings: &AppSettings) -> bool {
    settings
        .active_post_process_provider()
        .is_some_and(|provider| {
            let model = settings.post_process_models.get(&provider.id);
            external_host(provider, model.map_or("", String::as_str)).is_none()
        })
}

/// One `POST_PROCESS_TIMEOUT` per part's worth of text, up to `MAX_WAIT`.
fn time_limit(chars: usize) -> Duration {
    POST_PROCESS_TIMEOUT * chars.div_ceil(PART_CHARS).clamp(1, MAX_WAIT) as u32
}

/// Post-process a text of any length with the selected prompt.
pub(crate) async fn post_process(settings: &AppSettings, text: &str) -> LongOutcome {
    let chars = text.chars().count();
    let on_device = on_device(settings);
    if on_device && chars > ON_DEVICE_CHARS {
        info!(
            "Post-processing skipped: {chars} characters is too long for a model on this computer"
        );
        return LongOutcome::TooLong;
    }
    let limit = time_limit(chars);
    let work = async {
        let whole = post_process_transcription(settings, text).await;
        if whole != PostProcessOutcome::Failed || !on_device || chars <= PART_CHARS {
            return whole;
        }
        info!("Post-processing the whole text failed; trying it in parts");
        in_parts(text, |part| async move {
            post_process_transcription(settings, &part).await
        })
        .await
    };
    match tokio::time::timeout(limit, work).await {
        Ok(PostProcessOutcome::Done(result)) => LongOutcome::Processed(PostProcessOutcome::Done(
            names::restore(text, &result, &settings.custom_words),
        )),
        Ok(outcome) => LongOutcome::Processed(outcome),
        Err(_) => {
            warn!("Post-processing timed out after {limit:?}; keeping the original transcription");
            LongOutcome::TimedOut
        }
    }
}

/// Every part has to work: a text half rewritten is worse than the original.
async fn in_parts<F, Fut>(text: &str, process: F) -> PostProcessOutcome
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = PostProcessOutcome>,
{
    let mut done = Vec::new();
    for part in split(text, PART_CHARS) {
        match process(part).await {
            PostProcessOutcome::Done(result) if !result.trim().is_empty() => {
                done.push(result.trim().to_string())
            }
            _ => return PostProcessOutcome::Failed,
        }
    }
    PostProcessOutcome::Done(done.join("\n\n"))
}

/// Cut `text` into parts of at most `max` characters: at the end of a line or
/// a sentence when there's one in the part's second half, else between words.
fn split(text: &str, max: usize) -> Vec<String> {
    let mut parts = Vec::new();
    let mut rest = text.trim();
    while let Some((limit, _)) = rest.char_indices().nth(max) {
        let window = &rest[..limit];
        let sentence_end = window
            .char_indices()
            .zip(window.chars().skip(1))
            .filter(|((_, c), next)| {
                *c == '\n' || (matches!(c, '.' | '!' | '?' | '…') && next.is_whitespace())
            })
            .map(|((i, c), _)| i + c.len_utf8())
            .last()
            .filter(|&end| end >= limit / 2);
        let end = sentence_end
            .or_else(|| window.rfind(char::is_whitespace))
            .unwrap_or(limit);
        parts.push(rest[..end].trim().to_string());
        rest = rest[end..].trim_start();
    }
    parts.push(rest.to_string());
    parts.retain(|part| !part.is_empty());
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::get_default_settings;

    fn words(text: &str) -> Vec<&str> {
        text.split_whitespace().collect()
    }

    fn local_settings() -> AppSettings {
        let mut settings = get_default_settings();
        settings.post_process_provider_id = "custom".into();
        settings
            .post_process_models
            .insert("custom".into(), "m".into());
        settings
            .post_process_provider_mut("custom")
            .expect("custom provider")
            .base_url = "http://127.0.0.1:1/v1".into();
        settings
    }

    #[test]
    fn parts_end_at_sentences_and_keep_every_word() {
        let text = "Então a reunião começou às três. Você já viu? ".repeat(300);
        let parts = split(&text, 1_000);
        assert!(parts.len() > 10);
        assert!(parts.iter().all(|p| p.chars().count() <= 1_000));
        assert!(parts.iter().all(|p| p.ends_with(['.', '?'])));
        assert_eq!(words(&parts.join(" ")), words(&text));
    }

    #[test]
    fn text_without_punctuation_is_cut_between_words() {
        let text = "é isso aí mesmo ".repeat(200);
        let parts = split(&text, 100);
        assert!(parts.iter().all(|p| p.chars().count() <= 100));
        assert_eq!(words(&parts.join(" ")), words(&text));
        assert_eq!(split(&"é".repeat(250), 100).len(), 3);
        assert!(split("  ", 100).is_empty());
    }

    #[test]
    fn one_failed_part_keeps_the_original() {
        let text = "Uma frase qualquer. ".repeat(400);
        let run = |fail_on: &'static str| {
            tauri::async_runtime::block_on(in_parts(&text, |part| async move {
                if part.contains(fail_on) {
                    PostProcessOutcome::Failed
                } else {
                    PostProcessOutcome::Done(part)
                }
            }))
        };
        assert_eq!(run("Uma"), PostProcessOutcome::Failed);
        match run("nada") {
            PostProcessOutcome::Done(result) => assert_eq!(words(&result), words(&text)),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_meeting_skips_a_model_on_this_computer() {
        let meeting = "palavra ".repeat(12_000);
        let outcome = tauri::async_runtime::block_on(post_process(&local_settings(), &meeting));
        assert!(matches!(outcome, LongOutcome::TooLong));
    }

    #[test]
    fn a_service_on_the_internet_has_no_length_limit() {
        let mut settings = local_settings();
        assert!(on_device(&settings));
        settings.post_process_provider_id = "openai".into();
        assert!(!on_device(&settings));
    }

    #[test]
    fn the_wait_follows_the_length_up_to_a_limit() {
        assert_eq!(time_limit(10), POST_PROCESS_TIMEOUT);
        assert_eq!(time_limit(3_001), POST_PROCESS_TIMEOUT * 2);
        assert_eq!(time_limit(80_000), POST_PROCESS_TIMEOUT * 4);
    }
}
