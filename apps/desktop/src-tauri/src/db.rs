//! SQLite access. Only Rust touches the database (Law 04).
//! Migrations are embedded and applied by `PRAGMA user_version`.

use std::path::Path;

use rusqlite::Connection;

use crate::error::{AppError, AppResult};

/// Ordered migrations; index + 1 = schema version. Never edit an integrated entry.
pub const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/001_init.sql"),
    include_str!("../migrations/002_ultrastar_source.sql"),
    include_str!("../migrations/003_reference_voice_level.sql"),
    include_str!("../migrations/004_youtube_queue.sql"),
    include_str!("../migrations/005_lyrics.sql"),
    include_str!("../migrations/006_guide_vocal.sql"),
];

pub fn open(path: &Path) -> AppResult<Connection> {
    open_with(path, MIGRATIONS)
}

fn open_with(path: &Path, migrations: &[&str]) -> AppResult<Connection> {
    let mut conn = Connection::open(path).map_err(|e| open_failed(path, e))?;
    conn.pragma_update(None, "journal_mode", "WAL")
        .map_err(|e| open_failed(path, e))?;
    // A file that is not a database or was cut midway fails here, before anything is written.
    // ponytail: a full quick_check per start; fine for this app's few MB, `quick_check(N)`
    // limits or a periodic check if the database ever grows large.
    let check: String = conn
        .query_row("PRAGMA quick_check(1)", [], |r| r.get(0))
        .map_err(|e| open_failed(path, e))?;
    if check != "ok" {
        log::error!("database {} failed quick_check: {check}", path.display());
        return Err(damaged(path));
    }
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    // Table rebuilds (SQLite's ALTER procedure) need FKs off; the pragma is a no-op inside a
    // transaction, so it is set around the migrations and each one runs foreign_key_check.
    conn.pragma_update(None, "foreign_keys", false)?;
    let migrated = migrate(&mut conn, path, migrations);
    conn.pragma_update(None, "foreign_keys", true)?;
    migrated.map_err(|e| {
        log::error!("migration failed for {}: {e}", path.display());
        e
    })?;
    Ok(conn)
}

fn migrate(conn: &mut Connection, path: &Path, migrations: &[&str]) -> AppResult<()> {
    let current = conn.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))? as usize;
    let target = migrations.len();
    if current > target {
        return Err(AppError::new(
            "db_too_new",
            format!(
                "O banco em {} foi criado por uma versão mais nova do Master Of Notes. Atualize o aplicativo.",
                path.display()
            ),
        ));
    }
    if current == target {
        return Ok(());
    }
    if current > 0 {
        // Existing data: back it up before touching the schema (Law 14).
        // VACUUM INTO copies a consistent snapshot, including pages still in the WAL.
        let backup = backup_path(path, current);
        if backup.exists() {
            std::fs::remove_file(&backup)?; // stale backup of the same version
        }
        conn.execute("VACUUM INTO ?1", [backup.to_string_lossy()])?;
        log::info!("database backup written to {}", backup.display());
    }
    for (i, sql) in migrations.iter().enumerate().skip(current) {
        let version = i + 1;
        let tx = conn.transaction()?;
        tx.execute_batch(sql)
            .map_err(|e| migration_failed(path, current, version, e))?;
        // Any dangling reference → the transaction rolls back on drop, data untouched.
        let violations: i64 =
            tx.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
                r.get(0)
            })?;
        if violations > 0 {
            return Err(AppError::new(
                "db_migration_failed",
                format!(
                    "A atualização dos dados do app (versão {version}) encontrou {violations} registro(s) inconsistente(s) e foi desfeita. Nada foi alterado. Volte para a versão anterior do app."
                ),
            ));
        }
        tx.pragma_update(None, "user_version", version as i64)?;
        tx.commit()?;
        log::info!("database migrated to v{version}");
    }
    Ok(())
}

fn backup_path(path: &Path, version: usize) -> std::path::PathBuf {
    path.with_file_name(format!(
        "{}.bak-v{version}",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("masterofnotes.db")
    ))
}

/// The newest `<db>.bak-vN` next to the database, if any.
fn latest_backup(path: &Path) -> Option<std::path::PathBuf> {
    (1..=MIGRATIONS.len())
        .rev()
        .map(|v| backup_path(path, v))
        .find(|b| b.is_file())
}

