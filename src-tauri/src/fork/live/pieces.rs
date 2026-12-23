//! What was already transcribed of a recording, piece by piece, kept in the
//! fork's database as it comes. It survives a crash, and separating voices
//! later reuses it instead of transcribing the recording again.

use anyhow::Result;
use rusqlite::{params, Connection};
use transcribe_cpp::Transcript;

/// A transcribed stretch of a recording, in 16 kHz samples.
#[derive(Clone, Debug)]
pub struct Piece {
    pub from: usize,
    pub to: usize,
    /// The model and settings it was transcribed with.
    pub made_with: String,
    /// Its own times count from `from`. Empty where nobody spoke.
    pub transcript: Transcript,
}

pub fn save(conn: &Connection, file_name: &str, piece: &Piece) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO live_pieces
         (file_name, from_sample, to_sample, made_with, transcript) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            file_name,
            piece.from as i64,
            piece.to as i64,
            piece.made_with,
            serde_json::to_string(&piece.transcript)?
        ],
    )?;
    Ok(())
}

/// The recording's pieces from its start up to the first gap, or up to where
/// the model or its settings changed.
pub fn load(conn: &Connection, file_name: &str) -> Result<Vec<Piece>> {
    let rows = conn
        .prepare(
            "SELECT from_sample, to_sample, made_with, transcript FROM live_pieces
             WHERE file_name = ?1 ORDER BY from_sample",
        )?
        .query_map([file_name], |r| {
            Ok((
                r.get::<_, i64>(0)? as usize,
                r.get::<_, i64>(1)? as usize,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut pieces: Vec<Piece> = Vec::new();
    for (from, to, made_with, transcript) in rows {
        let fits = match pieces.last() {
            Some(last) => last.to == from && last.made_with == made_with,
            None => from == 0,
        };
        let Some(transcript) = fits
            .then(|| serde_json::from_str(&transcript).ok())
            .flatten()
        else {
            break;
        };
        pieces.push(Piece {
            from,
            to,
            made_with,
            transcript,
        });
    }
    Ok(pieces)
}

pub fn rename(conn: &Connection, from: &str, to: &str) -> Result<()> {
    conn.execute(
        "UPDATE OR REPLACE live_pieces SET file_name = ?2 WHERE file_name = ?1",
        [from, to],
    )?;
    Ok(())
}

pub fn forget(conn: &Connection, file_name: &str) -> Result<()> {
    conn.execute("DELETE FROM live_pieces WHERE file_name = ?1", [file_name])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(from: usize, to: usize, made_with: &str, text: &str) -> Piece {
        let mut transcript = Transcript::default();
        transcript.text = text.into();
        Piece {
            from,
            to,
            made_with: made_with.into(),
            transcript,
        }
    }

    #[test]
    fn pieces_come_back_until_a_gap_or_another_model() {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::fork::db::open(&dir.path().join("d.db")).unwrap();
        for p in [
            piece(0, 10, "a", "um"),
            piece(10, 25, "a", "dois"),
            piece(25, 30, "b", "outro modelo"),
        ] {
            save(&conn, "x.wav", &p).unwrap();
        }
        save(&conn, "gap.wav", &piece(5, 10, "a", "sem começo")).unwrap();
        let texts = |name: &str| -> Vec<String> {
            load(&conn, name)
                .unwrap()
                .into_iter()
                .map(|p| p.transcript.text)
                .collect()
        };
        assert_eq!(texts("x.wav"), ["um", "dois"]);
        assert!(texts("gap.wav").is_empty());

        rename(&conn, "x.wav", "y.wav").unwrap();
        assert!(texts("x.wav").is_empty());
        assert_eq!(texts("y.wav").len(), 2);
        forget(&conn, "y.wav").unwrap();
        assert!(texts("y.wav").is_empty());
    }
}
