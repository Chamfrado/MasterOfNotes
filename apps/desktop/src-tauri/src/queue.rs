//! Karaoke queue (SPEC-016 R5/R6, T-016-05): one active `queue` session at a time, items
//! with who sings what, "Cantar" → participant + round, and the night scoreboard.
//! Preparation jobs live in `jobs.rs`; the phone (lan.rs) uses [`queue_state`] and [`add`].

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use crate::commands::AppState;
use crate::db::now_ms;
use crate::error::{AppError, AppResult};
use crate::jobs::{self, JobSignal, SongJob};
use crate::library::{self, Playable, lock};
use crate::sessions::{self, NightScoreRow, QUEUE_MODE, SessionConfig};
use crate::settings;

/// Most items waiting (`queued`) in the queue (SPEC-016 R5, SPEC-017 R5).
pub const MAX_QUEUED: i64 = 100;

/// Mirrors `QueueItem` in ipc.ts.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueItem {
    pub id: i64,
    pub position: i64,
    pub singer_name: String,
    pub participant_id: Option<i64>,
    pub song_id: Option<String>,
    pub title: String,
    /// `queued` | `playing` | `done` | `skipped`.
    pub status: String,
    /// YouTube item: its preparation job (any status).
    pub job: Option<SongJob>,
    /// The song file exists and can be played now (with or without a reference); never while
    /// its job is waiting, downloading or preparing.
    pub playable: bool,
    /// `none` when the song has no active reference (or is not in the library yet).
    pub reference_status: String,
    pub round_id: Option<i64>,
    /// Latest scored run of this item (any reference status).
    pub score: Option<f32>,
}

/// Mirrors `QueueState` in ipc.ts.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueState {
    pub session_id: i64,
    pub items: Vec<QueueItem>,
    pub scoreboard: Vec<NightScoreRow>,
}

/// Mirrors `AddToQueue` in ipc.ts: a library song or a YouTube link.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddToQueue {
    pub singer: String,
    #[serde(default)]
    pub song_id: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub original_url: Option<String>,
    /// Link only: shown until the download gives the real title (e.g. the search result's).
    #[serde(default)]
    pub title: Option<String>,
}

/// Mirrors `QueueStart` in ipc.ts.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueStart {
    pub session_id: i64,
    pub round_id: i64,
    pub song_id: String,
    pub participant_id: i64,
}

/// Tells every window (and nobody else) that the queue changed; payload-less (contracts.md §4).
pub fn changed<R: Runtime>(app: &AppHandle<R>) {
    if let Err(e) = app.emit("queue://changed", ()) {
        log::warn!("emit queue://changed: {e}");
    }
}

fn active_session(conn: &Connection) -> AppResult<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT id FROM game_sessions WHERE mode = ?1 AND status = 'active' ORDER BY id DESC LIMIT 1",
            [QUEUE_MODE],
            |r| r.get(0),
        )
        .optional()?)
}

/// The active queue session, created on first use.
fn session(conn: &Connection) -> AppResult<i64> {
    if let Some(id) = active_session(conn)? {
        return Ok(id);
    }
    let config = SessionConfig {
        min_rounds: None,
        target_score: None,
        difficulty: settings::load(conn)?.difficulty,
        seed: 0,
    };
    conn.execute(
        "INSERT INTO game_sessions (mode, status, config_json, started_ms) VALUES (?1, 'active', ?2, ?3)",
        (QUEUE_MODE, serde_json::to_string(&config)?, now_ms()),
    )?;
    Ok(conn.last_insert_rowid())
}

/// A `playing` item whose round ended (live.rs completes queue rounds with the song) is `done`.
fn settle(conn: &Connection, session_id: i64) -> AppResult<()> {
    conn.execute(
        "UPDATE queue_items SET status = 'done' WHERE session_id = ?1 AND status = 'playing'
         AND round_id IN (SELECT id FROM rounds WHERE status = 'completed')",
        [session_id],
    )?;
    Ok(())
}

/// Closes every `playing` item except `keep`: `done` if its round ended, else `skipped`
/// (with its pending round).
fn close_playing(conn: &Connection, session_id: i64, keep: Option<i64>) -> AppResult<()> {
    settle(conn, session_id)?;
    conn.execute(
        "UPDATE rounds SET status = 'skipped' WHERE status = 'pending' AND id IN
         (SELECT round_id FROM queue_items WHERE session_id = ?1 AND status = 'playing' AND id IS NOT ?2)",
        (session_id, keep),
    )?;
    conn.execute(
        "UPDATE queue_items SET status = 'skipped' WHERE session_id = ?1 AND status = 'playing' AND id IS NOT ?2",
        (session_id, keep),
    )?;
    Ok(())
}

