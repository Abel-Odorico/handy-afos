//! Voice separation ("who spoke when") for the Participants tab.
//!
//! A recording is split by voice with sherpa-onnx's offline speaker
//! diarization (pyannote segmentation + a speaker-embedding model, both run
//! locally through ONNX Runtime; the models ship in
//! `resources/fork/diarization/`). Each voice's stretch of audio is then
//! transcribed on its own with the model the user picked in Handy, so every
//! line of text has a speaker and real start and end times.
//!
//! Results live in the fork's database (`speaker_runs`, `speaker_segments`,
//! `speaker_names`); voices start as "Pessoa 1", "Pessoa 2"… and can be
//! renamed. Separation is available on macOS builds; elsewhere the command
//! reports that it isn't.

use anyhow::{anyhow, bail, Result};
use log::info;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

use super::db::{self, history_paths, open};
use super::voices;
use crate::managers::transcription::{ChunkControl, TranscriptionManager};

/// Event the UI listens to while a separation runs.
pub const PROGRESS_EVENT: &str = "fork-speakers-progress";

/// Stretches shorter than this are folded into their neighbours.
const MIN_SEGMENT_MS: i64 = 600;
/// Two stretches of the same voice closer than this become one line.
const MERGE_GAP_MS: i64 = 1200;

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct SpeakerSegment {
    pub start_ms: i64,
    pub end_ms: i64,
    /// 0-based voice number, in order of first appearance.
    pub speaker: i32,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct SpeakerName {
    pub speaker: i32,
    pub name: String,
    /// Named by voice memory, not yet confirmed by the user.
    pub recognized: bool,
}

/// A separated recording.
#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct SpeakerResult {
    pub entry_id: i64,
    /// Unix seconds, when the separation ran.
    pub created_at: i64,
    pub num_speakers: i32,
    pub duration_ms: i64,
    pub segments: Vec<SpeakerSegment>,
    /// Names the user gave; voices without one show as "Pessoa N".
    pub names: Vec<SpeakerName>,
}

#[derive(Clone, Debug, Serialize)]
struct Progress {
    entry_id: i64,
    /// "separating" or "transcribing".
    stage: &'static str,
    percent: u32,
}

/// One separation at a time: it holds the transcription model.
static RUNNING: Mutex<()> = Mutex::new(());

/// Whether this build can separate voices.
#[tauri::command]
#[specta::specta]
pub fn fork_speakers_available(app: AppHandle) -> bool {
    cfg!(target_os = "macos") && model_paths(&app).is_ok()
}

fn model_paths(app: &AppHandle) -> Result<(String, String)> {
    let resolve = |name: &str| -> Result<String> {
        let path = app.path().resolve(
            format!("resources/fork/diarization/{name}"),
            tauri::path::BaseDirectory::Resource,
        )?;
        if !path.is_file() {
            bail!("Voice separation model missing: {}", path.display());
        }
        Ok(path.to_string_lossy().into_owned())
    };
    Ok((resolve("segmentation.onnx")?, resolve("embedding.onnx")?))
}

/// Raw "who spoke when" for 16 kHz mono `samples`: (start s, end s, voice).
#[cfg(target_os = "macos")]
fn diarize(
    models: (String, String),
    samples: &[f32],
    num_speakers: Option<i32>,
    mut progress: impl FnMut(u32),
) -> Result<Vec<(f32, f32, i32)>> {
    use sherpa_onnx::{
        FastClusteringConfig, OfflineSpeakerDiarization, OfflineSpeakerDiarizationConfig,
        OfflineSpeakerSegmentationModelConfig, OfflineSpeakerSegmentationPyannoteModelConfig,
        SpeakerEmbeddingExtractorConfig,
    };
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get().min(8)) as i32;
    let config = OfflineSpeakerDiarizationConfig {
        segmentation: OfflineSpeakerSegmentationModelConfig {
            pyannote: OfflineSpeakerSegmentationPyannoteModelConfig {
                model: Some(models.0),
                ..Default::default()
            },
            num_threads: threads,
            ..Default::default()
        },
        embedding: SpeakerEmbeddingExtractorConfig {
            model: Some(models.1),
            num_threads: threads,
            ..Default::default()
        },
        clustering: FastClusteringConfig {
            num_clusters: num_speakers.filter(|n| *n > 0).unwrap_or(-1),
            threshold: 0.7,
            ..Default::default()
        },
        ..Default::default()
    };
    let sd = OfflineSpeakerDiarization::create(&config)
        .ok_or_else(|| anyhow!("Could not load the voice separation models"))?;
    let result = sd
        .process_with_callback(samples, |done, total| {
            if total > 0 {
                progress((done.max(0) as u32 * 100) / total as u32);
            }
        })
        .ok_or_else(|| anyhow!("Voice separation failed"))?;
    Ok(result
        .sort_by_start_time()
        .into_iter()
        .map(|s| (s.start, s.end, s.speaker))
        .collect())
}

