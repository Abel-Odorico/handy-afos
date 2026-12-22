//! Fetching the model that tells voices apart, the first time it's needed.
//! It's in Handy's catalog, but Handy doesn't offer it.
//!
//! A child module of `managers::model` (see the `Fork` line there), so it can
//! use Handy's own download: resumed, retried, and with mirrors.

use anyhow::{anyhow, Result};
use hf_hub::api::tokio::CancellationToken;
use std::path::PathBuf;
use tauri::Emitter;

use super::{hf_cached_path, FileTransfer, ModelManager, ProgressTarget};

/// Its id in `model-download-*` events.
pub const VOICE_MODEL_ID: &str = "voice-model";

impl ModelManager {
    /// The voice model's file, once it's fully on disk.
    pub fn voice_model_path(&self) -> Option<PathBuf> {
        let (file, _) = crate::catalog::voice_model()?;
        hf_cached_path(&file.repo_id, &file.revision, &file.filename).or_else(|| {
            let local = self.models_dir.join(&file.filename);
            local.is_file().then_some(local)
        })
    }

    /// Downloads the voice model unless it's on disk. `None` if cancelled.
    pub async fn fetch_voice_model(&self, cancel: &CancellationToken) -> Result<Option<PathBuf>> {
        if let Some(path) = self.voice_model_path() {
            return Ok(Some(path));
        }
        let (file, mirrors) = crate::catalog::voice_model()
            .ok_or_else(|| anyhow!("The catalog has no voice separation model"))?;
        let transfer = FileTransfer {
            label: "the voice separation model",
            repo_id: &file.repo_id,
            revision: &file.revision,
            filename: &file.filename,
            mirrors,
            progress: ProgressTarget::own(VOICE_MODEL_ID),
        };
        let fetched = self.fetch_hf_file(&transfer, cancel).await;
        // Either way the window stops counting it as a download.
        let _ = self
            .app_handle
            .emit("model-download-complete", VOICE_MODEL_ID);
        if !fetched? {
            return Ok(None);
        }
        self.voice_model_path()
            .map(Some)
            .ok_or_else(|| anyhow!("The voice separation model was not saved"))
    }
}
