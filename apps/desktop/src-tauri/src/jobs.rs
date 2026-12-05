//! Preparation jobs for songs from YouTube links (SPEC-016): one row per video in `song_jobs`,
//! processed one at a time by a background worker woken through `JobSignal`.

use std::sync::{Condvar, Mutex};
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::commands::{AppState, blocking};
use crate::db::now_ms;
use crate::error::{AppError, AppResult};
use crate::library::lock;
use crate::prepare::JobStage;
use crate::tools::{Tools, installed};
use crate::youtube::{self, YoutubeResult, normalize_url};

/// Mirrors `JobStatus` in ipc.ts. The database stores the snake_case form (`as_db`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum JobStatus {
    Waiting,
    Downloading,
    NeedsOriginal,
    Preparing,
    Ready,
    NoReference,
    Failed,
}

impl JobStatus {
    pub fn as_db(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Downloading => "downloading",
            Self::NeedsOriginal => "needs_original",
            Self::Preparing => "preparing",
            Self::Ready => "ready",
            Self::NoReference => "no_reference",
            Self::Failed => "failed",
        }
    }

    fn from_db(s: &str) -> Option<Self> {
        [
            Self::Waiting,
            Self::Downloading,
            Self::NeedsOriginal,
            Self::Preparing,
            Self::Ready,
            Self::NoReference,
            Self::Failed,
        ]
        .into_iter()
        .find(|x| x.as_db() == s)
    }

    /// The worker is on it: the row must not change under it.
    pub fn in_progress(self) -> bool {
        matches!(self, Self::Downloading | Self::Preparing)
    }
}

/// Mirrors `SongJob` in ipc.ts.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SongJob {
    pub id: i64,
    pub source_url: String,
    pub original_url: Option<String>,
    pub title: String,
    pub status: JobStatus,
    pub stage: Option<JobStage>,
    pub fraction: f64,
    pub song_id: Option<String>,
    pub message: Option<String>,
}

/// Name stored in `song_jobs.stage` (same as the IPC name).
pub fn stage_db(stage: JobStage) -> &'static str {
    match stage {
        JobStage::Download => "download",
        JobStage::Decode => "decode",
        JobStage::Separate => "separate",
        JobStage::Transcribe => "transcribe",
        JobStage::Align => "align",
        JobStage::Remux => "remux",
    }
}

const STAGES: [JobStage; 6] = [
    JobStage::Download,
    JobStage::Decode,
    JobStage::Separate,
    JobStage::Transcribe,
    JobStage::Align,
    JobStage::Remux,
];

fn stage_from_db(s: &str) -> Option<JobStage> {
    STAGES.into_iter().find(|x| stage_db(*x) == s)
}

const JOB_SELECT: &str = "SELECT id, source_url, original_url, title, status, stage, fraction,
    song_id, message FROM song_jobs";

fn job_row(r: &rusqlite::Row) -> rusqlite::Result<SongJob> {
    let status: String = r.get(4)?;
    Ok(SongJob {
        id: r.get(0)?,
        source_url: r.get(1)?,
        original_url: r.get(2)?,
        title: r.get(3)?,
        status: JobStatus::from_db(&status).ok_or_else(|| {
            rusqlite::Error::FromSqlConversionFailure(
                4,
                rusqlite::types::Type::Text,
                format!("unknown job status {status}").into(),
            )
        })?,
        stage: r
            .get::<_, Option<String>>(5)?
            .and_then(|s| stage_from_db(&s)),
        fraction: r.get(6)?,
        song_id: r.get(7)?,
        message: r.get(8)?,
    })
}

const MAX_TITLE: usize = 300;

