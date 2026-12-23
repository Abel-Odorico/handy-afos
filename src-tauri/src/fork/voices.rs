//! Voice memory: once a voice is named in one recording, the fork keeps an
//! average "voice print" (speaker embedding) under that name and uses it to
//! name the same person in the next recordings it separates.
//!
//! Prints are compared by cosine similarity. A separated voice takes a known
//! name when it is the best match above [`MATCH_THRESHOLD`] and no other voice
//! of the same recording matched that name better.

use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::AppHandle;

use super::db::{self, open};

/// Cosine similarity a voice needs to be called by a remembered name.
/// WeSpeaker prints of one person usually score 0.6+, of two people < 0.35.
pub const MATCH_THRESHOLD: f32 = 0.5;

pub fn to_blob(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

pub fn from_blob(b: &[u8]) -> Vec<f32> {
    b.chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

fn normalized(v: &[f32]) -> Vec<f32> {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if n == 0.0 {
        v.to_vec()
    } else {
        v.iter().map(|x| x / n).collect()
    }
}

pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let (a, b) = (normalized(a), normalized(b));
    a.iter().zip(&b).map(|(x, y)| x * y).sum()
}

/// Two prints of one person as one, by how much each heard of them.
pub fn blend(a: &[f32], a_weight: f32, b: &[f32], b_weight: f32) -> Vec<f32> {
    let sum: Vec<f32> = normalized(a)
        .iter()
        .zip(normalized(b))
        .map(|(x, y)| x * a_weight + y * b_weight)
        .collect();
    normalized(&sum)
}

/// Pairs each voice of a recording with a remembered name: best scores
/// first, one name per voice and one voice per name.
pub fn assign(prints: &[(i32, Vec<f32>)], known: &[(String, Vec<f32>)]) -> Vec<(i32, String)> {
    let mut pairs: Vec<(f32, i32, &str)> = prints
        .iter()
        .flat_map(|(speaker, p)| {
            known
                .iter()
                .map(move |(name, k)| (cosine(p, k), *speaker, name.as_str()))
        })
        .filter(|(score, _, _)| *score >= MATCH_THRESHOLD)
        .collect();
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out: Vec<(i32, String)> = Vec::new();
    for (_, speaker, name) in pairs {
        if out.iter().any(|(s, n)| *s == speaker || n == name) {
            continue;
        }
        out.push((speaker, name.to_string()));
    }
    out.sort_by_key(|p| p.0);
    out
}

pub fn known(conn: &Connection) -> Result<Vec<(String, Vec<f32>)>> {
    Ok(conn
        .prepare("SELECT name, embedding FROM voices")?
        .query_map([], |r| {
            Ok((r.get::<_, String>(0)?, from_blob(&r.get::<_, Vec<u8>>(1)?)))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?)
}

/// Folds a recording's voice into the print remembered under `name`.
pub fn learn(conn: &Connection, entry_id: i64, speaker: i32, name: &str) -> Result<()> {
    let print: Option<Vec<u8>> = conn
        .query_row(
            "SELECT embedding FROM speaker_embeddings WHERE entry_id = ?1 AND speaker = ?2",
            params![entry_id, speaker],
            |r| r.get(0),
        )
        .optional()?;
    let Some(print) = print.map(|b| normalized(&from_blob(&b))) else {
        return Ok(());
    };
    let old: Option<(Vec<u8>, i64)> = conn
        .query_row(
            "SELECT embedding, samples FROM voices WHERE name = ?1",
            [name],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let (merged, samples) = match old {
        Some((blob, n)) => {
            let old = from_blob(&blob);
            if old.len() != print.len() {
                (print, 1)
            } else {
                let n = n.max(1) as f32;
                let sum: Vec<f32> = old.iter().zip(&print).map(|(o, p)| o * n + p).collect();
                (normalized(&sum), n as i64 + 1)
            }
        }
        None => (print, 1),
    };
    conn.execute(
        "INSERT OR REPLACE INTO voices (name, embedding, samples, updated_at)
         VALUES (?1, ?2, ?3, ?4)",
        params![
            name,
            to_blob(&merged),
            samples,
            chrono::Utc::now().timestamp()
        ],
    )?;
    Ok(())
}

/// One named person in one separated recording.
#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct PersonAppearance {
    pub name: String,
    pub entry_id: i64,
    /// Unix seconds of the transcription.
    pub timestamp: i64,
    pub talk_ms: i64,
    pub turns: i32,
    pub words: i32,
    /// Named by voice memory and not yet confirmed by the user.
    pub recognized: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct PeopleOverview {
    pub appearances: Vec<PersonAppearance>,
    /// Names the fork can recognize in new recordings.
    pub remembered: Vec<String>,
}

pub fn overview(conn: &Connection) -> Result<PeopleOverview> {
    let mut stmt = conn.prepare(
        "SELECT n.name, n.entry_id, COALESCE(e.timestamp, r.created_at), n.recognized,
                s.start_ms, s.end_ms, s.text, s.idx
         FROM speaker_names n
         JOIN speaker_runs r ON r.entry_id = n.entry_id
         LEFT JOIN dashboard_events e ON e.entry_id = n.entry_id
         JOIN speaker_segments s ON s.entry_id = n.entry_id AND s.speaker = n.speaker
         ORDER BY n.entry_id, n.name, s.idx",
    )?;
    let mut appearances: Vec<PersonAppearance> = Vec::new();
    let mut rows = stmt.query([])?;
    let mut last_idx = 0;
    while let Some(r) = rows.next()? {
        let idx: i64 = r.get(7)?;
        // A long turn takes several lines in a row.
        let same_turn = idx == last_idx + 1;
        last_idx = idx;
        let name: String = r.get(0)?;
        let entry_id: i64 = r.get(1)?;
        let (start, end): (i64, i64) = (r.get(4)?, r.get(5)?);
        let words = r.get::<_, String>(6)?.split_whitespace().count() as i32;
        match appearances.last_mut() {
            Some(a) if a.entry_id == entry_id && a.name == name => {
                a.talk_ms += end - start;
                a.turns += i32::from(!same_turn);
                a.words += words;
            }
            _ => appearances.push(PersonAppearance {
                name,
                entry_id,
                timestamp: r.get(2)?,
                talk_ms: end - start,
                turns: 1,
                words,
                recognized: r.get::<_, i64>(3)? != 0,
            }),
        }
    }
    let remembered = conn
        .prepare("SELECT name FROM voices ORDER BY name")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<String>>>()?;
    Ok(PeopleOverview {
        appearances,
        remembered,
    })
}

/// Every named person across separated recordings, and the remembered voices.
#[tauri::command]
#[specta::specta]
pub fn fork_people_overview(app: AppHandle) -> Result<PeopleOverview, String> {
    db::path(&app)
        .and_then(|p| overview(&open(&p)?))
        .map_err(|e| e.to_string())
}

/// Stops recognizing `name` in new recordings. Names already given stay.
#[tauri::command]
#[specta::specta]
pub fn fork_forget_voice(app: AppHandle, name: String) -> Result<(), String> {
    let run = || -> Result<()> {
        open(&db::path(&app)?)?.execute("DELETE FROM voices WHERE name = ?1", [name])?;
        Ok(())
    };
    run().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assign_picks_best_unique_matches_above_threshold() {
        let known = vec![
            ("Ana".to_string(), vec![1.0, 0.0, 0.0]),
            ("Bia".to_string(), vec![0.0, 1.0, 0.0]),
        ];
        let prints = vec![
            (0, vec![0.9, 0.1, 0.0]),  // Ana
            (1, vec![0.8, 0.3, 0.0]),  // also closest to Ana, but weaker
            (2, vec![0.0, 0.0, 1.0]),  // nobody
            (3, vec![0.1, 0.95, 0.1]), // Bia
        ];
        assert_eq!(
            assign(&prints, &known),
            vec![(0, "Ana".to_string()), (3, "Bia".to_string())]
        );
    }

    #[test]
    fn learn_averages_and_overview_sums_turns() {
        let dir = tempfile::tempdir().unwrap();
        let conn = open(&dir.path().join("d.db")).unwrap();
        conn.execute_batch(
            "INSERT INTO speaker_runs VALUES (1, 100, 2, 5000);
             INSERT INTO speaker_segments VALUES (1, 0, 0, 1000, 0, 'oi tudo bem');
             INSERT INTO speaker_segments VALUES (1, 1, 1000, 3000, 1, 'tudo');
             INSERT INTO speaker_segments VALUES (1, 2, 3000, 4000, 0, 'que');
             INSERT INTO speaker_segments VALUES (1, 3, 4000, 5000, 0, 'bom');
             INSERT INTO speaker_names VALUES (1, 0, 'Ana', 0);",
        )
        .unwrap();
        for (speaker, v) in [(0, [1.0f32, 0.0]), (1, [0.0, 1.0])] {
            conn.execute(
                "INSERT INTO speaker_embeddings VALUES (1, ?1, ?2)",
                params![speaker, to_blob(&v)],
            )
            .unwrap();
        }
        learn(&conn, 1, 0, "Ana").unwrap();
        learn(&conn, 1, 1, "Ana").unwrap();
        let k = known(&conn).unwrap();
        assert_eq!(k.len(), 1);
        assert!((k[0].1[0] - k[0].1[1]).abs() < 1e-6); // the average of both
        let o = overview(&conn).unwrap();
        assert_eq!(o.remembered, vec!["Ana".to_string()]);
        assert_eq!(o.appearances.len(), 1);
        let a = &o.appearances[0];
        assert_eq!(
            (a.talk_ms, a.turns, a.words, a.timestamp),
            (3000, 2, 5, 100)
        );
    }
}