/// The active queue (created if there is none), with the night scoreboard.
pub fn queue_state(conn: &Connection) -> AppResult<QueueState> {
    let session_id = session(conn)?;
    settle(conn, session_id)?;
    // A YouTube item gets its song from the job once the file is in the library.
    let mut stmt = conn.prepare(
        "SELECT q.id, q.position, q.singer_name, q.participant_id, COALESCE(q.song_id, j.song_id),
                COALESCE(s.title, j.title, ''), q.status, COALESCE(s.available, 0), s.playable,
                COALESCE(r.status, 'none'), q.round_id,
                (SELECT p.score FROM performances p WHERE p.round_id = q.round_id ORDER BY p.id DESC LIMIT 1),
                q.job_id, COALESCE(j.status IN ('waiting', 'downloading', 'preparing'), 0)
         FROM queue_items q
         LEFT JOIN song_jobs j ON j.id = q.job_id
         LEFT JOIN songs s ON s.id = COALESCE(q.song_id, j.song_id)
         LEFT JOIN melody_references r ON r.song_id = s.id AND r.active = 1
         WHERE q.session_id = ?1 ORDER BY q.position, q.id",
    )?;
    let rows: Vec<(QueueItem, Option<i64>)> = stmt
        .query_map([session_id], |r| {
            let available: bool = r.get(7)?;
            let playable: Option<String> = r.get(8)?;
            let preparing: bool = r.get(13)?;
            Ok((
                QueueItem {
                    id: r.get(0)?,
                    position: r.get(1)?,
                    singer_name: r.get(2)?,
                    participant_id: r.get(3)?,
                    song_id: r.get(4)?,
                    title: r.get(5)?,
                    status: r.get(6)?,
                    job: None,
                    playable: available && !preparing && playable.is_some_and(|p| p != "no"),
                    reference_status: r.get(9)?,
                    round_id: r.get(10)?,
                    score: r.get::<_, Option<f64>>(11)?.map(|s| s as f32),
                },
                r.get(12)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let items = rows
        .into_iter()
        .map(|(mut item, job_id)| {
            item.job = job_id.map(|id| jobs::get_job(conn, id)).transpose()?;
            Ok(item)
        })
        .collect::<AppResult<_>>()?;
    Ok(QueueState {
        session_id,
        items,
        scoreboard: sessions::night_scoreboard(conn, session_id)?,
    })
}

/// Validates and appends an item (no event). A link creates or reuses its job (see
/// `jobs::create_job`); a clip given now is applied when the job has none yet.
/// Returns the state and whether the job worker must be woken. See [`add`].
pub fn add_item(conn: &mut Connection, args: AddToQueue) -> AppResult<(QueueState, bool)> {
    let singer = sessions::clean_name(&args.singer, "de quem canta")?;
    // One transaction: a full queue or a bad clip leaves no job behind.
    let tx = conn.transaction()?;
    let session_id = session(&tx)?;
    let (queued, last): (i64, i64) = tx.query_row(
        "SELECT COUNT(*) FILTER (WHERE status = 'queued'), COALESCE(MAX(position), 0) FROM queue_items WHERE session_id = ?1",
        [session_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if queued >= MAX_QUEUED {
        return Err(AppError::invalid_input(format!(
            "A fila já tem {MAX_QUEUED} músicas esperando."
        )));
    }
    let mut job_id = None;
    let song_id = match (args.song_id.as_deref(), args.url.as_deref()) {
        (Some(id), None) if args.original_url.is_none() => {
            let song = library::get_available_song(&tx, id)?;
            if song.playable == Playable::No {
                return Err(AppError::invalid_input(format!(
                    "\"{}\" não toca neste computador.",
                    song.title
                )));
            }
            Some(song.id)
        }
        (None, Some(url)) => {
            let original = args.original_url.as_deref().map(str::trim);
            let mut job =
                jobs::create_job(&tx, url, args.title.as_deref().unwrap_or(""), original)?;
            // A ready or failed job keeps its state (QA M2): the item is added without the
            // clip, so the phone can still use "Tentar de novo" (T-018-05 N3).
            if let Some(clip) = original
                && job.original_url.is_none()
                && job.status.accepts_original()
            {
                job = jobs::choose_original(&tx, job.id, clip)?;
            }
            job_id = Some(job.id);
            None
        }
        _ => {
            return Err(AppError::invalid_input(
                "Escolha uma música da biblioteca ou um link do YouTube.",
            ));
        }
    };
    tx.execute(
        "INSERT INTO queue_items (session_id, position, song_id, job_id, singer_name, status, created_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, 'queued', ?6)",
        (session_id, last + 1, &song_id, job_id, &singer, now_ms()),
    )?;
    tx.commit()?;
    Ok((queue_state(conn)?, job_id.is_some()))
}

/// Wakes the job worker (same as `jobs::wake`, for any runtime).
pub fn wake_jobs<R: Runtime>(app: &AppHandle<R>) {
    if let Some(signal) = app.try_state::<JobSignal>() {
        signal.notify();
    }
}

/// Adds an item and emits `queue://changed` (used by the IPC command and by the phone).
pub fn add<R: Runtime>(
    app: &AppHandle<R>,
    conn: &mut Connection,
    args: AddToQueue,
) -> AppResult<QueueState> {
    let (state, new_job) = add_item(conn, args)?;
    if new_job {
        wake_jobs(app);
    }
    changed(app);
    Ok(state)
}

/// (session, status, round) of an item of the ACTIVE queue.
fn item(conn: &Connection, id: i64) -> AppResult<(i64, String, Option<i64>)> {
    conn.query_row(
        "SELECT q.session_id, q.status, q.round_id FROM queue_items q
         JOIN game_sessions g ON g.id = q.session_id
         WHERE q.id = ?1 AND g.mode = ?2 AND g.status = 'active'",
        (id, QUEUE_MODE),
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .optional()?
    .ok_or_else(|| AppError::new("not_found", "Item da fila não encontrado."))
}

pub fn remove(conn: &Connection, id: i64) -> AppResult<QueueState> {
    let (_, status, _) = item(conn, id)?;
    if status == "playing" {
        return Err(AppError::invalid_input(
            "Esta música está tocando; pule-a em vez de remover.",
        ));
    }
    conn.execute("DELETE FROM queue_items WHERE id = ?1", [id])?;
    queue_state(conn)
}

/// Moves a waiting item to `to_position` (1-based, over the whole list; clamped).
pub fn move_item(conn: &mut Connection, id: i64, to_position: i64) -> AppResult<QueueState> {
    let (session_id, status, _) = item(conn, id)?;
    if status != "queued" {
        return Err(AppError::invalid_input(
            "Só dá para mover músicas que ainda estão esperando.",
        ));
    }
    let tx = conn.transaction()?;
    let mut ids: Vec<i64> = tx
        .prepare("SELECT id FROM queue_items WHERE session_id = ?1 ORDER BY position, id")?
        .query_map([session_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    ids.retain(|&i| i != id);
    let at = (to_position - 1).clamp(0, ids.len() as i64) as usize;
    ids.insert(at, id);
    for (i, item_id) in ids.iter().enumerate() {
        tx.execute(
            "UPDATE queue_items SET position = ?2 WHERE id = ?1",
            (item_id, i as i64 + 1),
        )?;
    }
    tx.commit()?;
    queue_state(conn)
}

pub fn skip(conn: &Connection, id: i64) -> AppResult<QueueState> {
    let (_, status, round_id) = item(conn, id)?;
    if status != "queued" && status != "playing" {
        return Err(AppError::invalid_input("Esta música já saiu da fila."));
    }
    if let Some(round_id) = round_id {
        conn.execute(
            "UPDATE rounds SET status = 'skipped' WHERE id = ?1 AND status = 'pending'",
            [round_id],
        )?;
    }
    conn.execute(
        "UPDATE queue_items SET status = 'skipped' WHERE id = ?1",
        [id],
    )?;
    queue_state(conn)
}

/// "Cantar": finds or creates the participant by name, creates (or reuses the pending) round
/// and marks the item `playing`; any other `playing` item is closed. The UI then calls
/// `startPerformance` with the returned round and participant.
pub fn start(conn: &mut Connection, id: i64) -> AppResult<QueueStart> {
    let (session_id, status, round_id) = item(conn, id)?;
    if status != "queued" && status != "playing" {
        return Err(AppError::invalid_input("Esta música já saiu da fila."));
    }
    let state = queue_state(conn)?;
    let it = state
        .items
        .iter()
        .find(|i| i.id == id)
        .ok_or_else(|| AppError::new("not_found", "Item da fila não encontrado."))?;
    let (Some(song_id), true) = (it.song_id.clone(), it.playable) else {
        return Err(AppError::invalid_input(
            "Esta música ainda não está pronta para tocar.",
        ));
    };
    let singer = it.singer_name.clone();

    let tx = conn.transaction()?;
    close_playing(&tx, session_id, Some(id))?;
    let participant_id = match sessions::find_participant(&tx, &singer)? {
        Some(pid) => pid,
        None => sessions::create_participant(&tx, &singer)?.id,
    };
    // Same song and singer, still pending (aborted or interrupted): sing it again.
    let reusable: Option<i64> = match round_id {
        Some(rid) => tx
            .query_row(
                "SELECT id FROM rounds WHERE id = ?1 AND status = 'pending' AND song_id = ?2 AND participant_id = ?3",
                (rid, &song_id, participant_id),
                |r| r.get(0),
            )
            .optional()?,
        None => None,
    };
    let round_id = match reusable {
        Some(rid) => rid,
        None => {
            tx.execute(
                "INSERT INTO rounds (session_id, position, song_id, participant_id, status)
                 VALUES (?1, (SELECT COALESCE(MAX(position), 0) + 1 FROM rounds WHERE session_id = ?1), ?2, ?3, 'pending')",
                (session_id, &song_id, participant_id),
            )?;
            tx.last_insert_rowid()
        }
    };
    tx.execute(
        "UPDATE queue_items SET status = 'playing', participant_id = ?2, round_id = ?3, song_id = ?4 WHERE id = ?1",
        (id, participant_id, round_id, &song_id),
    )?;
    tx.commit()?;
    Ok(QueueStart {
        session_id,
        round_id,
        song_id,
        participant_id,
    })
}

/// "Encerrar a noite": completes the active queue session (its scoreboard stays in the
/// history); the next [`queue_state`] starts an empty one.
pub fn end(conn: &mut Connection) -> AppResult<()> {
    let Some(session_id) = active_session(conn)? else {
        return Ok(());
    };
    let tx = conn.transaction()?;
    close_playing(&tx, session_id, None)?;
    sessions::complete_session(&tx, session_id)?;
    tx.commit()?;
    Ok(())
}

/// Tauri commands; names match ipc.ts. Every change emits `queue://changed`.
pub mod cmd {
    use super::*;

    fn emit_after<R: Runtime, T>(app: &AppHandle<R>, r: AppResult<T>) -> AppResult<T> {
        if r.is_ok() {
            changed(app);
        }
        r
    }

    #[tauri::command]
    pub async fn get_queue(state: State<'_, AppState>) -> AppResult<QueueState> {
        super::queue_state(&lock(state.db()?))
    }

    #[tauri::command]
    pub async fn add_to_queue(
        app: AppHandle,
        state: State<'_, AppState>,
        args: AddToQueue,
    ) -> AppResult<QueueState> {
        super::add(&app, &mut lock(state.db()?), args)
    }

    #[tauri::command]
    pub async fn remove_queue_item(
        app: AppHandle,
        state: State<'_, AppState>,
        id: i64,
    ) -> AppResult<QueueState> {
        let r = super::remove(&lock(state.db()?), id);
        emit_after(&app, r)
    }

    #[tauri::command]
    pub async fn move_queue_item(
        app: AppHandle,
        state: State<'_, AppState>,
        id: i64,
        to_position: i64,
    ) -> AppResult<QueueState> {
        let r = super::move_item(&mut lock(state.db()?), id, to_position);
        emit_after(&app, r)
    }

    #[tauri::command]
    pub async fn skip_queue_item(
        app: AppHandle,
        state: State<'_, AppState>,
        id: i64,
    ) -> AppResult<QueueState> {
        let r = super::skip(&lock(state.db()?), id);
        emit_after(&app, r)
    }

    #[tauri::command]
    pub async fn start_queue_item(
        app: AppHandle,
        state: State<'_, AppState>,
        id: i64,
    ) -> AppResult<QueueStart> {
        let r = super::start(&mut lock(state.db()?), id);
        emit_after(&app, r)
    }

    #[tauri::command]
    pub async fn end_queue(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
        let r = super::end(&mut lock(state.db()?));
        emit_after(&app, r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Env {
        _dir: tempfile::TempDir,
        conn: Connection,
    }

    /// s1 validated reference, s2 experimental, s3 none, gone = file missing, bad = unplayable.
    fn env() -> Env {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(&dir.path().join("t.db")).unwrap();
        for (song, reference, available, playable) in [
            ("s1", Some("validated"), 1, "yes"),
            ("s2", Some("experimental"), 1, "unknown"),
            ("s3", None, 1, "yes"),
            ("gone", None, 0, "yes"),
            ("bad", None, 1, "no"),
        ] {
            conn.execute(
                "INSERT INTO songs (id, path, file_name, title, extension, size_bytes, modified_ms, available, playable, added_ms, updated_ms)
                 VALUES (?1, ?2, ?3, ?1, 'mp4', 1, 1, ?4, ?5, 1, 1)",
                (song, format!("C:/v/{song}.mp4"), format!("{song}.mp4"), available, playable),
            )
            .unwrap();
            if let Some(st) = reference {
                conn.execute(
                    "INSERT INTO melody_references (song_id, source, format_version, status, notes_json, created_ms, updated_ms)
                     VALUES (?1, 'json', 1, ?2, '{}', 1, 1)",
                    (song, st),
                )
                .unwrap();
            }
        }
        Env { _dir: dir, conn }
    }

    fn song(singer: &str, id: &str) -> AddToQueue {
        AddToQueue {
            singer: singer.into(),
            song_id: Some(id.into()),
            url: None,
            original_url: None,
            title: None,
        }
    }

    fn view(s: &QueueState) -> Vec<(String, String, String)> {
        s.items
            .iter()
            .map(|i| (i.singer_name.clone(), i.title.clone(), i.status.clone()))
            .collect()
    }

    /// What live.rs does at the end of a queue song: performance (optional) + round completed.
    fn sing(conn: &Connection, start: &QueueStart, score: Option<f64>) {
        if let Some(score) = score {
            conn.execute(
                "INSERT INTO performances (round_id, song_id, participant_id, algorithm_version, difficulty, competitive,
                 score, metrics_json, capture_json, created_ms) VALUES (?1, ?2, ?3, 1, 'normal', 0, ?4, '{}', '{}', ?5)",
                (start.round_id, &start.song_id, start.participant_id, score, now_ms()),
            )
            .unwrap();
        }
        conn.execute(
            "UPDATE rounds SET status = 'completed' WHERE id = ?1",
            [start.round_id],
        )
        .unwrap();
    }

    #[test]
    fn one_active_session_created_on_first_use() {
        let e = env();
        let a = queue_state(&e.conn).unwrap();
        assert!(a.items.is_empty() && a.scoreboard.is_empty());
        assert_eq!(queue_state(&e.conn).unwrap().session_id, a.session_id);
        let s = sessions::get_session(&e.conn, a.session_id).unwrap();
        assert_eq!((s.mode.as_str(), s.status.as_str()), ("queue", "active"));
    }

    #[test]
    fn add_validates_and_appends() {
        let mut e = env();
        let s = add_item(&mut e.conn, song("  Ana ", "s1")).unwrap().0;
        assert_eq!(view(&s), [("Ana".into(), "s1".into(), "queued".into())]);
        let it = &s.items[0];
        assert!(it.playable);
        assert_eq!(
            (it.reference_status.as_str(), it.position, it.score),
            ("validated", 1, None)
        );
        let s = add_item(&mut e.conn, song("Beto", "s3")).unwrap().0;
        assert_eq!(
            (s.items[1].position, s.items[1].reference_status.as_str()),
            (2, "none")
        );

        let err = |e: &mut Env, a: AddToQueue| add_item(&mut e.conn, a).unwrap_err().code;
        assert_eq!(err(&mut e, song(" ", "s1")), "invalid_input");
        assert_eq!(err(&mut e, song(&"x".repeat(41), "s1")), "invalid_input");
        assert_eq!(err(&mut e, song("Ana", "nope")), "not_found");
        assert_eq!(err(&mut e, song("Ana", "gone")), "invalid_input");
        assert_eq!(err(&mut e, song("Ana", "bad")), "invalid_input");
        let mut both = song("Ana", "s1");
        both.url = Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ".into());
        assert_eq!(err(&mut e, both), "invalid_input");
        let none = AddToQueue {
            song_id: None,
            ..song("Ana", "s1")
        };
        assert_eq!(err(&mut e, none), "invalid_input");
        let mut clip_without_link = song("Ana", "s1");
        clip_without_link.original_url = Some("https://www.youtube.com/watch?v=x".into());
        assert_eq!(err(&mut e, clip_without_link), "invalid_input");
        assert!(
            serde_json::from_value::<AddToQueue>(
                serde_json::json!({"singer": "A", "songId": "s1", "x": 1})
            )
            .is_err(),
            "unknown fields rejected"
        );
    }

    const KARAOKE: &str = "https://www.youtube.com/watch?v=abcdefghijk";
    const CLIP: &str = "https://youtu.be/CLIPclip123";

    fn link(singer: &str, url: &str, clip: Option<&str>) -> AddToQueue {
        AddToQueue {
            singer: singer.into(),
            song_id: None,
            url: Some(url.into()),
            original_url: clip.map(str::to_owned),
            title: None,
        }
    }

    #[test]
    fn links_create_or_reuse_their_job_and_play_when_ready() {
        let mut e = env();
        let (s, wake) = add_item(&mut e.conn, link("Ana", KARAOKE, None)).unwrap();
        assert!(wake);
        let it = &s.items[0];
        let job = it.job.clone().unwrap();
        assert_eq!(job.status, jobs::JobStatus::Waiting);
        assert_eq!((it.song_id.as_deref(), it.playable), (None, false));
        assert_eq!(it.title, job.title, "job title until the song exists");
        assert_eq!(job.title, KARAOKE, "no title given: the URL");
        assert_eq!(start(&mut e.conn, it.id).unwrap_err().code, "invalid_input");

        // Same video again (other URL form): same job, no clip yet → the clip given now applies.
        let (s, _) = add_item(
            &mut e.conn,
            link("Beto", "https://youtu.be/abcdefghijk", Some(CLIP)),
        )
        .unwrap();
        let j2 = s.items[1].job.clone().unwrap();
        assert_eq!(j2.id, job.id);
        assert_eq!(
            j2.original_url.as_deref(),
            Some("https://www.youtube.com/watch?v=CLIPclip123")
        );

        // Karaoke video in the library, waiting for a clip: playable, no reference yet.
        e.conn
            .execute(
                "UPDATE song_jobs SET status = 'needs_original', song_id = 's3' WHERE id = ?1",
                [job.id],
            )
            .unwrap();
        let s = queue_state(&e.conn).unwrap();
        assert_eq!(
            (s.items[0].song_id.as_deref(), s.items[0].title.as_str()),
            (Some("s3"), "s3")
        );
        assert!(s.items[0].playable);
        // Clip being prepared: not playable again until the job ends.
        e.conn
            .execute(
                "UPDATE song_jobs SET status = 'preparing' WHERE id = ?1",
                [job.id],
            )
            .unwrap();
        assert!(!queue_state(&e.conn).unwrap().items[0].playable);
        e.conn
            .execute(
                "UPDATE song_jobs SET status = 'ready', song_id = 's2' WHERE id = ?1",
                [job.id],
            )
            .unwrap();
        let s = queue_state(&e.conn).unwrap();
        assert_eq!(s.items[0].reference_status, "experimental");
        let started = start(&mut e.conn, s.items[0].id).unwrap();
        assert_eq!(started.song_id, "s2");
    }

    /// N3: a clip sent with a link whose job is ready or failed adds the item without the
    /// clip; the job is untouched (a ready reference is never redone, QA M2).
    #[test]
    fn clip_for_a_finished_job_is_ignored_not_an_error() {
        let mut e = env();
        let job = add_item(&mut e.conn, link("Ana", KARAOKE, None))
            .unwrap()
            .0
            .items[0]
            .job
            .clone()
            .unwrap();
        // The ready song's file exists (otherwise create_job downloads it again).
        let file = e._dir.path().join("s2.mp4");
        std::fs::write(&file, b"x").unwrap();
        e.conn
            .execute(
                "UPDATE songs SET path = ?1 WHERE id = 's2'",
                [file.to_string_lossy()],
            )
            .unwrap();
        use jobs::JobStatus::{Failed, Ready};
        for (status, want, song) in [("ready", Ready, Some("s2")), ("failed", Failed, None)] {
            e.conn
                .execute(
                    "UPDATE song_jobs SET status = ?2, song_id = ?3, original_url = NULL WHERE id = ?1",
                    (job.id, status, song),
                )
                .unwrap();
            let s = add_item(&mut e.conn, link("Beto", KARAOKE, Some(CLIP)))
                .unwrap_or_else(|e| panic!("{status}: {}", e.message))
                .0;
            let j = s.items.last().unwrap().job.clone().unwrap();
            assert_eq!(j.id, job.id, "{status}");
            assert_eq!(j.status, want, "{status}: job untouched");
            assert_eq!(j.original_url, None, "{status}: clip not applied");
        }
    }

    #[test]
    fn link_title_is_shown_until_the_song_exists() {
        let mut e = env();
        let mut a = link("Ana", CLIP, None);
        a.title = Some("  Música do Clipe ".into());
        let (s, _) = add_item(&mut e.conn, a).unwrap();
        assert_eq!(s.items[0].title, "Música do Clipe");
    }

    #[test]
    fn bad_links_leave_nothing_behind() {
        let mut e = env();
        let jobs_count = |e: &Env| -> i64 {
            e.conn
                .query_row("SELECT COUNT(*) FROM song_jobs", [], |r| r.get(0))
                .unwrap()
        };
        let err = |e: &mut Env, a: AddToQueue| add_item(&mut e.conn, a).unwrap_err().code;
        assert_eq!(
            err(&mut e, link("Ana", "https://example.com/x", None)),
            "invalid_input"
        );
        assert_eq!(
            err(&mut e, link("Ana", KARAOKE, Some(KARAOKE))),
            "invalid_input"
        );
        assert_eq!(
            err(&mut e, link("Ana", KARAOKE, Some("not a url"))),
            "invalid_input"
        );
        assert_eq!(err(&mut e, link(" ", KARAOKE, None)), "invalid_input");
        for i in 0..MAX_QUEUED {
            add_item(&mut e.conn, song(&format!("P{i}"), "s1")).unwrap();
        }
        assert_eq!(err(&mut e, link("Ana", KARAOKE, None)), "invalid_input");
        assert_eq!(jobs_count(&e), 0);
        assert_eq!(
            queue_state(&e.conn).unwrap().items.len(),
            MAX_QUEUED as usize
        );
    }

    #[test]
    fn at_most_100_waiting() {
        let mut e = env();
        for i in 0..MAX_QUEUED {
            add_item(&mut e.conn, song(&format!("P{i}"), "s1")).unwrap();
        }
        assert_eq!(
            add_item(&mut e.conn, song("Z", "s1")).unwrap_err().code,
            "invalid_input"
        );
        // A finished item frees a place.
        let first = queue_state(&e.conn).unwrap().items[0].id;
        skip(&e.conn, first).unwrap();
        add_item(&mut e.conn, song("Z", "s1")).unwrap();
    }

    #[test]
    fn host_moves_removes_and_skips() {
        let mut e = env();
        for (who, s) in [("A", "s1"), ("B", "s2"), ("C", "s3")] {
            add_item(&mut e.conn, song(who, s)).unwrap();
        }
        let ids: Vec<i64> = queue_state(&e.conn)
            .unwrap()
            .items
            .iter()
            .map(|i| i.id)
            .collect();
        let s = move_item(&mut e.conn, ids[2], 1).unwrap();
        let order: Vec<_> = s
            .items
            .iter()
            .map(|i| (i.singer_name.as_str(), i.position))
            .collect();
        assert_eq!(order, [("C", 1), ("A", 2), ("B", 3)]);
        let s = move_item(&mut e.conn, ids[2], 99).unwrap();
        assert_eq!(s.items[2].singer_name, "C", "clamped to the end");

        let s = remove(&e.conn, ids[1]).unwrap();
        assert_eq!(s.items.len(), 2);
        let s = skip(&e.conn, ids[0]).unwrap();
        assert_eq!(s.items[0].status, "skipped");
        assert_eq!(skip(&e.conn, ids[0]).unwrap_err().code, "invalid_input");
        assert_eq!(
            move_item(&mut e.conn, ids[0], 1).unwrap_err().code,
            "invalid_input"
        );
        assert_eq!(remove(&e.conn, 999).unwrap_err().code, "not_found");
    }

    #[test]
    fn start_sing_done_and_scoreboard() {
        let mut e = env();
        add_item(&mut e.conn, song("Ana", "s2")).unwrap();
        add_item(&mut e.conn, song("Beto", "s1")).unwrap();
        add_item(&mut e.conn, song("ana", "s3")).unwrap();
        let ids: Vec<i64> = queue_state(&e.conn)
            .unwrap()
            .items
            .iter()
            .map(|i| i.id)
            .collect();

        let a = start(&mut e.conn, ids[0]).unwrap();
        let s = queue_state(&e.conn).unwrap();
        assert_eq!(s.items[0].status, "playing");
        assert_eq!(
            (s.items[0].participant_id, s.items[0].round_id),
            (Some(a.participant_id), Some(a.round_id))
        );
        let round = &sessions::get_session(&e.conn, a.session_id).unwrap().rounds[0];
        assert_eq!(
            (
                round.song_id.as_str(),
                round.participant_id,
                round.status.as_str()
            ),
            ("s2", Some(a.participant_id), "pending")
        );
        // Aborted and started again: the same pending round is reused.
        assert_eq!(start(&mut e.conn, ids[0]).unwrap(), a);

        sing(&e.conn, &a, Some(60.0));
        let s = queue_state(&e.conn).unwrap();
        assert_eq!(
            (s.items[0].status.as_str(), s.items[0].score),
            ("done", Some(60.0))
        );
        assert_eq!(
            start(&mut e.conn, ids[0]).unwrap_err().code,
            "invalid_input"
        );

        let b = start(&mut e.conn, ids[1]).unwrap();
        sing(&e.conn, &b, Some(70.0));
        // "ana" is the same person as "Ana" (names are case-insensitive).
        let c = start(&mut e.conn, ids[2]).unwrap();
        assert_eq!(c.participant_id, a.participant_id);
        sing(&e.conn, &c, Some(80.0));

        let board: Vec<_> = queue_state(&e.conn)
            .unwrap()
            .scoreboard
            .into_iter()
            .map(|r| (r.rank, r.name, r.best, r.runs))
            .collect();
        assert_eq!(
            board,
            [
                (1, "Ana".to_string(), 80.0, 2),
                (2, "Beto".to_string(), 70.0, 1)
            ]
        );
    }

    #[test]
    fn starting_another_item_closes_the_playing_one() {
        let mut e = env();
        add_item(&mut e.conn, song("Ana", "s1")).unwrap();
        add_item(&mut e.conn, song("Beto", "s3")).unwrap();
        add_item(&mut e.conn, song("Caio", "gone")).unwrap_err();
        let ids: Vec<i64> = queue_state(&e.conn)
            .unwrap()
            .items
            .iter()
            .map(|i| i.id)
            .collect();
        let a = start(&mut e.conn, ids[0]).unwrap();
        start(&mut e.conn, ids[1]).unwrap();
        let s = queue_state(&e.conn).unwrap();
        assert_eq!(
            view(&s).iter().map(|v| v.2.as_str()).collect::<Vec<_>>(),
            ["skipped", "playing"]
        );
        let round_status: String = e
            .conn
            .query_row(
                "SELECT status FROM rounds WHERE id = ?1",
                [a.round_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(round_status, "skipped");
    }

    #[test]
    fn unplayable_items_cannot_start() {
        let mut e = env();
        add_item(&mut e.conn, song("Ana", "s1")).unwrap();
        let id = queue_state(&e.conn).unwrap().items[0].id;
        e.conn
            .execute("UPDATE songs SET available = 0 WHERE id = 's1'", [])
            .unwrap();
        assert!(!queue_state(&e.conn).unwrap().items[0].playable);
        assert_eq!(start(&mut e.conn, id).unwrap_err().code, "invalid_input");
    }

    #[test]
    fn end_keeps_history_and_next_queue_is_new() {
        let mut e = env();
        add_item(&mut e.conn, song("Ana", "s1")).unwrap();
        let first = queue_state(&e.conn).unwrap();
        let a = start(&mut e.conn, first.items[0].id).unwrap();
        sing(&e.conn, &a, Some(75.0));
        end(&mut e.conn).unwrap();
        end(&mut e.conn).unwrap();

        let old = sessions::get_session(&e.conn, first.session_id).unwrap();
        assert_eq!(old.status, "completed");
        assert_eq!(old.scoreboard.unwrap()[0].best, 75.0);
        let next = queue_state(&e.conn).unwrap();
        assert_ne!(next.session_id, first.session_id);
        assert!(next.items.is_empty());
        // Items of a finished night cannot be touched.
        assert_eq!(
            skip(&e.conn, first.items[0].id).unwrap_err().code,
            "not_found"
        );
    }

    #[test]
    fn ipc_shapes_are_camel_case() {
        let mut e = env();
        let s = add_item(&mut e.conn, song("Ana", "s1")).unwrap().0;
        let json = serde_json::to_value(&s).unwrap();
        let item = &json["items"][0];
        for key in [
            "singerName",
            "participantId",
            "songId",
            "referenceStatus",
            "roundId",
        ] {
            assert!(item.get(key).is_some(), "{key}");
        }
        assert!(json.get("sessionId").is_some() && json["scoreboard"].is_array());
    }
}