/// Creates a job in `waiting` for a YouTube video, or returns the existing job for that video
/// (any status). URLs are validated and normalized here (SPEC-015 R4); an empty title falls
/// back to the URL until the download brings the real one.
pub fn create_job(
    conn: &Connection,
    source_url: &str,
    title: &str,
    original_url: Option<&str>,
) -> AppResult<SongJob> {
    let source_url = normalize_url(source_url)?;
    let original_url = original_url.map(normalize_url).transpose()?;
    if original_url.as_deref() == Some(source_url.as_str()) {
        return Err(same_video());
    }
    if let Some(job) = conn
        .query_row(
            &format!("{JOB_SELECT} WHERE source_url = ?1"),
            [&source_url],
            job_row,
        )
        .optional()?
    {
        if job.status.in_progress() || song_file_ok(conn, job.song_id.as_deref())? {
            return Ok(job);
        }
        // The song's file was deleted from the library folder: download it again (SPEC-016).
        conn.execute(
            "UPDATE song_jobs SET status = 'waiting', stage = NULL, fraction = 0, song_id = NULL,
             message = NULL, updated_ms = ?2 WHERE id = ?1",
            (job.id, now_ms()),
        )?;
        return get_job(conn, job.id);
    }
    let title: String = title.trim().chars().take(MAX_TITLE).collect();
    let title = if title.is_empty() {
        source_url.clone()
    } else {
        title
    };
    let now = now_ms();
    conn.execute(
        "INSERT INTO song_jobs (source_url, original_url, title, status, created_ms, updated_ms)
         VALUES (?1, ?2, ?3, 'waiting', ?4, ?4)",
        (&source_url, &original_url, &title, now),
    )?;
    get_job(conn, conn.last_insert_rowid())
}

