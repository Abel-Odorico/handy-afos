use super::*;
use std::fs;

/// A computer with its own database, syncing through a shared folder.
struct Mac {
    dir: tempfile::TempDir,
    conn: Connection,
    name: &'static str,
    receive_only: bool,
    shared: Shared,
}

const NOW: i64 = 1_800_000_000_000;

impl Mac {
    fn new(name: &'static str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("recordings")).unwrap();
        let conn = open(&dir.path().join("dashboard.db")).unwrap();
        Self {
            dir,
            conn,
            name,
            receive_only: false,
            shared: Shared::default(),
        }
    }

    /// Another computer that got this one's data by export and import.
    fn copy_to(&self, name: &'static str) -> Self {
        let mut other = Mac::new(name);
        let path = other.dir.path().join("copy.db");
        self.conn
            .execute("VACUUM INTO ?1", [path.to_string_lossy()])
            .unwrap();
        other.conn = open(&path).unwrap();
        other
    }

    fn say(&self, id: i64, timestamp: i64, text: &str) {
        self.run(&format!(
            "INSERT INTO dashboard_events
                (entry_id, timestamp, kind, words, chars, text, preview, source_name)
             VALUES ({id}, {timestamp}, 'file', {}, {}, '{text}', '{text}', 'reunião.m4a')",
            text.split_whitespace().count(),
            text.len()
        ));
    }

    fn separate(&self, id: i64, at: i64, lines: &[&str]) {
        apply_lines(&self.conn, id, at, lines);
    }

    fn run(&self, sql: &str) {
        self.conn.execute_batch(sql).unwrap();
    }

    fn round(&mut self, folder: &Path, now: i64) -> RoundResult {
        sync_round(
            &mut self.conn,
            &Round {
                folder,
                computer: self.name,
                shared: &self.shared,
                receive_only: self.receive_only,
                changed_here: true,
                now: NOW + now,
            },
        )
        .unwrap()
    }