fn damaged(path: &Path) -> AppError {
    let mut message = format!(
        "O arquivo de dados do app está danificado: {}. Nada foi apagado.",
        path.display()
    );
    if let Some(b) = latest_backup(path) {
        message += &format!(
            " Para recuperar, feche o app, mova o arquivo danificado para outra pasta (mova junto os arquivos -wal e -shm, se houver) e renomeie a cópia {} para {}. A cópia é de antes da última atualização do app.",
            b.display(),
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("masterofnotes.db")
        );
    }
    message += " Para começar do zero, feche o app e mova esse arquivo para outra pasta.";
    AppError::new("db_corrupt", message)
}

/// A migration statement failed: its transaction rolled back, earlier versions stay.
fn migration_failed(path: &Path, from: usize, version: usize, e: rusqlite::Error) -> AppError {
    if e.sqlite_error_code() == Some(rusqlite::ErrorCode::DiskFull) {
        return e.into();
    }
    log::error!("migration to v{version} failed: {e}");
    let copy = if from > 0 {
        format!(
            " Uma cópia dos dados de antes da atualização está em {}.",
            backup_path(path, from).display()
        )
    } else {
        String::new()
    };
    AppError::new(
        "db_migration_failed",
        format!(
            "A atualização dos dados do app (versão {version}) falhou e foi desfeita.{copy} Volte para a versão anterior do app e veja Solução de problemas no guia."
        ),
    )
}

