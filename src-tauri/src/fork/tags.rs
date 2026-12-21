//! Tags the user puts on conversations, one per client or project. They need
//! no language model and never leave `dashboard.db`.

use anyhow::{bail, Result};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::AppHandle;

use super::db::{self, open};

/// Size of the palette in `src/fork/shared/format.ts`.
const COLORS: i64 = 8;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct Tag {
    pub id: i64,
    pub name: String,
    /// Index in the fork's color palette.
    pub color: i32,
}

/// One tag on one conversation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct EntryTag {
    pub entry_id: i64,
    pub tag_id: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct TagsOverview {
    pub tags: Vec<Tag>,
    pub entries: Vec<EntryTag>,
}

fn all(conn: &Connection) -> Result<Vec<Tag>> {
    let mut tags = conn
        .prepare("SELECT id, name, color FROM tags")?
        .query_map([], |r| {
            Ok(Tag {
                id: r.get(0)?,
                name: r.get(1)?,
                color: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    tags.sort_by_key(|t| t.name.to_lowercase());
    Ok(tags)
}

fn clean(name: &str) -> Result<String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        bail!("empty_name");
    }
    Ok(name)
}

/// SQLite only folds ASCII case, so names are compared here.
fn find(conn: &Connection, name: &str) -> Result<Option<i64>> {
    let name = name.to_lowercase();
    Ok(all(conn)?
        .into_iter()
        .find(|t| t.name.to_lowercase() == name)
        .map(|t| t.id))
}

/// Put the tag called `name` on a conversation, creating it if it's new.
fn tag(conn: &Connection, entry_id: i64, name: &str) -> Result<()> {
    let name = clean(name)?;
    let tag_id = match find(conn, &name)? {
        Some(id) => id,
        None => {
            // The least used color, so the first tags all look different.
            let color: i64 = (0..COLORS)
                .map(|c| {
                    conn.query_row("SELECT COUNT(*) FROM tags WHERE color = ?1", [c], |r| {
                        r.get::<_, i64>(0)
                    })
                    .map(|n| (n, c))
                })
                .collect::<rusqlite::Result<Vec<_>>>()?
                .into_iter()
                .min()
                .map_or(0, |(_, c)| c);
            conn.execute(
                "INSERT INTO tags (name, color) VALUES (?1, ?2)",
                params![name, color],
            )?;
            conn.last_insert_rowid()
        }
    };
    conn.execute(
        "INSERT OR IGNORE INTO entry_tags (entry_id, tag_id) VALUES (?1, ?2)",
        params![entry_id, tag_id],
    )?;
    Ok(())
}

fn rename(conn: &Connection, tag_id: i64, name: &str) -> Result<()> {
    let name = clean(name)?;
    if find(conn, &name)?.is_some_and(|id| id != tag_id) {
        bail!("name_taken");
    }
    conn.execute(
        "UPDATE tags SET name = ?2 WHERE id = ?1",
        params![tag_id, name],
    )?;
    Ok(())
}

fn delete(conn: &Connection, tag_id: i64) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM entry_tags WHERE tag_id = ?1", [tag_id])?;
    tx.execute("DELETE FROM tags WHERE id = ?1", [tag_id])?;
    Ok(tx.commit()?)
}

/// The names of a conversation's tags.
pub fn names_of(conn: &Connection, entry_id: i64) -> Result<Vec<String>> {
    Ok(conn
        .prepare(
            "SELECT t.name FROM entry_tags e JOIN tags t ON t.id = e.tag_id
             WHERE e.entry_id = ?1 ORDER BY t.name",
        )?
        .query_map([entry_id], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?)
}

fn with_db<T>(app: &AppHandle, run: impl FnOnce(&Connection) -> Result<T>) -> Result<T, String> {
    db::path(app)
        .and_then(|p| open(&p))
        .and_then(|conn| run(&conn))
        .map_err(|e| e.to_string())
}

/// Every tag, and which conversations carry them.
#[tauri::command]
#[specta::specta]
pub fn fork_tags(app: AppHandle) -> Result<TagsOverview, String> {
    with_db(&app, |conn| {
        let entries = conn
            .prepare("SELECT entry_id, tag_id FROM entry_tags")?
            .query_map([], |r| {
                Ok(EntryTag {
                    entry_id: r.get(0)?,
                    tag_id: r.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(TagsOverview {
            tags: all(conn)?,
            entries,
        })
    })
}

/// Tag a conversation, creating the tag if there's none with that name.
#[tauri::command]
#[specta::specta]
pub fn fork_tag_entry(app: AppHandle, entry_id: i64, name: String) -> Result<(), String> {
    with_db(&app, |conn| tag(conn, entry_id, &name))
}

/// Take a tag off a conversation. The tag itself stays.
#[tauri::command]
#[specta::specta]
pub fn fork_untag_entry(app: AppHandle, entry_id: i64, tag_id: i64) -> Result<(), String> {
    with_db(&app, |conn| {
        conn.execute(
            "DELETE FROM entry_tags WHERE entry_id = ?1 AND tag_id = ?2",
            params![entry_id, tag_id],
        )?;
        Ok(())
    })
}

/// Rename a tag; fails with `name_taken` if another one has that name.
#[tauri::command]
#[specta::specta]
pub fn fork_rename_tag(app: AppHandle, tag_id: i64, name: String) -> Result<(), String> {
    with_db(&app, |conn| rename(conn, tag_id, &name))
}

/// Delete a tag from every conversation. The conversations stay.
#[tauri::command]
#[specta::specta]
pub fn fork_delete_tag(app: AppHandle, tag_id: i64) -> Result<(), String> {
    with_db(&app, |conn| delete(conn, tag_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_reused_whatever_the_case_or_spacing() {
        let dir = tempfile::tempdir().unwrap();
        let conn = open(&dir.path().join("d.db")).unwrap();
        tag(&conn, 1, "Ação  Média").unwrap();
        tag(&conn, 2, " AÇÃO média ").unwrap();
        tag(&conn, 2, "Outro").unwrap();
        let tags = all(&conn).unwrap();
        assert_eq!(tags.len(), 2);
        assert_ne!(tags[0].color, tags[1].color);
        assert_eq!(names_of(&conn, 2).unwrap(), ["Ação Média", "Outro"]);
        assert!(tag(&conn, 1, "  ").is_err());
    }

    #[test]
    fn renaming_refuses_a_taken_name_and_deleting_unlinks() {
        let dir = tempfile::tempdir().unwrap();
        let conn = open(&dir.path().join("d.db")).unwrap();
        tag(&conn, 1, "A").unwrap();
        tag(&conn, 1, "B").unwrap();
        let a = find(&conn, "a").unwrap().unwrap();
        assert_eq!(rename(&conn, a, "b").unwrap_err().to_string(), "name_taken");
        rename(&conn, a, "a").unwrap();
        assert_eq!(names_of(&conn, 1).unwrap(), ["B", "a"]);
        delete(&conn, a).unwrap();
        assert_eq!(names_of(&conn, 1).unwrap(), ["B"]);
    }
}