    fn list(&self, sql: &str) -> Vec<String> {
        self.conn
            .prepare(sql)
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    fn texts(&self) -> Vec<String> {
        self.list("SELECT text FROM dashboard_events WHERE text IS NOT NULL ORDER BY text")
    }

    /// Everything that is synced, without local ids.
    fn view(&self) -> Vec<String> {
        [
            "SELECT s.uid || e.timestamp || e.kind || e.words || e.chars || ifnull(e.text, '-')
                || ifnull(e.preview, '-') || (e.deleted_at IS NOT NULL)
             FROM dashboard_events e JOIN sync_entries s USING (entry_id) ORDER BY 1",
            "SELECT s.uid || r.created_at || r.num_speakers || g.idx || g.speaker || g.text
             FROM speaker_runs r JOIN speaker_segments g USING (entry_id)
             JOIN sync_entries s USING (entry_id) ORDER BY 1",
            "SELECT s.uid || n.speaker || n.name || n.recognized FROM speaker_names n
             JOIN sync_entries s USING (entry_id) ORDER BY 1",
            "SELECT s.uid || hex(p.embedding) FROM speaker_embeddings p
             JOIN sync_entries s USING (entry_id) ORDER BY 1",
            "SELECT name || color FROM tags ORDER BY 1",
            "SELECT s.uid || t.name FROM entry_tags e JOIN sync_entries s USING (entry_id)
             JOIN tags t ON t.id = e.tag_id ORDER BY 1",
            "SELECT name || hex(embedding) || samples FROM voices ORDER BY 1",
            "SELECT ifnull(s.uid, u.key) || u.report FROM summaries u
             LEFT JOIN sync_entries s ON u.key = 'entry:' || s.entry_id ORDER BY 1",
            "SELECT s.uid || m.key || m.kind || m.source || m.text || ifnull(m.owner, '-')
                || ifnull(m.due, '-') || ifnull(m.done_at, '-') || m.hidden || m.updated_at
             FROM meeting_items m JOIN sync_entries s USING (entry_id) ORDER BY 1",
        ]
        .iter()
        .flat_map(|sql| self.list(sql))
        .collect()
    }
}

fn apply_lines(conn: &Connection, id: i64, at: i64, lines: &[&str]) {
    for table in ["speaker_runs", "speaker_segments", "speaker_names"] {
        conn.execute(&format!("DELETE FROM {table} WHERE entry_id = ?1"), [id])
            .unwrap();
    }
    conn.execute(
        "INSERT INTO speaker_runs VALUES (?1, ?2, ?3, 1000)",
        params![id, at, lines.len() as i64],
    )
    .unwrap();
    for (i, line) in lines.iter().enumerate() {
        conn.execute(
            "INSERT INTO speaker_segments VALUES (?1, ?2, ?3, ?4, ?2, ?5)",
            params![id, i as i64, i as i64 * 10, i as i64 * 10 + 5, line],
        )
        .unwrap();
    }
}

fn change_files(folder: &Path, computer: &str) -> usize {
    fs::read_dir(folder.join(computer).join("changes")).map_or(0, |d| d.count())
}

#[test]
fn conversations_cross_whole_and_nothing_echoes() {
    let folder = tempfile::tempdir().unwrap();
    let f = folder.path();
    let (mut a, mut b) = (Mac::new("a"), Mac::new("b"));
    // The same local id on both computers, for different conversations.
    a.say(1, 1000, "reunião do contrato");
    a.separate(1, 1001, &["oi", "olá"]);
    a.run(
        "INSERT INTO speaker_names VALUES (1, 0, 'Ana', 0);
         INSERT INTO speaker_embeddings VALUES (1, 0, x'0000803f');
         INSERT INTO voices VALUES ('Ana/Bia', x'0000803f', 2, 5);
         INSERT INTO tags VALUES (3, 'Ação/Média', 2);
         INSERT INTO entry_tags VALUES (1, 3);
         INSERT INTO summaries VALUES ('entry:1', 0, 1, '{\"s\":1}', 'h', 9, 'x', NULL),
                                      ('week:2026-12-21', 0, 1, '{\"s\":2}', 'h', 9, 'x', NULL);
         INSERT INTO meeting_items VALUES
            (1, 'k1', 'task', 'Enviar', 'Enviar já', 'Ana', '2026-12-25', 7, 0, 1800000000001),
            (1, 'k2', 'decision', 'Azul', 'Azul', NULL, NULL, NULL, 1, 5);",
    );
    b.say(1, 2000, "outra conversa");
    a.round(f, 1);
    b.round(f, 2);
    a.round(f, 3);
    assert_eq!(a.texts(), ["outra conversa", "reunião do contrato"]);
    assert_eq!(a.view(), b.view());
    // Received ones never take an id of Handy's history.
    assert_eq!(
        b.list("SELECT text FROM dashboard_events WHERE entry_id < 0")
            .len(),
        1
    );

    let files = (change_files(f, "a"), change_files(f, "b"));
    for i in 4..8 {
        assert_eq!(b.round(f, i).applied, Applied::default());
        assert_eq!(a.round(f, i).applied, Applied::default());
    }
    assert_eq!((change_files(f, "a"), change_files(f, "b")), files);
}

#[test]
fn a_computer_with_imported_data_does_not_double_it() {
    let folder = tempfile::tempdir().unwrap();
    let f = folder.path();
    let mut a = Mac::new("a");
    a.say(1, 1000, "primeira");
    // Two alike in the same second stay two.
    a.say(2, 1001, "ok");
    a.say(3, 1001, "ok");
    let mut b = a.copy_to("b");
    a.say(4, 3000, "só no a");
    b.say(4, 3000, "só no b");
    // Edited on one of them before syncing: neither name is lost.
    a.separate(1, 1001, &["um", "dois"]);
    a.run("INSERT INTO speaker_names VALUES (1, 0, 'Ana', 0)");
    for i in 1..4 {
        a.round(f, i * 2);
        b.round(f, i * 2 + 1);
    }
    assert_eq!(a.texts(), ["ok", "ok", "primeira", "só no a", "só no b"]);
    assert_eq!(a.view(), b.view());
}

#[test]
fn changes_made_apart_are_both_kept() {
    let folder = tempfile::tempdir().unwrap();
    let f = folder.path();
    let (mut a, mut b) = (Mac::new("a"), Mac::new("b"));
    a.say(1, 1000, "conversa");
    a.separate(1, 1001, &["oi", "olá"]);
    a.run("INSERT INTO tags VALUES (1, 'Cliente', 0); INSERT INTO entry_tags VALUES (1, 1);");
    a.round(f, 1);
    b.round(f, 2);
    // Offline, each names a voice and tags it.
    a.run(
        "INSERT INTO speaker_names VALUES (1, 0, 'Ana', 0);
         INSERT INTO tags VALUES (2, 'Do A', 1); INSERT INTO entry_tags VALUES (1, 2);
         DELETE FROM entry_tags WHERE tag_id = 1; DELETE FROM tags WHERE id = 1;",
    );
    b.run(
        "INSERT INTO speaker_names VALUES (-1, 1, 'Bruno', 0);
         INSERT INTO tags VALUES (7, 'Do B', 1); INSERT INTO entry_tags VALUES (-1, 7);",
    );
    b.round(f, 10);
    a.round(f, 11);
    b.round(f, 12);
    a.round(f, 13);
    assert_eq!(
        a.list("SELECT name FROM speaker_names ORDER BY name"),
        ["Ana", "Bruno"]
    );
    assert_eq!(
        b.list("SELECT name FROM tags ORDER BY name"),
        ["Do A", "Do B"]
    );
    assert_eq!(a.view(), b.view());

    // The last of two names for one voice wins on both.
    a.run("UPDATE speaker_names SET name = 'Ana Maria' WHERE speaker = 0");
    b.run("UPDATE speaker_names SET name = 'Aninha' WHERE speaker = 0");
    a.round(f, 20);
    b.round(f, 21);
    a.round(f, 22);
    b.round(f, 23);
    assert_eq!(a.view(), b.view());

    // Separating again drops the old names and keeps the new ones.
    b.separate(-1, 5000, &["oi", "olá", "e aí"]);
    b.run("INSERT INTO speaker_names VALUES (-1, 2, 'Caio', 1)");
    b.round(f, 30);
    a.round(f, 31);
    b.round(f, 32);
    assert_eq!(a.list("SELECT name FROM speaker_names"), ["Caio"]);
    assert_eq!(a.view(), b.view());
}

#[test]
fn a_deletion_reaches_everyone_and_its_text_leaves_the_folder() {
    let folder = tempfile::tempdir().unwrap();
    let f = folder.path();
    let (mut a, mut b) = (Mac::new("a"), Mac::new("b"));
    a.say(1, 1000, "segredo");
    a.say(2, 1001, "fica");
    a.separate(1, 1002, &["segredo"]);
    a.round(f, 1);
    b.round(f, 2);
    // Meanwhile the other computer still works on it.
    b.run("INSERT INTO speaker_names VALUES (-1, 0, 'Ana', 0)");
    b.run("INSERT INTO speaker_names VALUES (-2, 0, 'Ana', 0)");
    b.run("INSERT INTO meeting_items VALUES (-1, 'k', 'task', 'segredo', 'segredo', NULL, NULL, 1, 0, 5)");
    dashboard::forget_text(&a.conn, 1).unwrap();
    a.round(f, 3);
    let applied = b.round(f, 4).applied;
    assert_eq!(applied.deleted.len(), 1);
    a.round(f, 5);
    b.round(f, 6);
    assert_eq!(a.texts(), ["fica"]);
    assert_eq!(b.texts(), ["fica"]);
    assert_eq!(b.list("SELECT text FROM speaker_segments"), [""; 0]);
    assert_eq!(b.list("SELECT text FROM meeting_items"), [""; 0]);
    assert_eq!(a.list("SELECT text FROM meeting_items"), [""; 0]);
    // Its numbers stay, as they do without sync.
    assert_eq!(b.list("SELECT kind FROM dashboard_events").len(), 2);

    let day = OBSOLETE_MS + 10;
    a.round(f, day);
    b.round(f, day + 1);
    for computer in ["a", "b"] {
        for file in fs::read_dir(f.join(computer).join("changes"))
            .into_iter()
            .flatten()
        {
            let text = fs::read_to_string(file.unwrap().path()).unwrap();
            assert!(!text.contains("segredo"), "{computer}");
        }
    }
    // A computer that starts now still gets the rest.
    let mut c = Mac::new("c");
    c.round(f, day + 2);
    assert_eq!(c.texts(), ["fica"]);
}

#[test]
fn a_lost_or_older_database_deletes_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let f = folder.path();
    let (mut a, mut b) = (Mac::new("a"), Mac::new("b"));
    a.say(1, 1000, "antiga");
    a.round(f, 1);
    let older = a.copy_to("a");
    a.say(2, 2000, "nova");
    a.separate(1, 2001, &["antiga"]);
    a.round(f, 2);
    b.round(f, 3);
    let whole = b.view();