/// A voice print for each voice, from up to 30 s of its lines.
#[cfg(target_os = "macos")]
fn voice_prints(
    embedding_model: String,
    samples: &[f32],
    lines: &[(i64, i64, i32)],
) -> Vec<(i32, Vec<f32>)> {
    use sherpa_onnx::{SpeakerEmbeddingExtractor, SpeakerEmbeddingExtractorConfig};
    let Some(extractor) = SpeakerEmbeddingExtractor::create(&SpeakerEmbeddingExtractorConfig {
        model: Some(embedding_model),
        num_threads: 2,
        ..Default::default()
    }) else {
        return Vec::new();
    };
    let voices = lines.iter().map(|l| l.2).max().map_or(0, |m| m + 1);
    (0..voices)
        .filter_map(|voice| {
            let mut audio: Vec<f32> = Vec::new();
            for &(start, end, _) in lines.iter().filter(|l| l.2 == voice) {
                let from = (start * 16) as usize;
                let to = ((end * 16) as usize).min(samples.len());
                audio.extend_from_slice(&samples[from.min(to)..to]);
                if audio.len() >= 30 * 16_000 {
                    break;
                }
            }
            if audio.len() < 16_000 {
                return None; // under a second: too little to recognize
            }
            let stream = extractor.create_stream()?;
            stream.accept_waveform(16_000, &audio);
            stream.input_finished();
            if !extractor.is_ready(&stream) {
                return None;
            }
            extractor.compute(&stream).map(|p| (voice, p))
        })
        .collect()
}

#[cfg(not(target_os = "macos"))]
fn voice_prints(_: String, _: &[f32], _: &[(i64, i64, i32)]) -> Vec<(i32, Vec<f32>)> {
    Vec::new()
}

#[cfg(not(target_os = "macos"))]
fn diarize(
    _models: (String, String),
    _samples: &[f32],
    _num_speakers: Option<i32>,
    _progress: impl FnMut(u32),
) -> Result<Vec<(f32, f32, i32)>> {
    bail!("Voice separation is only available in the macOS build for now")
}

/// Clean up raw turns into readable lines: drop blips, join a voice's
/// consecutive turns, and number voices by first appearance.
fn tidy(raw: &[(f32, f32, i32)], total_ms: i64) -> Vec<(i64, i64, i32)> {
    let mut turns: Vec<(i64, i64, i32)> = raw
        .iter()
        .map(|&(s, e, v)| ((s * 1000.0) as i64, ((e * 1000.0) as i64).min(total_ms), v))
        .filter(|&(s, e, _)| e > s)
        .collect();
    turns.sort_by_key(|t| t.0);

    let mut merged: Vec<(i64, i64, i32)> = Vec::new();
    for t in turns {
        if let Some(last) = merged.last_mut() {
            if last.2 == t.2 && t.0 - last.1 <= MERGE_GAP_MS {
                last.1 = last.1.max(t.1);
                continue;
            }
        }
        merged.push(t);
    }
    // Fold blips into the line before (or drop a leading one).
    let mut lines: Vec<(i64, i64, i32)> = Vec::new();
    for t in merged {
        if t.1 - t.0 < MIN_SEGMENT_MS {
            if let Some(last) = lines.last_mut() {
                last.1 = last.1.max(t.1);
            }
            continue;
        }
        match lines.last_mut() {
            Some(last) if last.2 == t.2 => last.1 = last.1.max(t.1),
            _ => lines.push(t),
        }
    }
    // Renumber voices 0, 1, 2… by first appearance.
    let mut order: Vec<i32> = Vec::new();
    for l in &mut lines {
        let idx = match order.iter().position(|v| *v == l.2) {
            Some(i) => i,
            None => {
                order.push(l.2);
                order.len() - 1
            }
        };
        l.2 = idx as i32;
    }
    lines
}

/// Waits out dictation, like Handy's own background transcriptions.
pub(super) struct YieldToDictation<'a> {
    pub(super) app: &'a AppHandle,
}