fn open_failed(path: &Path, e: rusqlite::Error) -> AppError {
    log::error!("cannot open database {}: {e}", path.display());
    if matches!(
        e.sqlite_error_code(),
        Some(rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt)
    ) {
        return damaged(path);
    }
    AppError::new(
        "db_open_failed",
        format!(
            "Não foi possível abrir o banco de dados em {}. Nenhum dado foi apagado.",
            path.display()
        ),
    )
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(conn: &Connection) -> usize {
        conn.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap() as usize
    }

    #[test]
    fn migrates_fresh() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("masterofnotes.db");
        let conn = open(&path).unwrap();
        assert_eq!(version(&conn), MIGRATIONS.len());
        let fk: i64 = conn
            .pragma_query_value(None, "foreign_keys", |r| r.get(0))
            .unwrap();
        assert_eq!(fk, 1);
        let mode: String = conn
            .pragma_query_value(None, "journal_mode", |r| r.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
        for table in [
            "settings",
            "songs",
            "melody_references",
            "participants",
            "game_sessions",
            "rounds",
            "performances",
        ] {
            let n: i64 = conn
                .query_row(
                    "SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?1",
                    [table],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 1, "missing table {table}");
        }
        // Fresh database: nothing to back up.
        assert!(!dir.path().join("masterofnotes.db.bak-v0").exists());
    }

    #[test]
    fn reopen_preserves_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("masterofnotes.db");
        {
            let conn = open(&path).unwrap();
            conn.execute(
                "INSERT INTO participants (name, created_ms) VALUES ('Ana', 1)",
                [],
            )
            .unwrap();
        }
        let conn = open(&path).unwrap();
        let name: String = conn
            .query_row("SELECT name FROM participants", [], |r| r.get(0))
            .unwrap();
        assert_eq!(name, "Ana");
        assert_eq!(version(&conn), MIGRATIONS.len());
    }

    #[test]
    fn backup_before_migration() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("masterofnotes.db");
        {
            let conn = open_with(&path, &MIGRATIONS[..1]).unwrap();
            conn.execute(
                "INSERT INTO participants (name, created_ms) VALUES ('Ana', 1)",
                [],
            )
            .unwrap();
        }
        let next = [
            MIGRATIONS[0],
            "CREATE TABLE extra (id INTEGER PRIMARY KEY);",
        ];
        let conn = open_with(&path, &next).unwrap();
        assert_eq!(version(&conn), 2);
        let n: i64 = conn
            .query_row("SELECT count(*) FROM participants", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1, "data kept after migration");

        let backup = dir.path().join("masterofnotes.db.bak-v1");
        let bak = Connection::open(&backup).unwrap();
        assert_eq!(version(&bak), 1);
        let name: String = bak
            .query_row("SELECT name FROM participants", [], |r| r.get(0))
            .unwrap();
        assert_eq!(name, "Ana");
    }

    /// Every row of every user table, as text (order by rowid/primary key).
    fn dump(conn: &Connection) -> Vec<String> {
        let tables: Vec<String> = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        let mut out = Vec::new();
        for t in tables {
            let mut stmt = conn
                .prepare(&format!("SELECT * FROM {t} ORDER BY 1"))
                .unwrap();
            let n = stmt.column_count();
            let rows = stmt
                .query_map([], |r| {
                    (0..n)
                        .map(|i| r.get::<_, rusqlite::types::Value>(i))
                        .collect::<Result<Vec<_>, _>>()
                })
                .unwrap();
            for row in rows {
                out.push(format!("{t}: {:?}", row.unwrap()));
            }
        }
        out
    }

    /// A database exactly as 0.1.3 left it (schema v1) with real-looking data.
    fn v013_database(path: &Path) {
        let conn = open_with(path, &MIGRATIONS[..1]).unwrap();
        conn.execute_batch(
            r#"
            INSERT INTO settings VALUES ('videoVolume', '0.8'), ('leakCheck', '{"deviceId":null,"videoVolume":0.8,"passed":true,"atMs":5}');
            INSERT INTO songs (id, path, file_name, title, artist, extension, size_bytes, modified_ms, duration_ms, playable, available, added_ms, updated_ms) VALUES
              ('a1', 'C:/v/a.mp4', 'a.mp4', 'Canção A', 'Banda', 'mp4', 100, 1, 200000, 'yes', 1, 1, 2),
              ('b2', 'C:/v/b.mkv', 'b.mkv', 'b', NULL, 'mkv', 200, 1, NULL, 'unknown', 0, 1, 1);
            INSERT INTO melody_references (id, song_id, source, format_version, revision, status, offset_ms, notes_json, active, created_ms, updated_ms) VALUES
              (1, 'a1', 'midi', 1, 1, 'validated', 0, '{"format":"mon-melody","version":1,"notes":[{"startMs":0,"durMs":500,"midi":60}]}', 0, 10, 11),
              (2, 'a1', 'json', 1, 3, 'validated', 120, '{"format":"mon-melody","version":1,"notes":[{"startMs":100,"durMs":400,"midi":62,"lyric":"lá"}]}', 1, 20, 25),
              (5, 'b2', 'extracted', 1, 1, 'experimental', -40, '{"format":"mon-melody","version":1,"notes":[{"startMs":0,"durMs":300,"midi":64}]}', 1, 30, 30);
            INSERT INTO participants VALUES (1, 'Ana', 1), (2, 'Bia', 2);
            INSERT INTO game_sessions VALUES (1, 'party', 'Festa', 'completed', '{"minRounds":2,"seed":42}', 100, 200);
            INSERT INTO rounds VALUES (1, 1, 0, 'a1', 1, 'completed'), (2, 1, 1, 'a1', 2, 'skipped');
            INSERT INTO performances (id, round_id, song_id, participant_id, reference_id, reference_revision, algorithm_version, difficulty, competitive, score, metrics_json, capture_json, created_ms) VALUES
              (1, NULL, 'a1', NULL, 1, 1, 1, 'normal', 1, 71.5, '{}', '{}', 50),
              (2, 1, 'a1', 1, 2, 3, 1, 'normal', 1, 88.25, '{}', '{}', 150),
              (3, NULL, 'b2', 2, 5, 1, 1, 'hard', 0, 40.0, '{}', '{}', 160);
            "#,
        )
        .unwrap();
    }

    #[test]
    fn migration_002_keeps_013_data_and_accepts_ultrastar() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("masterofnotes.db");
        v013_database(&path);
        let before = dump(&Connection::open(&path).unwrap());
        assert_eq!(before.len(), 15, "fixture rows");

        let conn = open_with(&path, &MIGRATIONS[..2]).unwrap();
        assert_eq!(version(&conn), 2);
        assert_eq!(
            dump(&conn),
            before,
            "every row of every table preserved, ids included"
        );
        let fk_errors: i64 = conn
            .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(fk_errors, 0);
        let fk_on: i64 = conn
            .pragma_query_value(None, "foreign_keys", |r| r.get(0))
            .unwrap();
        assert_eq!(fk_on, 1, "FKs back on after migrating");

        // Backup of the 0.1.3 database, identical data.
        let bak = Connection::open(dir.path().join("masterofnotes.db.bak-v1")).unwrap();
        assert_eq!(version(&bak), 1);
        assert_eq!(dump(&bak), before);

        // New schema: 'ultrastar' accepted, the rest of the CHECK, the partial unique index
        // and the FKs from/to melody_references still enforced.
        let insert = |source: &str, active: i64| {
            conn.execute(
                "INSERT INTO melody_references (song_id, source, format_version, status, notes_json, active, created_ms, updated_ms)
                 VALUES ('b2', ?1, 1, 'experimental', '{}', ?2, 1, 1)",
                (source, active),
            )
        };
        assert!(insert("bogus", 0).is_err(), "CHECK kept");
        assert!(insert("ultrastar", 1).is_err(), "one_active_reference kept");
        insert("ultrastar", 0).unwrap();
        assert!(
            conn.execute(
                "INSERT INTO melody_references (song_id, source, format_version, status, notes_json, created_ms, updated_ms)
                 VALUES ('zz', 'json', 1, 'experimental', '{}', 1, 1)",
                [],
            )
            .is_err(),
            "FK to songs kept"
        );
        assert!(
            conn.execute(
                "INSERT INTO performances (song_id, reference_id, algorithm_version, difficulty, competitive, score, metrics_json, capture_json, created_ms)
                 VALUES ('a1', 999, 1, 'normal', 0, 1, '{}', '{}', 1)",
                [],
            )
            .is_err(),
            "FK from performances to the rebuilt table kept"
        );
        let schema: String = conn
            .query_row(
                "SELECT sql FROM sqlite_master WHERE name = 'performances'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(schema.contains("REFERENCES melody_references(id)"));

        // Reopening a v2 database: no new backup, nothing changes.
        drop((conn, bak));
        std::fs::remove_file(dir.path().join("masterofnotes.db.bak-v1")).unwrap();
        let conn = open_with(&path, &MIGRATIONS[..2]).unwrap();
        assert_eq!(version(&conn), 2);
        assert!(!dir.path().join("masterofnotes.db.bak-v2").exists());
    }

    #[test]
    fn migration_003_adds_a_null_voice_level_and_keeps_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("masterofnotes.db");
        v013_database(&path);
        drop(open_with(&path, &MIGRATIONS[..2]).unwrap());
        let before = dump(&Connection::open(&path).unwrap());

        let conn = open_with(&path, &MIGRATIONS[..3]).unwrap();
        assert_eq!(version(&conn), 3);
        // Same rows; references gain one trailing NULL column.
        let expected: Vec<String> = before
            .iter()
            .map(|l| match l.strip_prefix("melody_references: ") {
                Some(row) => format!("melody_references: {}, Null]", &row[..row.len() - 1]),
                None => l.clone(),
            })
            .collect();
        assert_eq!(dump(&conn), expected);
        let bak = Connection::open(dir.path().join("masterofnotes.db.bak-v2")).unwrap();
        assert_eq!((version(&bak), dump(&bak)), (2, before));

        // 0.1.3 → 0.1.7 in one open: one backup (v1), then 002 and 003.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("masterofnotes.db");
        v013_database(&path);
        let conn = open_with(&path, &MIGRATIONS[..3]).unwrap();
        assert_eq!((version(&conn), dump(&conn)), (3, expected));
        assert!(dir.path().join("masterofnotes.db.bak-v1").exists());
        assert!(!dir.path().join("masterofnotes.db.bak-v2").exists());
    }

    #[test]
    fn migration_005_keeps_020_data_and_adds_lyrics() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("masterofnotes.db");
        v013_database(&path);
        drop(open_with(&path, &MIGRATIONS[..4]).unwrap());
        let before = dump(&Connection::open(&path).unwrap());

        let conn = open_with(&path, &MIGRATIONS[..5]).unwrap();
        assert_eq!(version(&conn), 5);
        // Same rows; performances gain lyrics_mode 'off' + three NULLs (pitch-only history).
        let expected: Vec<String> = before
            .iter()
            .map(|l| match l.strip_prefix("performances: ") {
                Some(row) => format!(
                    "performances: {}, Text(\"off\"), Null, Null, Null]",
                    &row[..row.len() - 1]
                ),
                None => l.clone(),
            })
            .collect();
        assert_eq!(dump(&conn), expected);
        let bak = Connection::open(dir.path().join("masterofnotes.db.bak-v4")).unwrap();
        assert_eq!((version(&bak), dump(&bak)), (4, before));

        let lyrics = |song: &str, source: &str, active: i64| {
            conn.execute(
                "INSERT INTO song_lyrics (song_id, source, lines_json, status, active, created_ms)
                 VALUES (?1, ?2, '[]', 'experimental', ?3, 1)",
                (song, source, active),
            )
        };
        assert!(lyrics("a1", "bogus", 0).is_err(), "source CHECK");
        assert!(lyrics("zz", "manual", 0).is_err(), "song FK");
        lyrics("a1", "lrclib", 1).unwrap();
        lyrics("a1", "manual", 0).unwrap();
        assert!(
            lyrics("a1", "auto", 1).is_err(),
            "one active lyrics per song"
        );
        assert!(
            conn.execute("UPDATE performances SET lyrics_mode = 'bogus'", [])
                .is_err(),
            "lyrics_mode CHECK"
        );
        conn.execute(
            "UPDATE performances SET lyrics_mode = 'gate', lyrics_id = 1, lyrics_revision = 1, lyrics_algorithm_version = 1",
            [],
        )
        .unwrap();
        let index: String = conn
            .query_row(
                "SELECT sql FROM sqlite_master WHERE name = 'perf_leaderboard'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(index.contains("lyrics_mode"), "{index}");
    }

    #[test]
    fn migration_006_keeps_030_data_and_adds_the_guide_offset() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("masterofnotes.db");
        v013_database(&path);
        // As 0.3.0 left it (schema v5): lyrics and a lyrics-scored performance too.
        let v5 = open_with(&path, &MIGRATIONS[..5]).unwrap();
        v5.execute_batch(
            r#"
            INSERT INTO song_lyrics (song_id, source, language, lines_json, status, active, created_ms)
              VALUES ('a1', 'manual', 'pt', '[{"startMs":0,"endMs":900,"text":"linha"}]', 'validated', 1, 7);
            UPDATE performances SET lyrics_mode = 'gate', lyrics_id = 1, lyrics_revision = 1,
              lyrics_algorithm_version = 1 WHERE id = 2;
            "#,
        )
        .unwrap();
        drop(v5);
        let before = dump(&Connection::open(&path).unwrap());

        let conn = open_with(&path, &MIGRATIONS[..6]).unwrap();
        assert_eq!(version(&conn), 6);
        // Same rows; songs gain guide_offset_ms NULL (no guide vocal yet).
        let expected: Vec<String> = before
            .iter()
            .map(|l| match l.strip_prefix("songs: ") {
                Some(row) => format!("songs: {}, Null]", &row[..row.len() - 1]),
                None => l.clone(),
            })
            .collect();
        assert_eq!(dump(&conn), expected);
        let bak = Connection::open(dir.path().join("masterofnotes.db.bak-v5")).unwrap();
        assert_eq!((version(&bak), dump(&bak)), (5, before));

        // Offsets are video time: 0, negative (clip starts before the song) and back to NULL.
        for v in [Some(0), Some(-1500), Some(2750), None] {
            conn.execute("UPDATE songs SET guide_offset_ms = ?1 WHERE id = 'a1'", [v])
                .unwrap();
            let got: Option<i64> = conn
                .query_row(
                    "SELECT guide_offset_ms FROM songs WHERE id = 'a1'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(got, v);
        }
        drop(conn);
        // Reopening v6: nothing to do, no new backup.
        let conn = open(&path).unwrap();
        assert_eq!(version(&conn), MIGRATIONS.len());
        assert!(!dir.path().join("masterofnotes.db.bak-v6").exists());
    }

    #[test]
    fn migration_004_keeps_017_data_and_adds_the_queue() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("masterofnotes.db");
        v013_database(&path);
        drop(open_with(&path, &MIGRATIONS[..3]).unwrap());
        let before = dump(&Connection::open(&path).unwrap());

        let conn = open_with(&path, &MIGRATIONS[..4]).unwrap();
        assert_eq!(version(&conn), 4);
        // Same rows, ids included; songs gain two trailing NULL columns.
        let expected: Vec<String> = before
            .iter()
            .map(|l| match l.strip_prefix("songs: ") {
                Some(row) => format!("songs: {}, Null, Null]", &row[..row.len() - 1]),
                None => l.clone(),
            })
            .collect();
        assert_eq!(dump(&conn), expected);
        let bak = Connection::open(dir.path().join("masterofnotes.db.bak-v3")).unwrap();
        assert_eq!((version(&bak), dump(&bak)), (3, before));

        // Rebuilt game_sessions: 'queue' accepted, CHECK kept, FK from rounds kept.
        let session = |mode: &str| {
            conn.execute(
                "INSERT INTO game_sessions (mode, status, started_ms) VALUES (?1, 'active', 1)",
                [mode],
            )
        };
        assert!(session("bogus").is_err(), "CHECK kept");
        session("queue").unwrap();
        let queue_session = conn.last_insert_rowid();
        assert!(
            conn.execute(
                "INSERT INTO rounds (session_id, position, song_id, status) VALUES (999, 0, 'a1', 'pending')",
                [],
            )
            .is_err(),
            "FK from rounds to the rebuilt table kept"
        );

        // Jobs and queue items: one job per video, an item needs a song or a job, unique source_url.
        conn.execute(
            "INSERT INTO song_jobs (source_url, title, status, created_ms, updated_ms)
             VALUES ('https://www.youtube.com/watch?v=abcdefghijk', 'X', 'waiting', 1, 1)",
            [],
        )
        .unwrap();
        let job = conn.last_insert_rowid();
        assert!(
            conn.execute(
                "INSERT INTO song_jobs (source_url, title, status, created_ms, updated_ms)
                 VALUES ('https://www.youtube.com/watch?v=abcdefghijk', 'Y', 'waiting', 1, 1)",
                [],
            )
            .is_err()
        );
        let item = |song: Option<&str>, job: Option<i64>| {
            conn.execute(
                "INSERT INTO queue_items (session_id, position, song_id, job_id, singer_name, status, created_ms)
                 VALUES (?1, 0, ?2, ?3, 'Ana', 'queued', 1)",
                (queue_session, song, job),
            )
        };
        assert!(item(None, None).is_err(), "song or job required");
        item(None, Some(job)).unwrap();
        item(Some("a1"), None).unwrap();
        conn.execute("UPDATE songs SET source_url = 'u' WHERE id = 'a1'", [])
            .unwrap();
        assert!(
            conn.execute("UPDATE songs SET source_url = 'u' WHERE id = 'b2'", [])
                .is_err(),
            "one song per video"
        );
    }

    /// T-022-37: a database as each published version left it, with data that version could
    /// write (cumulative: 0.1.3 data, then what each later schema added), upgraded by `open`.
    /// Schema per release: v1 0.1.0–0.1.3, v2 0.1.4–0.1.6, v3 0.1.7, v4 0.2.0, v5 0.3.0,
    /// v6 0.4.0.
    fn upgrade_from(origin: usize) {
        use crate::sessions;
        use scoring_engine::{Difficulty, LyricsMode};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("masterofnotes.db");
        v013_database(&path);
        for version in 2..=origin {
            let conn = open_with(&path, &MIGRATIONS[..version]).unwrap();
            let seed = match version {
                // 0.1.4: an UltraStar import kept as history.
                2 => {
                    r#"INSERT INTO melody_references (id, song_id, source, format_version, revision, status, offset_ms, notes_json, active, created_ms, updated_ms) VALUES
                    (7, 'b2', 'ultrastar', 1, 1, 'experimental', 0, '{"format":"mon-melody","version":1,"notes":[{"startMs":0,"durMs":250,"midi":65,"lyric":"ô"}]}', 0, 26, 26);"#
                }
                // 0.1.7: the voice level of an extracted reference.
                3 => "UPDATE melody_references SET voice_level_db = -14.5 WHERE id = 5;",
                // 0.2.0: a YouTube song, a job and the queue of a night.
                4 => {
                    r#"UPDATE songs SET source_url = 'https://www.youtube.com/watch?v=AAAAAAAAAAA' WHERE id = 'a1';
                    INSERT INTO song_jobs (id, source_url, title, status, song_id, created_ms, updated_ms) VALUES
                      (1, 'https://www.youtube.com/watch?v=BBBBBBBBBBB', 'Vídeo sintético', 'ready', 'a1', 300, 301);
                    INSERT INTO game_sessions VALUES (2, 'queue', 'Fila', 'active', '{}', 300, NULL);
                    INSERT INTO queue_items (id, session_id, position, song_id, job_id, singer_name, participant_id, round_id, status, created_ms) VALUES
                      (1, 2, 0, 'a1', NULL, 'Ana', 1, NULL, 'queued', 310),
                      (2, 2, 1, NULL, 1, 'Bia', NULL, NULL, 'queued', 320);"#
                }
                // 0.3.0: lyrics and a lyrics-scored performance (old algorithm).
                5 => {
                    r#"INSERT INTO song_lyrics (id, song_id, source, language, lines_json, status, revision, active, offset_confidence, source_ref, created_ms) VALUES
                      (1, 'a1', 'lrclib', 'pt', '[{"startMs":0,"endMs":1000,"text":"Linha sintética"}]', 'validated', 2, 1, 0.9, '123', 400);
                    INSERT INTO performances (id, round_id, song_id, participant_id, reference_id, reference_revision, algorithm_version, difficulty, competitive, score, metrics_json, capture_json, created_ms, lyrics_mode, lyrics_id, lyrics_revision, lyrics_algorithm_version) VALUES
                      (4, NULL, 'a1', 1, 2, 3, 5, 'normal', 1, 77.0, '{}', '{}', 410, 'gate', 1, 2, 1);"#
                }
                // 0.4.0: a guide vocal saved with an offset.
                6 => "UPDATE songs SET guide_offset_ms = -250 WHERE id = 'a1';",
                _ => unreachable!(),
            };
            conn.execute_batch(seed).unwrap();
        }
        let before = dump(&Connection::open(&path).unwrap());
        let ids = |c: &Connection| -> Vec<String> {
            // "table: [first column" of every row: ids survive, whatever columns were added.
            dump(c)
                .into_iter()
                .map(|l| l.split(',').next().unwrap_or_default().to_owned())
                .collect()
        };
        let before_ids = ids(&Connection::open(&path).unwrap());

        let conn = open(&path).unwrap();
        assert_eq!(version(&conn), MIGRATIONS.len());
        let after_ids = ids(&conn);
        for id in &before_ids {
            assert!(after_ids.contains(id), "v{origin}: row lost: {id}");
        }
        let bak = dir.path().join(format!("masterofnotes.db.bak-v{origin}"));
        if origin < MIGRATIONS.len() {
            let bak = Connection::open(bak).unwrap();
            assert_eq!(
                (version(&bak), dump(&bak)),
                (origin, before),
                "v{origin}: backup"
            );
        } else {
            assert!(!bak.exists(), "no backup without a migration");
        }

        // Read back through the app's own code.
        // b2's file is gone (available 0): kept, out of the library list.
        let songs = crate::library::list_songs(&conn).unwrap();
        assert_eq!(
            songs.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
            ["a1"]
        );
        assert!(!crate::library::get_song(&conn, "b2").unwrap().available);
        let a1 = crate::library::get_song(&conn, "a1").unwrap();
        assert_eq!(
            (a1.title.as_str(), a1.artist.as_deref()),
            ("Canção A", Some("Banda"))
        );
        assert_eq!(a1.source_url.is_some(), origin >= 4);
        assert_eq!(a1.guide_offset_ms, (origin >= 6).then_some(-250));
        let r = crate::reference::active(&conn, "a1").unwrap().unwrap();
        assert_eq!(
            (r.id, r.revision, r.offset_ms, r.status.as_str()),
            (2, 3, 120, "validated")
        );
        assert_eq!(r.notes[0].lyric.as_deref(), Some("lá"));
        let b2 = crate::reference::active(&conn, "b2").unwrap().unwrap();
        assert_eq!(b2.voice_level_db, (origin >= 3).then_some(-14.5));
        let history: i64 = conn
            .query_row("SELECT count(*) FROM melody_references", [], |r| r.get(0))
            .unwrap();
        assert_eq!(
            history,
            if origin >= 2 { 4 } else { 3 },
            "reference history kept"
        );
        assert_eq!(crate::settings::load(&conn).unwrap().video_volume, 0.8);

        // History keeps every old run, marked as an older version; none of them ranks.
        let runs = sessions::list_performances(
            &conn,
            &sessions::ListPerformances {
                song_id: None,
                participant_id: None,
                limit: 50,
            },
        )
        .unwrap();
        assert_eq!(runs.len(), if origin >= 5 { 4 } else { 3 });
        assert!(
            runs.iter().all(|p| !p.is_current_key),
            "old runs are an older version"
        );
        assert!(
            sessions::leaderboard(&conn, "a1", Difficulty::Normal, LyricsMode::Off)
                .unwrap()
                .is_empty()
        );
        // A run of today's algorithm on the same reference ranks alone.
        conn.execute(
            "INSERT INTO performances (song_id, participant_id, reference_id, reference_revision, algorithm_version, difficulty, competitive, score, metrics_json, capture_json, created_ms)
             VALUES ('a1', 1, 2, 3, ?1, 'normal', 1, 66.0, '{}', '{}', 999)",
            [scoring_engine::ALGORITHM_VERSION],
        )
        .unwrap();
        let board =
            sessions::leaderboard(&conn, "a1", Difficulty::Normal, LyricsMode::Off).unwrap();
        assert_eq!(
            board.iter().map(|r| r.score).collect::<Vec<_>>(),
            vec![66.0]
        );

        if origin >= 4 {
            assert_eq!(crate::jobs::list_jobs(&conn).unwrap().len(), 1);
            assert_eq!(crate::queue::queue_state(&conn).unwrap().items.len(), 2);
        }
        if origin >= 5 {
            let l = crate::lyrics::active(&conn, "a1").unwrap().unwrap();
            assert_eq!(
                (l.revision, l.status),
                (2, crate::lyrics::LyricsStatus::Validated)
            );
        }
    }

    #[test]
    fn upgrades_from_0_1_0() {
        upgrade_from(1);
    }

    #[test]
    fn upgrades_from_0_1_4() {
        upgrade_from(2);
    }

    #[test]
    fn upgrades_from_0_1_7() {
        upgrade_from(3);
    }

    #[test]
    fn upgrades_from_0_2_0() {
        upgrade_from(4);
    }

    #[test]
    fn upgrades_from_0_3_0() {
        upgrade_from(5);
    }

    #[test]
    fn opens_0_4_0_as_is() {
        upgrade_from(6);
    }

    #[test]
    fn migration_with_dangling_reference_rolls_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("masterofnotes.db");
        v013_database(&path);
        let before = dump(&Connection::open(&path).unwrap());
        let bad = [MIGRATIONS[0], "DELETE FROM melody_references WHERE id = 2;"];
        assert_eq!(
            open_with(&path, &bad).unwrap_err().code,
            "db_migration_failed"
        );
        let conn = Connection::open(&path).unwrap();
        assert_eq!(version(&conn), 1, "not migrated");
        assert_eq!(dump(&conn), before, "rolled back");
    }

    /// A database with a few hundred rows (several pages), closed.
    fn filled(path: &Path) {
        let conn = open(path).unwrap();
        for i in 0..300 {
            conn.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)",
                (format!("k{i}"), format!("\"{}\"", "v".repeat(200))),
            )
            .unwrap();
        }
    }

    #[test]
    fn a_damaged_file_is_explained_and_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("masterofnotes.db");
        // Garbage instead of a database.
        std::fs::write(&path, vec![0x5a; 8192]).unwrap();
        let err = open(&path).unwrap_err();
        assert_eq!(err.code, "db_corrupt", "{err}");
        assert!(err.message.contains("danificado") && err.message.contains("começar do zero"));
        assert_eq!(std::fs::read(&path).unwrap(), vec![0x5a; 8192], "untouched");

        // Truncated (a copy cut midway), with a backup of an older version next to it.
        std::fs::remove_file(&path).unwrap();
        filled(&path);
        std::fs::write(dir.path().join("masterofnotes.db.bak-v4"), b"backup").unwrap();
        let bytes = std::fs::read(&path).unwrap();
        std::fs::write(&path, &bytes[..bytes.len() / 2]).unwrap();
        let err = open(&path).unwrap_err();
        assert_eq!(err.code, "db_corrupt", "{err}");
        assert!(err.message.contains("masterofnotes.db.bak-v4"), "{err}");
        // An old -wal replayed over the restored copy would damage it.
        assert!(err.message.contains("-wal e -shm"), "{err}");
        assert_eq!(std::fs::read(&path).unwrap(), &bytes[..bytes.len() / 2]);
    }

    #[test]
    fn an_orphan_wal_does_not_lose_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("masterofnotes.db");
        filled(&path);
        // A -wal left by something else (another copy, a crash of another build).
        std::fs::write(dir.path().join("masterofnotes.db-wal"), vec![0xa5; 40_000]).unwrap();
        let conn = open(&path).unwrap();
        let n: i64 = conn
            .query_row(
                "SELECT count(*) FROM settings WHERE key LIKE 'k%'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 300);
    }

    #[test]
    fn a_migration_failing_midway_keeps_the_last_good_version_and_says_where_the_copy_is() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("masterofnotes.db");
        v013_database(&path);
        let bad = [
            MIGRATIONS[0],
            MIGRATIONS[1],
            "ALTER TABLE no_such_table ADD x INT;",
        ];
        let err = open_with(&path, &bad).unwrap_err();
        assert_eq!(err.code, "db_migration_failed", "{err}");
        assert!(err.message.contains("masterofnotes.db.bak-v1"), "{err}");
        let conn = Connection::open(&path).unwrap();
        assert_eq!(version(&conn), 2, "v2 committed, v3 rolled back");
        assert!(dir.path().join("masterofnotes.db.bak-v1").exists());
    }

    #[test]
    fn refuses_newer_database() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("masterofnotes.db");
        {
            let conn = open(&path).unwrap();
            conn.pragma_update(None, "user_version", 99).unwrap();
        }
        let err = open(&path).unwrap_err();
        assert_eq!(err.code, "db_too_new");
        assert!(err.message.contains("versão mais nova do Master Of Notes."));
    }
}