    // Handy's data is gone, or an old backup was put back.
    for mut again in [Mac::new("a"), older] {
        again.round(f, 10);
        again.round(f, 11);
        b.round(f, 12);
        assert_eq!(again.view(), whole);
        assert_eq!(b.view(), whole);
    }

    // Text missing on one side, but not deleted by the user, comes back.
    a.run("UPDATE dashboard_events SET text = NULL WHERE entry_id = 2");
    let mut fresh = Mac::new("d");
    fresh.say(9, 2000, "nova");
    a.round(f, 20);
    b.round(f, 21);
    assert_eq!(b.texts(), ["antiga", "nova"]);
}

#[test]
fn an_emptied_or_new_folder_is_filled_again() {
    let (one, two) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (mut a, mut b) = (Mac::new("a"), Mac::new("b"));
    a.say(1, 1000, "do a");
    b.say(1, 2000, "do b");
    a.round(one.path(), 1);
    b.round(one.path(), 2);
    a.round(one.path(), 3);
    fs::remove_dir_all(one.path().join("a")).unwrap();
    fs::remove_dir_all(one.path().join("b")).unwrap();
    a.round(one.path(), 4);
    let mut c = Mac::new("c");
    c.round(one.path(), 5);
    assert_eq!(c.texts(), ["do a", "do b"]);

    a.round(two.path(), 6);
    let mut d = Mac::new("d");
    d.round(two.path(), 7);
    assert_eq!(d.texts(), ["do a", "do b"]);
}