impl ChunkControl for YieldToDictation<'_> {
    fn proceed(&self) -> bool {
        while crate::tray::dictation_in_progress(self.app) {
            std::thread::sleep(Duration::from_millis(250));
        }
        true
    }
    fn progress(&self, _done: usize, _total: usize) {}
}

fn emit(app: &AppHandle, entry_id: i64, stage: &'static str, percent: u32) {
    let _ = app.emit(
        PROGRESS_EVENT,
        Progress {
            entry_id,
            stage,
            percent: percent.min(100),
        },
    );
}

fn recording_of(app: &AppHandle, entry_id: i64) -> Result<std::path::PathBuf> {
    let conn = open(&db::path(app)?)?;
    let file_name: Option<String> = conn
        .query_row(
            "SELECT file_name FROM dashboard_events WHERE entry_id = ?1",
            [entry_id],
            |r| r.get(0),
        )
        .ok()
        .flatten();
    let file_name = match file_name {
        Some(f) => f,
        None => {
            // Not logged with its file yet: ask Handy's history.
            let (history_db, _) = history_paths(app)?;
            rusqlite::Connection::open(history_db)?.query_row(
                "SELECT file_name FROM transcription_history WHERE id = ?1",
                [entry_id],
                |r| r.get(0),
            )?
        }
    };
    let (_, recordings) = history_paths(app)?;
    let path = recordings.join(&file_name);
    if !path.is_file() {
        bail!("Handy already deleted this recording, so its voices can't be separated. To keep recordings, set History > Recording retention to keep them.");
    }
    Ok(path)
}

/// Whether a separation is running.
pub(super) fn is_busy() -> bool {
    matches!(RUNNING.try_lock(), Err(std::sync::TryLockError::WouldBlock))
}

pub(super) fn run(
    app: &AppHandle,
    entry_id: i64,
    num_speakers: Option<i32>,
) -> Result<SpeakerResult> {
    let _guard = RUNNING
        .try_lock()
        .map_err(|_| anyhow!("Another recording is being separated; try again when it finishes"))?;
    separate(app, entry_id, num_speakers)
}

/// Like the command, but waits for its turn: for recorded calls.
pub(super) fn run_when_free(app: &AppHandle, entry_id: i64) -> Result<SpeakerResult> {
    let _guard = RUNNING.lock().unwrap_or_else(|p| p.into_inner());
    separate(app, entry_id, None)
}

fn separate(app: &AppHandle, entry_id: i64, num_speakers: Option<i32>) -> Result<SpeakerResult> {
    let models = model_paths(app)?;
    let path = recording_of(app, entry_id)?;
    let samples = crate::audio_toolkit::decode_audio_file(&path)?;
    if samples.is_empty() {
        bail!("The recording has no audio");
    }
    let total_ms = samples.len() as i64 * 1000 / 16_000;

    emit(app, entry_id, "separating", 0);
    let embedding_model = models.1.clone();
    let raw = diarize(models, &samples, num_speakers, |p| {
        emit(app, entry_id, "separating", p)
    })?;
    let lines = tidy(&raw, total_ms);
    if lines.is_empty() {
        bail!("No speech was found in the recording");
    }
    info!("Separated entry {entry_id} into {} lines", lines.len());
    let prints = voice_prints(embedding_model, &samples, &lines);

    let tm = Arc::clone(&app.state::<Arc<TranscriptionManager>>());
    tm.set_job_active(true);
    let control = YieldToDictation { app };
    let mut segments = Vec::new();
    let transcribed = (|| -> Result<()> {
        for (i, &(start, end, speaker)) in lines.iter().enumerate() {
            emit(
                app,
                entry_id,
                "transcribing",
                (i * 100 / lines.len()) as u32,
            );
            let from = (start * 16) as usize;
            let to = ((end * 16) as usize).min(samples.len());
            let text = tm
                .transcribe_in_chunks(samples[from..to].to_vec(), &control)?
                .map(|t| t.text.trim().to_string())
                .unwrap_or_default();
            if !text.is_empty() {
                segments.push(SpeakerSegment {
                    start_ms: start,
                    end_ms: end,
                    speaker,
                    text,
                });
            }
        }
        Ok(())
    })();
    tm.set_job_active(false);
    if !crate::tray::dictation_in_progress(app) {
        tm.maybe_unload_immediately("voice separation");
    }
    transcribed?;
    emit(app, entry_id, "transcribing", 100);

    let num_speakers = segments
        .iter()
        .map(|s| s.speaker)
        .max()
        .map_or(0, |m| m + 1);
    save(
        &db::path(app)?,
        entry_id,
        total_ms,
        num_speakers,
        &segments,
        &prints,
    )?;
    super::iphone::mark_dirty();
    load(&db::path(app)?, entry_id)?.ok_or_else(|| anyhow!("Separation was not saved"))
}