/// No song yet, or its file is still in the library (the scan may not have seen a deletion).
fn song_file_ok(conn: &Connection, song_id: Option<&str>) -> AppResult<bool> {
    let Some(id) = song_id else { return Ok(true) };
    let song: Option<(bool, String)> = conn
        .query_row(
            "SELECT available, path FROM songs WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    Ok(song.is_some_and(|(available, path)| available && std::path::Path::new(&path).is_file()))
}

pub fn get_job(conn: &Connection, id: i64) -> AppResult<SongJob> {
    conn.query_row(&format!("{JOB_SELECT} WHERE id = ?1"), [id], job_row)
        .optional()?
        .ok_or_else(|| AppError::new("not_found", "Preparo não encontrado."))
}

fn same_video() -> AppError {
    AppError::invalid_input("O clipe oficial deve ser um vídeo diferente do karaokê.")
}

/// Sets (or replaces) the official clip of a job and sends it back to `waiting`, so the worker
/// prepares it again. Refused while the worker is on that job.
pub fn choose_original(conn: &Connection, id: i64, url: &str) -> AppResult<SongJob> {
    let url = normalize_url(url)?;
    let job = get_job(conn, id)?;
    if job.status.in_progress() {
        return Err(AppError::new(
            "busy",
            "Esta música ainda está sendo preparada. Aguarde terminar para trocar o clipe.",
        ));
    }
    if url == job.source_url {
        return Err(same_video());
    }
    conn.execute(
        "UPDATE song_jobs SET original_url = ?2, status = 'waiting', stage = NULL, fraction = 0,
         message = NULL, updated_ms = ?3 WHERE id = ?1",
        (id, &url, now_ms()),
    )?;
    get_job(conn, id)
}

const SUGGESTIONS: usize = 5;

/// Title words dropped from a karaoke title to search its official clip (besides KARAOKE_WORDS).
const EXTRA_WORDS: &[&str] = &[
    "version",
    "versão",
    "versao",
    "letra",
    "lyrics",
    "com letra",
];

/// SPEC-016 R4: "<title without karaoke words> clipe oficial". Brackets and separators go too.
fn suggestion_query(title: &str) -> String {
    let mut words: Vec<String> = title
        .split_whitespace()
        .map(|w| {
            w.chars()
                .filter(|c| !"()[]{}|".contains(*c))
                .collect::<String>()
        })
        .filter(|w| !w.is_empty() && !w.chars().all(|c| matches!(c, '-' | '–' | '—' | '/' | ':')))
        .collect();
    let phrases: Vec<Vec<String>> = youtube::KARAOKE_WORDS
        .iter()
        .chain(EXTRA_WORDS)
        .map(|p| p.split(' ').map(str::to_owned).collect())
        .collect();
    let mut i = 0;
    while i < words.len() {
        let hit = phrases.iter().find(|p| {
            p.len() <= words.len() - i
                && p.iter()
                    .zip(&words[i..])
                    .all(|(a, b)| b.to_lowercase() == *a)
        });
        match hit {
            Some(p) => {
                words.drain(i..i + p.len());
            }
            None => i += 1,
        }
    }
    let base: String = words.join(" ").chars().take(80).collect();
    let base = if base.trim().is_empty() {
        title.trim().chars().take(80).collect()
    } else {
        base
    };
    format!("{} clipe oficial", base.trim())
}

/// Up to 5 candidates for the official clip of a karaoke video (karaoke-looking results
/// filtered out). Err like `youtube::search`.
pub fn suggest_original_clips(tools: &Tools, title: &str) -> AppResult<Vec<YoutubeResult>> {
    let found = youtube::search(tools, &suggestion_query(title), youtube::SEARCH_LIMIT)?;
    Ok(found
        .into_iter()
        .filter(|r| !r.looks_karaoke)
        .take(SUGGESTIONS)
        .collect())
}

/// IPC commands (names = ipc.ts).
pub mod cmd {
    use super::*;

    #[tauri::command]
    pub async fn suggest_original_clips(
        app: AppHandle,
        job_id: i64,
    ) -> AppResult<Vec<YoutubeResult>> {
        let title = get_job(&lock(app.state::<AppState>().db()?), job_id)?.title;
        let tools = installed(&app)?;
        blocking(move || super::suggest_original_clips(&tools, &title)).await
    }
}

/// Wake-up flag for the worker: set by `wake`, consumed by `JobSignal::wait`.
#[derive(Default)]
pub struct JobSignal {
    pending: Mutex<bool>,
    cv: Condvar,
}

impl JobSignal {
    pub fn notify(&self) {
        *lock(&self.pending) = true;
        self.cv.notify_one();
    }

    /// Blocks until notified or `timeout`; true when there was a wake-up. Wake-ups that came
    /// while the worker was busy are not lost: the flag stays set until the next wait.
    pub fn wait(&self, timeout: Duration) -> bool {
        let guard = lock(&self.pending);
        let (mut pending, _) = self
            .cv
            .wait_timeout_while(guard, timeout, |p| !*p)
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        std::mem::take(&mut *pending)
    }
}

/// Wakes the worker (new job, chosen clip, retry).
pub fn wake(app: &AppHandle) {
    app.state::<JobSignal>().notify();
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "https://www.youtube.com/watch?v=abcdefghijk";
    const CLIP: &str = "https://www.youtube.com/watch?v=CLIPclip123";

    fn db() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(&dir.path().join("t.db")).unwrap();
        (dir, conn)
    }

    #[test]
    fn create_is_idempotent_per_video() {
        let (_d, conn) = db();
        let a = create_job(
            &conn,
            "https://youtu.be/abcdefghijk?t=3",
            "  Música  ",
            None,
        )
        .unwrap();
        assert_eq!(
            (a.source_url.as_str(), a.title.as_str(), a.status),
            (URL, "Música", JobStatus::Waiting)
        );
        assert_eq!(
            (&a.stage, a.fraction, &a.song_id, &a.message),
            (&None, 0.0, &None, &None)
        );
        let b = create_job(&conn, URL, "Outro título", Some(CLIP)).unwrap();
        assert_eq!(a, b, "same video → existing job, unchanged");
        let c = create_job(&conn, "https://youtu.be/zzzzzzzzzzz", "", None).unwrap();
        assert_ne!(c.id, a.id);
        assert_eq!(c.title, "https://www.youtube.com/watch?v=zzzzzzzzzzz");
        assert_eq!(get_job(&conn, a.id).unwrap(), a);
        assert_eq!(get_job(&conn, 999).unwrap_err().code, "not_found");
    }

    #[test]
    fn readding_a_deleted_song_downloads_again() {
        let (d, conn) = db();
        let file = d.path().join("s.mp4");
        std::fs::write(&file, b"video").unwrap();
        conn.execute(
            "INSERT INTO songs (id, path, file_name, title, extension, size_bytes, modified_ms, added_ms, updated_ms, source_url)
             VALUES ('s1', ?1, 's.mp4', 's', 'mp4', 5, 0, 0, 0, ?2)",
            (file.to_str().unwrap(), URL),
        )
        .unwrap();
        let j = create_job(&conn, URL, "t", None).unwrap();
        conn.execute(
            "UPDATE song_jobs SET status = 'ready', song_id = 's1', fraction = 1 WHERE id = ?1",
            [j.id],
        )
        .unwrap();
        let again = create_job(&conn, URL, "t", None).unwrap();
        assert_eq!(
            (again.status, again.song_id.as_deref()),
            (JobStatus::Ready, Some("s1")),
            "file there → no new download"
        );

        // Deleted while the app was closed: the scan has not marked it yet.
        std::fs::remove_file(&file).unwrap();
        let again = create_job(&conn, URL, "t", None).unwrap();
        assert_eq!(
            (again.id, again.status, again.song_id, again.fraction),
            (j.id, JobStatus::Waiting, None, 0.0)
        );

        // Marked unavailable by the scan, file back on disk: still unavailable → download.
        std::fs::write(&file, b"video").unwrap();
        conn.execute("UPDATE songs SET available = 0 WHERE id = 's1'", [])
            .unwrap();
        conn.execute(
            "UPDATE song_jobs SET status = 'no_reference', song_id = 's1' WHERE id = ?1",
            [j.id],
        )
        .unwrap();
        assert_eq!(
            create_job(&conn, URL, "t", None).unwrap().status,
            JobStatus::Waiting
        );

        // Never touched while the worker is on it.
        conn.execute(
            "UPDATE song_jobs SET status = 'preparing', song_id = 's1' WHERE id = ?1",
            [j.id],
        )
        .unwrap();
        assert_eq!(
            create_job(&conn, URL, "t", None).unwrap().status,
            JobStatus::Preparing
        );
    }

    #[test]
    fn create_validates_urls() {
        let (_d, conn) = db();
        for (src, orig) in [
            ("https://evil.com/watch?v=abcdefghijk", None),
            (URL, Some("https://evil.com/x")),
            (URL, Some(URL)),
        ] {
            assert_eq!(
                create_job(&conn, src, "t", orig).unwrap_err().code,
                "invalid_input"
            );
        }
        let j = create_job(&conn, URL, "t", Some("youtu.be/CLIPclip123")).unwrap();
        assert_eq!(j.original_url.as_deref(), Some(CLIP));
    }

    #[test]
    fn choose_original_resets_to_waiting() {
        let (_d, conn) = db();
        let j = create_job(&conn, URL, "t", None).unwrap();
        for (status, stage, msg) in [
            ("needs_original", None, None),
            ("no_reference", None, Some("outro tom")),
            ("ready", None, None),
            ("failed", Some("download"), Some("erro")),
        ] {
            conn.execute(
                "UPDATE song_jobs SET status = ?2, stage = ?3, fraction = 0.5, message = ?4 WHERE id = ?1",
                (j.id, status, stage, msg),
            )
            .unwrap();
            let c = choose_original(&conn, j.id, "https://youtu.be/CLIPclip123").unwrap();
            assert_eq!(c.original_url.as_deref(), Some(CLIP));
            assert_eq!(
                (c.status, c.stage, c.fraction, c.message),
                (JobStatus::Waiting, None, 0.0, None),
                "{status}"
            );
        }
        for status in ["downloading", "preparing"] {
            conn.execute(
                "UPDATE song_jobs SET status = ?2 WHERE id = ?1",
                (j.id, status),
            )
            .unwrap();
            assert_eq!(choose_original(&conn, j.id, CLIP).unwrap_err().code, "busy");
        }
        conn.execute(
            "UPDATE song_jobs SET status = 'needs_original' WHERE id = ?1",
            [j.id],
        )
        .unwrap();
        assert_eq!(
            choose_original(&conn, j.id, URL).unwrap_err().code,
            "invalid_input"
        );
        assert_eq!(
            choose_original(&conn, j.id, "x").unwrap_err().code,
            "invalid_input"
        );
        assert_eq!(
            choose_original(&conn, 999, CLIP).unwrap_err().code,
            "not_found"
        );
    }

    #[test]
    fn status_roundtrips_db_and_ipc_names() {
        for (s, db, ipc) in [
            (JobStatus::Waiting, "waiting", "waiting"),
            (JobStatus::Downloading, "downloading", "downloading"),
            (JobStatus::NeedsOriginal, "needs_original", "needsOriginal"),
            (JobStatus::Preparing, "preparing", "preparing"),
            (JobStatus::Ready, "ready", "ready"),
            (JobStatus::NoReference, "no_reference", "noReference"),
            (JobStatus::Failed, "failed", "failed"),
        ] {
            assert_eq!(s.as_db(), db);
            assert_eq!(JobStatus::from_db(db), Some(s));
            assert_eq!(serde_json::to_value(s).unwrap(), ipc);
        }
        // The CHECK constraint of migration 004 accepts every db name.
        let (_d, conn) = db();
        let j = create_job(&conn, URL, "t", None).unwrap();
        for db in [
            "waiting",
            "downloading",
            "needs_original",
            "preparing",
            "ready",
            "no_reference",
            "failed",
        ] {
            conn.execute("UPDATE song_jobs SET status = ?2 WHERE id = ?1", (j.id, db))
                .unwrap();
            assert_eq!(get_job(&conn, j.id).unwrap().status.as_db(), db);
        }
        let json = serde_json::to_value(get_job(&conn, j.id).unwrap()).unwrap();
        for key in [
            "sourceUrl",
            "originalUrl",
            "songId",
            "stage",
            "fraction",
            "message",
        ] {
            assert!(json.get(key).is_some(), "{key}");
        }
    }

    #[test]
    fn stage_names_match_ipc() {
        for s in STAGES {
            assert_eq!(serde_json::to_value(s).unwrap(), stage_db(s));
            assert_eq!(stage_from_db(stage_db(s)), Some(s));
        }
        let (_d, conn) = db();
        let j = create_job(&conn, URL, "t", None).unwrap();
        conn.execute("UPDATE song_jobs SET stage = 'align' WHERE id = ?1", [j.id])
            .unwrap();
        assert_eq!(get_job(&conn, j.id).unwrap().stage, Some(JobStage::Align));
    }

    #[test]
    fn suggestion_query_strips_karaoke_words() {
        for (title, want) in [
            ("Canção Teste - Karaokê", "Canção Teste clipe oficial"),
            (
                "Canção Teste (Karaoke Version)",
                "Canção Teste clipe oficial",
            ),
            (
                "[PLAYBACK] Banda X – Música Y | Sem Voz",
                "Banda X Música Y clipe oficial",
            ),
            ("Música Instrumental com letra", "Música clipe oficial"),
            ("Karaokê", "Karaokê clipe oficial"),
        ] {
            assert_eq!(suggestion_query(title), want, "{title}");
        }
        let long = suggestion_query(&"a".repeat(300));
        assert!(long.chars().count() <= 100, "fits the search limit");
    }

    #[test]
    fn signal_keeps_wakeups_until_consumed() {
        let s = std::sync::Arc::new(JobSignal::default());
        assert!(!s.wait(Duration::from_millis(10)), "nothing pending");
        s.notify();
        assert!(s.wait(Duration::from_secs(5)), "notified before waiting");
        assert!(!s.wait(Duration::from_millis(10)), "consumed");
        let s2 = s.clone();
        let t = std::thread::spawn(move || s2.wait(Duration::from_secs(5)));
        std::thread::sleep(Duration::from_millis(50));
        s.notify();
        assert!(t.join().unwrap(), "wakes a waiting worker");
    }
}