#[test]
fn files_late_twice_or_cut_short_do_no_harm() {
    let (folder, late) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let f = folder.path();
    let (mut a, mut b) = (Mac::new("a"), Mac::new("b"));
    a.say(1, 1000, "conversa");
    a.run("INSERT INTO tags VALUES (1, 'X', 0); INSERT INTO entry_tags VALUES (1, 1);");
    a.round(f, 1);
    a.separate(1, 1001, &["conversa"]);
    a.round(f, 2);
    a.run("INSERT INTO speaker_names VALUES (1, 0, 'Ana', 0)");
    a.round(f, 3);
    // The files arrive last first.
    let changes = f.join("a/changes");
    let mut files: Vec<_> = fs::read_dir(&changes)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    assert_eq!(files.len(), 3);
    for file in &files {
        fs::rename(file, late.path().join(file.file_name().unwrap())).unwrap();
    }
    for (i, file) in files.iter().enumerate().rev() {
        let held = late.path().join(file.file_name().unwrap());
        // Half of it first.
        let bytes = fs::read(&held).unwrap();
        fs::write(file, &bytes[..bytes.len() - 5]).unwrap();
        let r = b.round(f, 10 + i as i64);
        assert_eq!(r.problem.as_deref(), Some("unreadable_file"));
        fs::write(file, &bytes).unwrap();
        assert_eq!(b.round(f, 20 + i as i64).problem, None);
    }
    b.run("DELETE FROM sync_files");
    b.round(f, 30);
    a.round(f, 31);
    b.round(f, 32);
    assert_eq!(b.view(), a.view());
    assert_eq!(b.list("SELECT name FROM speaker_names"), ["Ana"]);

    // One that is still only in iCloud is waited for.
    fs::write(changes.join(".0000000000009-x.jsonl.icloud"), "").unwrap();
    assert_eq!(b.round(f, 40).waiting, 1);
}