fn save(
    db_path: &Path,
    entry_id: i64,
    duration_ms: i64,
    num_speakers: i32,
    segments: &[SpeakerSegment],
    prints: &[(i32, Vec<f32>)],
) -> Result<()> {
    let mut conn = open(db_path)?;
    let known = voices::known(&conn)?;
    let tx = conn.transaction()?;
    // A new run numbers voices afresh, so old names no longer fit.
    for table in ["speaker_segments", "speaker_names", "speaker_embeddings"] {
        tx.execute(
            &format!("DELETE FROM {table} WHERE entry_id = ?1"),
            [entry_id],
        )?;
    }
    for (speaker, print) in prints {
        tx.execute(
            "INSERT INTO speaker_embeddings (entry_id, speaker, embedding) VALUES (?1, ?2, ?3)",
            params![entry_id, speaker, voices::to_blob(print)],
        )?;
    }
    for (speaker, name) in voices::assign(prints, &known) {
        tx.execute(
            "INSERT INTO speaker_names (entry_id, speaker, name, recognized) VALUES (?1, ?2, ?3, 1)",
            params![entry_id, speaker, name],
        )?;
    }
    tx.execute(
        "INSERT OR REPLACE INTO speaker_runs (entry_id, created_at, num_speakers, duration_ms)
         VALUES (?1, ?2, ?3, ?4)",
        params![
            entry_id,
            chrono::Utc::now().timestamp(),
            num_speakers,
            duration_ms
        ],
    )?;
    for (i, s) in segments.iter().enumerate() {
        tx.execute(
            "INSERT INTO speaker_segments (entry_id, idx, start_ms, end_ms, speaker, text)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![entry_id, i as i64, s.start_ms, s.end_ms, s.speaker, s.text],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub(super) fn load(db_path: &Path, entry_id: i64) -> Result<Option<SpeakerResult>> {
    let conn = open(db_path)?;
    let run: Option<(i64, i32, i64)> = conn
        .query_row(
            "SELECT created_at, num_speakers, duration_ms FROM speaker_runs WHERE entry_id = ?1",
            [entry_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .ok();
    let Some((created_at, num_speakers, duration_ms)) = run else {
        return Ok(None);
    };
    let segments = conn
        .prepare(
            "SELECT start_ms, end_ms, speaker, text FROM speaker_segments
             WHERE entry_id = ?1 ORDER BY idx",
        )?
        .query_map([entry_id], |r| {
            Ok(SpeakerSegment {
                start_ms: r.get(0)?,
                end_ms: r.get(1)?,
                speaker: r.get(2)?,
                text: r.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let names = conn
        .prepare(
            "SELECT speaker, name, recognized FROM speaker_names
             WHERE entry_id = ?1 ORDER BY speaker",
        )?
        .query_map([entry_id], |r| {
            Ok(SpeakerName {
                speaker: r.get(0)?,
                name: r.get(1)?,
                recognized: r.get::<_, i64>(2)? != 0,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(Some(SpeakerResult {
        entry_id,
        created_at,
        num_speakers,
        duration_ms,
        segments,
        names,
    }))
}

/// Separate a transcription's recording by voice and transcribe each voice's
/// lines. `num_speakers` fixes how many voices to find; `None` guesses.
/// Progress arrives as `fork-speakers-progress` events.
#[tauri::command]
#[specta::specta]
pub async fn fork_separate_speakers(
    app: AppHandle,
    entry_id: i64,
    num_speakers: Option<i32>,
) -> Result<SpeakerResult, String> {
    tauri::async_runtime::spawn_blocking(move || run(&app, entry_id, num_speakers))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

/// A transcription's separated voices, if it has been separated.
#[tauri::command]
#[specta::specta]
pub fn fork_get_speakers(app: AppHandle, entry_id: i64) -> Result<Option<SpeakerResult>, String> {
    db::path(&app)
        .and_then(|p| load(&p, entry_id))
        .map_err(|e| e.to_string())
}

/// Name a voice (or confirm a recognized name) and remember its voice print
/// under that name; an empty name goes back to "Pessoa N".
#[tauri::command]
#[specta::specta]
pub fn fork_rename_speaker(
    app: AppHandle,
    entry_id: i64,
    speaker: i32,
    name: String,
) -> Result<(), String> {
    let run = || -> Result<()> {
        let conn = open(&db::path(&app)?)?;
        let name = name.trim();
        if name.is_empty() {
            conn.execute(
                "DELETE FROM speaker_names WHERE entry_id = ?1 AND speaker = ?2",
                params![entry_id, speaker],
            )?;
        } else {
            conn.execute(
                "INSERT OR REPLACE INTO speaker_names (entry_id, speaker, name, recognized)
                 VALUES (?1, ?2, ?3, 0)",
                params![entry_id, speaker, name],
            )?;
            voices::learn(&conn, entry_id, speaker, name)?;
        }
        super::iphone::mark_dirty();
        Ok(())
    };
    run().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tidy_merges_a_voices_turns_drops_blips_and_renumbers() {
        let raw = [
            (0.0, 2.0, 3),
            (2.5, 4.0, 3), // same voice, short gap: joins the first line
            (4.1, 4.3, 1), // short, but joins the same voice's next turn
            (5.0, 9.0, 1),
            (9.05, 9.15, 2), // blip of another voice: folded into the line before
            (9.2, 12.0, 3),
        ];
        assert_eq!(
            tidy(&raw, 11_000),
            vec![(0, 4000, 0), (4100, 9150, 1), (9200, 11_000, 0)]
        );
    }

    #[test]
    fn save_load_and_names_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("d.db");
        let segs = vec![
            SpeakerSegment {
                start_ms: 0,
                end_ms: 1000,
                speaker: 0,
                text: "oi".into(),
            },
            SpeakerSegment {
                start_ms: 1000,
                end_ms: 2000,
                speaker: 1,
                text: "olá".into(),
            },
        ];
        save(&path, 7, 2000, 2, &segs, &[]).unwrap();
        open(&path)
            .unwrap()
            .execute("INSERT INTO speaker_names VALUES (7, 1, 'Marina', 0)", [])
            .unwrap();
        let r = load(&path, 7).unwrap().unwrap();
        assert_eq!(r.num_speakers, 2);
        assert_eq!(r.segments.len(), 2);
        assert_eq!(r.names[0].name, "Marina");
        // A second run replaces the lines, and names that no longer fit.
        save(&path, 7, 2000, 1, &segs[..1], &[]).unwrap();
        let r = load(&path, 7).unwrap().unwrap();
        assert_eq!(r.segments.len(), 1);
        assert!(r.names.is_empty());
        assert!(load(&path, 8).unwrap().is_none());
    }

    #[test]
    fn a_named_voice_is_recognized_in_the_next_recording() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("d.db");
        let seg = |speaker| SpeakerSegment {
            start_ms: 0,
            end_ms: 1000,
            speaker,
            text: "oi".into(),
        };
        let ana = vec![0.9f32, 0.1, 0.0];
        let other = vec![0.0f32, 0.2, 0.9];
        save(&path, 1, 1000, 1, &[seg(0)], &[(0, ana.clone())]).unwrap();
        let conn = open(&path).unwrap();
        conn.execute("INSERT INTO speaker_names VALUES (1, 0, 'Ana', 0)", [])
            .unwrap();
        voices::learn(&conn, 1, 0, "Ana").unwrap();
        // Next recording: Ana is now the second voice.
        save(
            &path,
            2,
            2000,
            2,
            &[seg(0), seg(1)],
            &[(0, other), (1, vec![0.85, 0.15, 0.05])],
        )
        .unwrap();
        let names = load(&path, 2).unwrap().unwrap().names;
        assert_eq!(names.len(), 1);
        assert_eq!((names[0].speaker, names[0].recognized), (1, true));
        assert_eq!(names[0].name, "Ana");
    }

    /// Runs the real models: set FORK_DIARIZATION_DIR to a folder with
    /// segmentation.onnx, embedding.onnx and a multi-speaker test.wav.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn diarize_finds_several_voices_in_a_real_recording() {
        let dir = std::path::PathBuf::from(std::env::var("FORK_DIARIZATION_DIR").unwrap());
        let samples = crate::audio_toolkit::decode_audio_file(&dir.join("test.wav")).unwrap();
        let models = (
            dir.join("segmentation.onnx").to_string_lossy().into_owned(),
            dir.join("embedding.onnx").to_string_lossy().into_owned(),
        );
        let raw = diarize(models, &samples, None, |_| {}).unwrap();
        let lines = tidy(&raw, samples.len() as i64 / 16);
        let voices = lines.iter().map(|l| l.2).max().unwrap() + 1;
        println!("{voices} voices, {} lines: {lines:?}", lines.len());
        assert!(voices >= 2);
    }
}