#[test]
fn receive_only_sends_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let f = folder.path();
    let (mut work, mut home) = (Mac::new("work"), Mac::new("home"));
    work.receive_only = true;
    work.say(1, 1000, "da empresa");
    home.say(1, 2000, "de casa");
    home.round(f, 1);
    work.round(f, 2);
    home.round(f, 3);
    assert_eq!(work.texts(), ["da empresa", "de casa"]);
    assert_eq!(home.texts(), ["de casa"]);
    assert!(!f.join("work").exists());
    // Until it's allowed to.
    work.receive_only = false;
    work.round(f, 4);
    home.round(f, 5);
    assert_eq!(home.texts(), ["da empresa", "de casa"]);
}

#[test]
fn many_files_become_one() {
    let folder = tempfile::tempdir().unwrap();
    let f = folder.path();
    let mut a = Mac::new("a");
    for i in 0..=MAX_FILES as i64 {
        a.say(i + 1, 1000 + i, &format!("conversa {i}"));
        a.round(f, i);
    }
    assert_eq!(change_files(f, "a"), MAX_FILES + 2);
    a.round(f, OBSOLETE_MS + 1000);
    assert_eq!(change_files(f, "a"), 1);
    let mut b = Mac::new("b");
    b.round(f, OBSOLETE_MS + 1001);
    assert_eq!(b.view(), a.view());
}

#[test]
fn words_and_prompts_are_added_but_never_changed_or_removed() {
    let folder = tempfile::tempdir().unwrap();
    let f = folder.path();
    let (mut a, mut b) = (Mac::new("a"), Mac::new("b"));
    let prompt = |text: &str| LLMPrompt {
        id: "p".into(),
        name: "Ata".into(),
        prompt: text.into(),
    };
    a.shared.words = vec!["Handy".into(), "a/b".into()];
    a.shared.prompts = vec![prompt("do a")];
    b.shared.prompts = vec![prompt("do b")];
    a.round(f, 1);
    let applied = b.round(f, 2).applied;
    assert_eq!(applied.words, ["Handy", "a/b"]);
    assert!(applied.prompts.is_empty(), "b's own prompt stays");
    b.shared.words = applied.words;
    a.shared.words.clear();
    a.shared.prompts = vec![prompt("mudou")];
    for i in 3..6 {
        assert_eq!(a.round(f, i).applied, Applied::default());
        assert_eq!(b.round(f, i).applied, Applied::default());
    }
}

#[test]
fn recordings_cross_and_go_with_their_conversation() {
    let folder = tempfile::tempdir().unwrap();
    let f = folder.path();
    let (mut a, mut b) = (Mac::new("a"), Mac::new("b"));
    a.say(1, 1000, "com áudio");
    a.run("UPDATE dashboard_events SET file_name = 'x.wav'");
    fs::write(a.dir.path().join("recordings/x.wav"), "som").unwrap();
    let audio = |m: &Mac, copy: bool, send: bool| {
        let dir = m.dir.path().join("recordings");
        folder::sync_audio(&m.conn, f, m.name, &dir, (copy, send)).unwrap()
    };
    a.round(f, 1);
    b.round(f, 2);
    audio(&a, false, true);
    assert!(!f.join("a/audio").exists(), "off");
    audio(&a, true, true);
    assert!(audio(&b, true, true));
    assert!(!audio(&b, true, true));
    let name = b.list("SELECT file_name FROM dashboard_events").remove(0);
    let copy = b.dir.path().join("recordings").join(name);
    assert_eq!(fs::read_to_string(&copy).unwrap(), "som");
    assert!(!f.join("b/audio").exists(), "not sent back");
    b.round(f, 3);
    assert_eq!(a.round(f, 4).applied, Applied::default());

    dashboard::forget_text(&a.conn, 1).unwrap();
    a.round(f, 5);
    audio(&a, true, true);
    assert_eq!(fs::read_dir(f.join("a/audio")).unwrap().count(), 0);
}
