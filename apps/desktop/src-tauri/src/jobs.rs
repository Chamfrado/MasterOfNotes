//! Preparation jobs for songs from YouTube links (SPEC-016): one row per video in `song_jobs`,
//! processed one at a time by a background worker woken through `JobSignal`.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use rusqlite::{Connection, OptionalExtension};
use scoring_engine::Note;
use serde::Serialize;
use song_analysis::AnalysisError;
use tauri::{AppHandle, Emitter, Manager};

use crate::analysis::{self, AnalysisState};
use crate::commands::{AppState, blocking};
use crate::db::now_ms;
use crate::error::{AppError, AppResult};
use crate::library::{self, LibraryChange, Song, lock};
use crate::live::{self, LiveState};
use crate::prepare::{self, JobStage, Prepared};
use crate::tools::{self, Tools, installed};
use crate::youtube::{self, VideoMeta, YoutubeResult, normalize_url};
use crate::{lyrics, reference, settings, speech_model};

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

    /// `choose_original` accepts a clip only here: a job not started yet (the clip is picked
    /// right after adding the link), a karaoke waiting for one, or one whose clip did not
    /// match. Never `ready`: its reference may be validated (QA M2).
    pub fn accepts_original(self) -> bool {
        matches!(
            self,
            Self::Waiting | Self::NeedsOriginal | Self::NoReference
        )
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
        JobStage::Lyrics => "lyrics",
        JobStage::Align => "align",
        JobStage::Remux => "remux",
    }
}

const STAGES: [JobStage; 7] = [
    JobStage::Download,
    JobStage::Decode,
    JobStage::Separate,
    JobStage::Transcribe,
    JobStage::Lyrics,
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
    // A ready job keeps its reference (possibly validated by the user): never redone from
    // a clip sent later, e.g. from a phone (QA M2).
    if !job.status.accepts_original() {
        return Err(AppError::invalid_input(match job.status {
            JobStatus::Ready => "Esta música já está pronta; o clipe não pode ser trocado.",
            _ => "O preparo desta música falhou. Use \"Tentar de novo\" antes de trocar o clipe.",
        }));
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

/// All jobs, newest first.
pub fn list_jobs(conn: &Connection) -> AppResult<Vec<SongJob>> {
    let mut stmt = conn.prepare(&format!("{JOB_SELECT} ORDER BY created_ms DESC, id DESC"))?;
    let jobs = stmt.query_map([], job_row)?.collect::<Result<_, _>>()?;
    Ok(jobs)
}

/// "Tentar de novo" (R8): a failed job, or one left without a reference, goes back to waiting.
pub fn retry(conn: &Connection, id: i64) -> AppResult<SongJob> {
    let job = get_job(conn, id)?;
    if !matches!(job.status, JobStatus::Failed | JobStatus::NoReference) {
        return Err(AppError::invalid_input(
            "Só dá para tentar de novo um preparo que falhou ou ficou sem referência.",
        ));
    }
    set_state(conn, id, JobStatus::Waiting, None, None)?;
    get_job(conn, id)
}

/// IPC commands (names = ipc.ts). Every change emits `queue://changed` and wakes the worker.
pub mod cmd {
    use super::*;

    fn changed(app: &AppHandle, job: SongJob) -> SongJob {
        wake(app);
        emit_changed(app);
        job
    }

    #[tauri::command]
    pub async fn add_youtube_song(
        app: AppHandle,
        url: String,
        original_url: Option<String>,
        title: Option<String>,
    ) -> AppResult<SongJob> {
        let state = app.state::<AppState>();
        let job = {
            let conn = lock(state.db()?);
            let original = original_url.as_deref().map(str::trim);
            // Display only until the metadata arrives (B5: never a file name or argument).
            let job = create_job(&conn, &url, title.as_deref().unwrap_or(""), original)?;
            // Same rule as the queue: a clip given now is applied when the job has none yet.
            match original {
                Some(clip) if job.original_url.is_none() && job.status.accepts_original() => {
                    choose_original(&conn, job.id, clip)?
                }
                _ => job,
            }
        };
        Ok(changed(&app, job))
    }

    #[tauri::command]
    pub async fn list_song_jobs(app: AppHandle) -> AppResult<Vec<SongJob>> {
        list_jobs(&lock(app.state::<AppState>().db()?))
    }

    #[tauri::command]
    pub async fn suggest_original_clips(
        app: AppHandle,
        job_id: i64,
    ) -> AppResult<Vec<YoutubeResult>> {
        let title = get_job(&lock(app.state::<AppState>().db()?), job_id)?.title;
        let tools = installed(&app)?;
        blocking(move || super::suggest_original_clips(&tools, &title)).await
    }

    #[tauri::command]
    pub async fn choose_original_clip(
        app: AppHandle,
        job_id: i64,
        url: String,
    ) -> AppResult<SongJob> {
        let job = choose_original(&lock(app.state::<AppState>().db()?), job_id, &url)?;
        Ok(changed(&app, job))
    }

    #[tauri::command]
    pub async fn retry_song_job(app: AppHandle, job_id: i64) -> AppResult<SongJob> {
        let job = retry(&lock(app.state::<AppState>().db()?), job_id)?;
        Ok(changed(&app, job))
    }
}

pub fn emit_changed(app: &AppHandle) {
    if let Err(e) = app.emit("queue://changed", ()) {
        log::warn!("emit queue://changed: {e}");
    }
}

fn set_state(
    conn: &Connection,
    id: i64,
    status: JobStatus,
    stage: Option<JobStage>,
    message: Option<&str>,
) -> AppResult<()> {
    conn.execute(
        "UPDATE song_jobs SET status = ?2, stage = ?3, fraction = 0, message = ?4, updated_ms = ?5
         WHERE id = ?1",
        (id, status.as_db(), stage.map(stage_db), message, now_ms()),
    )?;
    Ok(())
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

// ---------- worker (one job at a time, background thread) ----------

const MSG_NO_MODEL: &str = "Instale o modelo de separação em Ajustes para preparar a referência.";
const MSG_NEEDS_ORIGINAL: &str =
    "Este vídeo é de karaokê (sem voz). Escolha o videoclipe oficial para gerar a referência.";
const MSG_ONLY_INSTRUMENTAL: &str = "A voz deste vídeo não rendeu uma referência, e a biblioteca guarda só o instrumental. Escolha o videoclipe oficial para gerar a referência, ou use Gravar cantando.";
const MSG_MISMATCH: &str = "O karaokê parece estar em outro tom ou andamento que o clipe. Escolha outro clipe ou use Gravar cantando.";
const MSG_CLIP_NO_VOICE: &str =
    "Não encontramos uma voz clara no clipe escolhido. Escolha outro clipe ou use Gravar cantando.";

/// Starts the worker thread (once, at setup).
pub fn start_worker(app: &AppHandle) {
    let app = app.clone();
    if let Err(e) = std::thread::Builder::new()
        .name("song-jobs".into())
        .spawn(move || worker(&app))
    {
        log::error!("song jobs worker not started: {e}");
    }
}

fn downloads_dir(app: &AppHandle) -> AppResult<PathBuf> {
    app.path()
        .app_data_dir()
        .map(|d| d.join("downloads"))
        .map_err(|e| AppError::new("io", format!("Pasta de dados indisponível: {e}")))
}

/// R2: jobs cut by closing the app go back to waiting; every temporary is deleted.
fn resume(conn: &Connection, downloads: &Path) -> AppResult<usize> {
    let n = conn.execute(
        "UPDATE song_jobs SET status = 'waiting', stage = NULL, fraction = 0, updated_ms = ?1
         WHERE status IN ('downloading', 'preparing')",
        [now_ms()],
    )?;
    // QA I2: a copy across volumes cut by closing the app leaves `<library>/YouTube/*.part`.
    if let Some(root) = settings::load(conn)?.library_folder {
        remove_part_files(&Path::new(&root).join(library::YOUTUBE_DIR));
    }
    match std::fs::remove_dir_all(downloads) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(n),
    }
}

/// Deletes the `*.part` files directly in `dir` (nothing else, no subfolders, no links).
fn remove_part_files(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let is_part = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("part"));
        if is_part && entry.file_type().is_ok_and(|t| t.is_file()) {
            match std::fs::remove_file(&path) {
                Ok(()) => log::info!("removed partial copy {}", path.display()),
                Err(e) => log::warn!("partial copy {}: {e}", path.display()),
            }
        }
    }
}

/// R2: waiting jobs of queued items in the active queue session first, in queue order; then
/// the others by creation.
fn next_job(conn: &Connection) -> AppResult<Option<SongJob>> {
    conn.query_row(
        &format!(
            "{JOB_SELECT} WHERE status = 'waiting'
             ORDER BY (SELECT MIN(q.position) FROM queue_items q
                       JOIN game_sessions g ON g.id = q.session_id
                       WHERE q.job_id = song_jobs.id AND q.status = 'queued'
                         AND g.mode = 'queue' AND g.status = 'active') IS NULL,
                      (SELECT MIN(q.position) FROM queue_items q
                       JOIN game_sessions g ON g.id = q.session_id
                       WHERE q.job_id = song_jobs.id AND q.status = 'queued'
                         AND g.mode = 'queue' AND g.status = 'active'),
                      created_ms, id
             LIMIT 1"
        ),
        [],
        job_row,
    )
    .optional()
    .map_err(Into::into)
}

fn worker(app: &AppHandle) {
    let state = app.state::<AppState>();
    let (Ok(db), Ok(downloads)) = (state.db(), downloads_dir(app)) else {
        log::warn!("song jobs worker: no database/app data, not running");
        return;
    };
    match resume(&lock(db), &downloads) {
        Ok(0) => {}
        Ok(n) => {
            log::info!("song jobs: {n} interrupted job(s) back to waiting");
            emit_changed(app);
        }
        Err(e) => log::warn!("song jobs resume: {e}"),
    }
    let signal = app.state::<JobSignal>();
    loop {
        let next = next_job(&lock(db));
        match next {
            Ok(Some(job)) => run_job(app, db, &downloads, &job),
            Ok(None) => {
                signal.wait(Duration::from_secs(300));
            }
            Err(e) => {
                log::error!("song jobs: {e}");
                signal.wait(Duration::from_secs(60));
            }
        }
    }
}

/// One job's state writer: status/progress into the row + `queue://changed`.
struct Ctx<'a> {
    app: &'a AppHandle,
    db: &'a Mutex<Connection>,
    id: i64,
    // ponytail: no per-job cancel in the contract; closing the app ends the processes.
    cancel: AtomicBool,
    last: Cell<(Option<JobStage>, f32)>,
    /// Separated voice (mono 44.1 kHz) kept by a `Voice` preparation for the lyrics step
    /// (SPEC-018 R4); taken and dropped there. Memory only.
    vocals: Cell<Option<Vec<f32>>>,
}

impl Ctx<'_> {
    /// SPEC-020 R2: the separated voice becomes the song's guide vocal (`offset_ms` = video time
    /// of its first sample). Outside the database lock; a failure is only logged, never the job's.
    fn save_guide(&self, song_id: &str, vocals: &[f32], offset_ms: i32) {
        match crate::guide::save(self.app, song_id, vocals, offset_ms) {
            Ok(()) => log::info!("job {}: guide vocal saved for {song_id}", self.id),
            Err(e) => log::warn!("job {}: guide vocal of {song_id} not saved: {e}", self.id),
        }
    }

    fn status(
        &self,
        status: JobStatus,
        stage: Option<JobStage>,
        msg: Option<&str>,
    ) -> AppResult<()> {
        set_state(&lock(self.db), self.id, status, stage, msg)?;
        self.last.set((stage, 0.0));
        emit_changed(self.app);
        Ok(())
    }

    /// Throttled: a new stage, or at least 2% more.
    fn progress(&self, stage: JobStage, fraction: f32) {
        let (last_stage, last) = self.last.get();
        if last_stage == Some(stage) && fraction - last < 0.02 && fraction < 1.0 {
            return;
        }
        self.last.set((Some(stage), fraction));
        let r = lock(self.db).execute(
            "UPDATE song_jobs SET stage = ?2, fraction = ?3, updated_ms = ?4 WHERE id = ?1",
            (
                self.id,
                stage_db(stage),
                f64::from(fraction.clamp(0.0, 1.0)),
                now_ms(),
            ),
        );
        match r {
            Ok(_) => emit_changed(self.app),
            Err(e) => log::warn!("job {} progress: {e}", self.id),
        }
    }

    /// Moves the file into the library (with its source URL) and links it to the job.
    fn add_song(
        &self,
        root: &Path,
        file: &Path,
        meta: &VideoMeta,
        source_url: &str,
    ) -> AppResult<Song> {
        let song = youtube::add_to_library(self.db, root, file, meta, source_url)?;
        lock(self.db).execute(
            "UPDATE song_jobs SET song_id = ?2, title = ?3, updated_ms = ?4 WHERE id = ?1",
            (self.id, &song.id, &meta.title, now_ms()),
        )?;
        let change = LibraryChange {
            added: vec![song.id.clone()],
            ..Default::default()
        };
        if let Err(e) = self.app.emit("library://changed", &change) {
            log::warn!("emit library://changed: {e}");
        }
        Ok(song)
    }

    /// Saves the generated reference (offset + clip URL for a karaoke): the job's outcome.
    fn store_reference(
        &self,
        song: &Song,
        notes: Vec<Note>,
        voice_level_db: f32,
        clip: Option<(i32, &str)>,
    ) -> AppResult<Outcome> {
        save_reference(&mut lock(self.db), &song.id, notes, voice_level_db, clip)
    }

    /// Runs `f` holding the analysis slot shared with manual generation (R2): waits while a
    /// manual generation runs.
    fn analysis<T>(&self, f: impl FnOnce() -> Result<T, AnalysisError>) -> AppResult<T> {
        let state = self.app.state::<AnalysisState>();
        let _slot = loop {
            match state.acquire(Duration::ZERO) {
                Ok(slot) => break slot,
                Err(_) => std::thread::sleep(Duration::from_secs(1)),
            }
        };
        f().map_err(analysis::analysis_err)
    }
}

fn run_job(app: &AppHandle, db: &Mutex<Connection>, downloads: &Path, job: &SongJob) {
    let ctx = Ctx {
        app,
        db,
        id: job.id,
        cancel: AtomicBool::new(false),
        last: Cell::new((None, 0.0)),
        vocals: Cell::new(None),
    };
    let tmp = downloads.join(job.id.to_string());
    // B1: install/update/remove of the tools waits for this job, and this job for them.
    let _in_use = loop {
        match tools::ToolsInUse::acquire() {
            Ok(guard) => break guard,
            Err(_) => std::thread::sleep(Duration::from_secs(1)),
        }
    };
    // QA B5: the row may have changed while waiting; work from the current one.
    let job = match get_job(&lock(db), job.id) {
        Ok(current) if current.status == JobStatus::Waiting => current,
        Ok(current) => {
            log::info!("job {} is {:?} now; skipped", job.id, current.status);
            return;
        }
        Err(e) => {
            log::warn!("job {}: {e}", job.id);
            return;
        }
    };
    let job = &job;
    let started = Instant::now();
    let result = prepare_job(&ctx, job, &tmp);
    if let Err(e) = std::fs::remove_dir_all(&tmp)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        log::warn!("job {} temporaries: {e}", job.id);
    }
    let result = result.and_then(|(status, message)| {
        lyrics_step(&ctx, job.id);
        ctx.status(status, None, message.as_deref())
    });
    match result {
        Ok(()) => log::info!("job {} done in {:?}", job.id, started.elapsed()),
        Err(e) => {
            log::warn!("job {} ({}) failed: {e}", job.id, job.source_url);
            if let Err(e) = ctx.status(JobStatus::Failed, None, Some(&e.message)) {
                log::error!("job {}: {e}", job.id);
            }
        }
    }
}

/// Stores a generated reference for `song_id` (with the clip's offset and URL for a karaoke)
/// and returns the job's final status and message. A reference the user validated is never
/// replaced: the song stays competitive (QA M2).
fn save_reference(
    conn: &mut Connection,
    song_id: &str,
    notes: Vec<Note>,
    voice_level_db: f32,
    clip: Option<(i32, &str)>,
) -> AppResult<(JobStatus, Option<String>)> {
    if has_validated_reference(conn, song_id)? {
        log::info!("song {song_id} keeps its validated reference");
        return Ok((JobStatus::Ready, None));
    }
    let (saved, reason) = analysis::store_generated(conn, song_id, notes, voice_level_db)?;
    let Some(saved) = saved else {
        return Ok((JobStatus::NoReference, reason));
    };
    if let Some((offset_ms, _)) = clip {
        reference::set_offset(conn, saved.id, offset_ms)?;
    }
    conn.execute(
        "UPDATE songs SET reference_source_url = ?2, updated_ms = ?3 WHERE id = ?1",
        (song_id, clip.map(|(_, url)| url), now_ms()),
    )?;
    Ok((JobStatus::Ready, None))
}

fn has_validated_reference(conn: &Connection, song_id: &str) -> AppResult<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM melody_references
         WHERE song_id = ?1 AND active = 1 AND status = 'validated')",
        [song_id],
        |r| r.get(0),
    )?)
}

/// A song already in the library keeps its reference on a re-run (resume, retry) when it was
/// validated (QA M2) or, with no clip to align, when it has one at all: the job was cut after
/// storing it (lyrics, guide), and the file of a song that had a voice is its instrumental,
/// which separated again gives "karaokê (sem voz)" or a junk guide.
fn reference_kept(conn: &Connection, song_id: &str, with_clip: bool) -> AppResult<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM melody_references
         WHERE song_id = ?1 AND active = 1 AND (status = 'validated' OR NOT ?2))",
        (song_id, with_clip),
        |r| r.get(0),
    )?)
}

fn mono(left: &[f32], right: &[f32]) -> Vec<f32> {
    left.iter().zip(right).map(|(l, r)| 0.5 * (l + r)).collect()
}

/// Final status + message of a job.
type Outcome = (JobStatus, Option<String>);

/// A song with a guide vocal had its voice separated from its own video: its library file is
/// the instrumental (the voice path). Without a clip, separating it again only gives "karaokê
/// (sem voz)", so the job asks for the clip. ponytail: the guide is the only trace of that
/// path; a deleted guide falls back to separating the file.
fn only_instrumental(song: &Song, with_clip: bool) -> Option<Outcome> {
    (song.guide_offset_ms.is_some() && !with_clip)
        .then(|| done(JobStatus::NeedsOriginal, Some(MSG_ONLY_INSTRUMENTAL)))
}

fn done(status: JobStatus, message: Option<&str>) -> Outcome {
    (status, message.map(str::to_owned))
}

/// Lyrics from the voice in the background, the singer first (T-018-16b): skipped while a
/// live run with lyrics scoring (or its end-of-song analysis) needs the recognizer (QA #6:
/// waiting kept the song `preparing` and the worker busy), and stopped as soon as that
/// analysis asks for it (`preempt`). Skipped or preempted = Ok(None) and a log line, no
/// retry: "Gerar da voz" stays available.
#[allow(clippy::too_many_arguments)]
pub(crate) fn recognize_yielding(
    live: &LiveState,
    load: live::LoadRecognizer,
    model_id: &str,
    db: &Mutex<Connection>,
    song_id: &str,
    vocals: Vec<f32>,
    progress: &mut dyn FnMut(f32),
    job_cancel: &AtomicBool,
) -> AppResult<Option<lyrics::SongLyrics>> {
    if live.lyrics_busy() {
        log::info!("lyrics from the voice of {song_id}: skipped, the singer has the recognizer");
        return Ok(None);
    }
    let preempt = live.preempt_flag();
    // `transcribe` takes one flag: job cancel OR preempt, merged by a watcher.
    let stop = AtomicBool::new(false);
    let done = AtomicBool::new(false);
    /// Ends the watcher even if the recognizer panics (else `scope` would wait forever).
    struct Done<'a>(&'a AtomicBool);
    impl Drop for Done<'_> {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Release);
        }
    }
    let found = std::thread::scope(|s| {
        s.spawn(|| {
            while !done.load(Ordering::Acquire) {
                if job_cancel.load(Ordering::Relaxed) || preempt.load(Ordering::Acquire) {
                    stop.store(true, Ordering::Release);
                    return;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        });
        let _done = Done(&done);
        live::with_recognizer(live, load, model_id, |recognizer| {
            lyrics::recognize_and_store(db, song_id, vocals, recognizer, progress, &stop)
        })
    });
    match found.map_err(|e| AppError::new("analysis_failed", e))? {
        Err(e) if e.code == "cancelled" && !job_cancel.load(Ordering::Relaxed) => {
            log::info!("lyrics from the voice of {song_id}: yielded to the singer");
            Ok(None)
        }
        r => r,
    }
}

/// R4 (T-018-16): when LRCLIB gave nothing, the lyrics are recognized in the voice the
/// preparation separated (still in memory), with the installed speech model.
fn lyrics_step(ctx: &Ctx, job_id: i64) {
    // Taken here: whatever happens below, the voice is dropped at the end of this step.
    let vocals = ctx.vocals.take();
    let step = || -> AppResult<()> {
        let (song_id, song, online) = {
            let conn = lock(ctx.db);
            let Some(song_id) = get_job(&conn, job_id)?.song_id else {
                return Ok(());
            };
            if lyrics::active(&conn, &song_id)?.is_some() {
                return Ok(()); // the song has lyrics already: nothing to do
            }
            let song = library::get_song(&conn, &song_id)?;
            (song_id, song, settings::load(&conn)?.lyrics_online)
        };
        let speech = match &vocals {
            Some(_) => speech_model::installed_dir(ctx.app)?.map(|(_, m)| m),
            None => None,
        };
        if !online && speech.is_none() {
            return Ok(());
        }
        ctx.status(JobStatus::Preparing, Some(JobStage::Lyrics), None)?;
        if online {
            let client = tools::http_client()?;
            let found = tauri::async_runtime::block_on(lyrics::find_and_store(
                &client,
                lyrics::LRCLIB,
                ctx.db,
                &song_id,
                &song.title,
                song.artist.as_deref(),
            ));
            match found {
                Ok(Some(_)) => {
                    lyrics::emit_changed(ctx.app, &song_id);
                    return Ok(());
                }
                Ok(None) => {}
                Err(e) => log::info!("job {job_id}: no lyrics from LRCLIB ({e})"),
            }
        }
        let (Some(vocals), Some(speech)) = (vocals, speech) else {
            return Ok(());
        };
        let live = ctx.app.state::<LiveState>();
        let found = recognize_yielding(
            &live,
            &|id| live::load_recognizer(ctx.app, id),
            &speech.id,
            ctx.db,
            &song_id,
            vocals,
            &mut |f| ctx.progress(JobStage::Lyrics, f),
            &ctx.cancel,
        )?;
        if found.is_some() {
            lyrics::emit_changed(ctx.app, &song_id);
        }
        Ok(())
    };
    if let Err(e) = step() {
        log::info!("job {job_id}: no lyrics ({e})");
    }
}

/// SPEC-016 R3/R4 for one job: the final status, set by the caller.
fn prepare_job(ctx: &Ctx, job: &SongJob, tmp: &Path) -> AppResult<Outcome> {
    let tools = tools::installed(ctx.app)?;
    let root = settings::load(&lock(ctx.db))?
        .library_folder
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .ok_or_else(|| {
            AppError::new(
                "no_library_folder",
                "Escolha a pasta da biblioteca antes de adicionar músicas do YouTube.",
            )
        })?;
    std::fs::create_dir_all(tmp)?;
    let model = analysis::installed_model(ctx.app)?;
    let cancel = &ctx.cancel;
    // The library song of this job, when its file is still there (karaoke or retry).
    let song = job.song_id.as_deref().and_then(|id| {
        let song = library::get_song(&lock(ctx.db), id).ok()?;
        (song.available && Path::new(&song.path).is_file()).then_some(song)
    });
    if let Some(song) = &song
        && reference_kept(&lock(ctx.db), &song.id, job.original_url.is_some())?
    {
        log::info!("job {}: song {} keeps its reference", job.id, song.id);
        return Ok(done(JobStatus::Ready, None));
    }

    let (song, karaoke) = match (song, model.as_ref()) {
        // Nothing to prepare the reference with: the video as is (R3).
        (song, None) => {
            if song.is_none() {
                ctx.status(JobStatus::Downloading, Some(JobStage::Download), None)?;
                let (video, meta) = youtube::download_video(
                    &tools,
                    &job.source_url,
                    &tmp.join("video"),
                    &mut |f| ctx.progress(JobStage::Download, f),
                    cancel,
                )?;
                ctx.add_song(&root, &video, &meta, &job.source_url)?;
            }
            return Ok(done(JobStatus::NoReference, Some(MSG_NO_MODEL)));
        }
        // A song already in the library (karaoke waiting for its clip, or a retry).
        (Some(song), Some((model_path, model))) => {
            if let Some(outcome) = only_instrumental(&song, job.original_url.is_some()) {
                return Ok(outcome);
            }
            ctx.status(JobStatus::Preparing, Some(JobStage::Decode), None)?;
            let (l, r) = tools::decode_stereo_44k(&tools, Path::new(&song.path), cancel)?;
            if job.original_url.is_none() {
                // Kept as is earlier (e.g. no model then): reference only, the file stays.
                let prepared = ctx.analysis(|| {
                    prepare::prepare_song(
                        model_path,
                        model,
                        &l,
                        &r,
                        &mut |s, f| ctx.progress(s, f),
                        cancel,
                    )
                })?;
                return match prepared {
                    Prepared::Voice {
                        notes,
                        voice_level_db,
                        vocals,
                        ..
                    } => {
                        ctx.save_guide(&song.id, &vocals, 0);
                        ctx.vocals.set(Some(vocals));
                        ctx.store_reference(&song, notes, voice_level_db, None)
                    }
                    Prepared::NoVoice { .. } => {
                        Ok(done(JobStatus::NeedsOriginal, Some(MSG_NEEDS_ORIGINAL)))
                    }
                };
            }
            (song, mono(&l, &r))
        }
        // New video (R3/R4).
        (None, Some((model_path, model))) => {
            ctx.status(JobStatus::Downloading, Some(JobStage::Download), None)?;
            let (video, meta) = youtube::download_video(
                &tools,
                &job.source_url,
                &tmp.join("video"),
                &mut |f| ctx.progress(JobStage::Download, f),
                cancel,
            )?;
            ctx.status(JobStatus::Preparing, Some(JobStage::Decode), None)?;
            let (l, r) = tools::decode_stereo_44k(&tools, &video, cancel)?;
            let prepared = ctx.analysis(|| {
                prepare::prepare_song(
                    model_path,
                    model,
                    &l,
                    &r,
                    &mut |s, f| ctx.progress(s, f),
                    cancel,
                )
            })?;
            match prepared {
                Prepared::Voice {
                    notes,
                    voice_level_db,
                    left,
                    right,
                    vocals,
                } => {
                    drop((l, r));
                    ctx.progress(JobStage::Remux, 0.0);
                    let out = tmp.join("instrumental.mp4");
                    tools::remux_audio(&tools, &video, &left, &right, &out)?;
                    drop((left, right));
                    let song = ctx.add_song(&root, &out, &meta, &job.source_url)?;
                    ctx.save_guide(&song.id, &vocals, 0);
                    ctx.vocals.set(Some(vocals));
                    return ctx.store_reference(&song, notes, voice_level_db, None);
                }
                Prepared::NoVoice { .. } => {
                    let song = ctx.add_song(&root, &video, &meta, &job.source_url)?;
                    if job.original_url.is_none() {
                        return Ok(done(JobStatus::NeedsOriginal, Some(MSG_NEEDS_ORIGINAL)));
                    }
                    (song, mono(&l, &r))
                }
            }
        }
    };

    // Karaoke + official clip (R4): reference from the clip's voice, aligned to the karaoke.
    let (Some(clip_url), Some((model_path, model))) = (job.original_url.as_deref(), model.as_ref())
    else {
        return Ok(done(JobStatus::NeedsOriginal, Some(MSG_NEEDS_ORIGINAL)));
    };
    ctx.status(JobStatus::Downloading, Some(JobStage::Download), None)?;
    let audio = youtube::download_audio(
        &tools,
        clip_url,
        &tmp.join("clip"),
        &mut |f| ctx.progress(JobStage::Download, f),
        cancel,
    )?;
    ctx.status(JobStatus::Preparing, Some(JobStage::Decode), None)?;
    let (cl, cr) = tools::decode_stereo_44k(&tools, &audio, cancel)?;
    let clip = mono(&cl, &cr);
    drop((cl, cr));
    let found = ctx.analysis(|| {
        prepare::reference_from_clip(
            model_path,
            model,
            &clip,
            &karaoke,
            &mut |s, f| ctx.progress(s, f),
            cancel,
        )
    })?;
    match found {
        None => Ok(done(JobStatus::NoReference, Some(MSG_CLIP_NO_VOICE))),
        Some(c) if !prepare::clip_matches(c.confidence, c.offset_ms) => {
            log::info!(
                "job {}: clip confidence {:.2}, offset {} ms",
                job.id,
                c.confidence,
                c.offset_ms
            );
            Ok(done(JobStatus::NoReference, Some(MSG_MISMATCH)))
        }
        // Only an accepted clip: a rejected one's offset would put the guide out of sync.
        Some(c) => {
            ctx.save_guide(&song.id, &c.vocals, c.offset_ms);
            ctx.store_reference(
                &song,
                c.notes,
                c.voice_level_db,
                Some((c.offset_ms, clip_url)),
            )
        }
    }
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
            ("waiting", None::<&str>, None),
            ("needs_original", None, None),
            ("no_reference", None, Some("outro tom")),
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
        // QA M2: a ready job (maybe validated by the user) never goes back to waiting.
        for status in ["ready", "failed"] {
            set(&conn, j.id, status);
            let err = choose_original(&conn, j.id, CLIP).unwrap_err();
            assert_eq!(err.code, "invalid_input", "{status}");
            assert_eq!(
                get_job(&conn, j.id).unwrap().status.as_db(),
                status,
                "unchanged"
            );
            if status == "ready" {
                assert!(err.message.contains("já está pronta"));
            }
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

    fn job(conn: &Connection, id: &str) -> SongJob {
        create_job(conn, &format!("https://youtu.be/{id}"), id, None).unwrap()
    }

    fn set(conn: &Connection, id: i64, status: &str) {
        conn.execute(
            "UPDATE song_jobs SET status = ?2 WHERE id = ?1",
            (id, status),
        )
        .unwrap();
    }

    #[test]
    fn next_job_follows_the_active_queue_then_creation() {
        let (_d, conn) = db();
        let [a, b, c, d] =
            ["aaaaaaaaaaa", "bbbbbbbbbbb", "ccccccccccc", "ddddddddddd"].map(|i| job(&conn, i));
        let next = || next_job(&conn).unwrap().map(|j| j.id);
        assert_eq!(next(), Some(a.id), "no queue: by creation");

        let session = |mode: &str, status: &str| -> i64 {
            conn.execute(
                "INSERT INTO game_sessions (mode, status, started_ms) VALUES (?1, ?2, 0)",
                (mode, status),
            )
            .unwrap();
            conn.last_insert_rowid()
        };
        let item = |session: i64, pos: i64, job: i64, status: &str| {
            conn.execute(
                "INSERT INTO queue_items (session_id, position, job_id, singer_name, status, created_ms)
                 VALUES (?1, ?2, ?3, 'Ana', ?4, 0)",
                (session, pos, job, status),
            )
            .unwrap();
        };
        let old = session("queue", "completed");
        item(old, 1, b.id, "queued");
        assert_eq!(next(), Some(a.id), "ended queue session does not count");
        let q = session("queue", "active");
        item(q, 1, d.id, "done");
        item(q, 2, c.id, "queued");
        item(q, 3, d.id, "queued");
        assert_eq!(next(), Some(c.id), "first queued item of the active queue");
        set(&conn, c.id, "ready");
        assert_eq!(next(), Some(d.id));
        set(&conn, d.id, "preparing");
        assert_eq!(next(), Some(a.id), "then the others by creation");
        for j in [a.id, b.id] {
            set(&conn, j, "failed");
        }
        assert_eq!(next(), None);
    }

    #[test]
    fn resume_puts_interrupted_jobs_back_and_clears_temporaries() {
        let (dir, conn) = db();
        let [a, b, c] = ["aaaaaaaaaaa", "bbbbbbbbbbb", "ccccccccccc"].map(|i| job(&conn, i));
        set(&conn, a.id, "downloading");
        set(&conn, b.id, "preparing");
        set(&conn, c.id, "needs_original");
        conn.execute(
            "UPDATE song_jobs SET stage = 'separate', fraction = 0.4 WHERE id = ?1",
            [b.id],
        )
        .unwrap();
        let downloads = dir.path().join("downloads");
        std::fs::create_dir_all(downloads.join("2")).unwrap();
        std::fs::write(downloads.join("2").join("video.mp4.part"), b"half").unwrap();

        assert_eq!(resume(&conn, &downloads).unwrap(), 2);
        assert!(!downloads.exists());
        let b = get_job(&conn, b.id).unwrap();
        assert_eq!(
            (b.status, b.stage, b.fraction),
            (JobStatus::Waiting, None, 0.0)
        );
        assert_eq!(get_job(&conn, a.id).unwrap().status, JobStatus::Waiting);
        assert_eq!(
            get_job(&conn, c.id).unwrap().status,
            JobStatus::NeedsOriginal
        );
        assert_eq!(
            resume(&conn, &downloads).unwrap(),
            0,
            "nothing left, no folder"
        );
    }

    #[test]
    fn retry_only_failed_or_without_reference() {
        let (_d, conn) = db();
        let j = job(&conn, "aaaaaaaaaaa");
        for status in ["failed", "no_reference"] {
            set_state(
                &conn,
                j.id,
                JobStatus::from_db(status).unwrap(),
                Some(JobStage::Download),
                Some("erro"),
            )
            .unwrap();
            let r = retry(&conn, j.id).unwrap();
            assert_eq!(
                (r.status, r.stage, r.message),
                (JobStatus::Waiting, None, None)
            );
        }
        for status in [
            "waiting",
            "downloading",
            "preparing",
            "ready",
            "needs_original",
        ] {
            set(&conn, j.id, status);
            assert_eq!(
                retry(&conn, j.id).unwrap_err().code,
                "invalid_input",
                "{status}"
            );
        }
        assert_eq!(retry(&conn, 999).unwrap_err().code, "not_found");
        let k = job(&conn, "bbbbbbbbbbb");
        let ids: Vec<i64> = list_jobs(&conn).unwrap().iter().map(|j| j.id).collect();
        assert_eq!(ids, vec![k.id, j.id], "newest first");
    }

    #[test]
    fn resume_removes_partial_library_copies_only() {
        let (dir, mut conn) = db();
        let root = dir.path().join("lib");
        let yt = root.join("YouTube");
        std::fs::create_dir_all(yt.join("sub")).unwrap();
        for f in [
            "YouTube/a [x].mp4.part",
            "YouTube/b.mp4",
            "YouTube/sub/c.part",
            "d.part",
        ] {
            std::fs::write(root.join(f), b"x").unwrap();
        }
        let mut patch = serde_json::Map::new();
        patch.insert("libraryFolder".into(), root.to_str().unwrap().into());
        settings::write(&mut conn, patch).unwrap();

        resume(&conn, &dir.path().join("downloads")).unwrap();
        assert!(!yt.join("a [x].mp4.part").exists(), "partial copy removed");
        for kept in ["YouTube/b.mp4", "YouTube/sub/c.part", "d.part"] {
            assert!(root.join(kept).exists(), "{kept} kept");
        }
    }

    #[test]
    fn validated_reference_is_detected() {
        let (_d, conn) = db();
        conn.execute(
            "INSERT INTO songs (id, path, file_name, title, extension, size_bytes, modified_ms, added_ms, updated_ms)
             VALUES ('s1', 'C:/x.mp4', 'x.mp4', 'x', 'mp4', 1, 0, 0, 0)",
            [],
        )
        .unwrap();
        let reference = |status: &str, active: bool| {
            conn.execute("UPDATE melody_references SET active = 0", [])
                .unwrap();
            conn.execute(
                "INSERT INTO melody_references (song_id, source, format_version, status, notes_json, active, created_ms, updated_ms)
                 VALUES ('s1', 'extracted', 1, ?1, '[]', ?2, 0, 0)",
                (status, active),
            )
            .unwrap();
        };
        assert!(
            !has_validated_reference(&conn, "s1").unwrap(),
            "no reference"
        );
        reference("experimental", true);
        assert!(!has_validated_reference(&conn, "s1").unwrap());
        reference("validated", true);
        assert!(has_validated_reference(&conn, "s1").unwrap());
        reference("experimental", true); // the validated one is now inactive
        assert!(!has_validated_reference(&conn, "s1").unwrap());
        assert!(!has_validated_reference(&conn, "other").unwrap());
    }

    #[test]
    fn retry_of_an_instrumental_asks_for_the_clip() {
        let (_d, conn) = db();
        conn.execute(
            "INSERT INTO songs (id, path, file_name, title, extension, size_bytes, modified_ms, added_ms, updated_ms)
             VALUES ('s1', 'C:/x.mp4', 'x.mp4', 'x', 'mp4', 1, 0, 0, 0)",
            [],
        )
        .unwrap();
        let song = || library::get_song(&conn, "s1").unwrap();
        // Kept as is (no model then, or a karaoke video): its file is prepared.
        assert_eq!(only_instrumental(&song(), false), None);
        // The voice path saved a guide and kept the instrumental: no new separation.
        conn.execute("UPDATE songs SET guide_offset_ms = 0", [])
            .unwrap();
        assert_eq!(
            only_instrumental(&song(), false),
            Some(done(JobStatus::NeedsOriginal, Some(MSG_ONLY_INSTRUMENTAL)))
        );
        // With a clip, the instrumental is the karaoke track to align: prepared.
        assert_eq!(only_instrumental(&song(), true), None);
    }

    #[test]
    fn rerun_without_a_clip_keeps_any_reference() {
        let (_d, conn) = db();
        conn.execute(
            "INSERT INTO songs (id, path, file_name, title, extension, size_bytes, modified_ms, added_ms, updated_ms)
             VALUES ('s1', 'C:/x.mp4', 'x.mp4', 'x', 'mp4', 1, 0, 0, 0)",
            [],
        )
        .unwrap();
        // No reference yet (kept as is earlier, without a model): prepared on the re-run.
        assert!(!reference_kept(&conn, "s1", false).unwrap());
        assert!(!reference_kept(&conn, "s1", true).unwrap());
        conn.execute(
            "INSERT INTO melody_references (song_id, source, format_version, status, notes_json, active, created_ms, updated_ms)
             VALUES ('s1', 'extracted', 1, 'experimental', '[]', 1, 0, 0)",
            [],
        )
        .unwrap();
        // Cut during the lyrics after the reference was stored: kept, not separated again.
        assert!(reference_kept(&conn, "s1", false).unwrap());
        // A clip chosen for alignment replaces an experimental reference.
        assert!(!reference_kept(&conn, "s1", true).unwrap());
        conn.execute("UPDATE melody_references SET status = 'validated'", [])
            .unwrap();
        assert!(reference_kept(&conn, "s1", true).unwrap());
    }

    fn notes(n: u32) -> Vec<Note> {
        (0..n)
            .map(|i| Note {
                start_ms: 1000 + i * 500,
                dur_ms: 400,
                midi: 60.0 + i as f32,
                lyric: None,
            })
            .collect()
    }

    /// (id, status, offset) of the active reference of s1.
    fn active(conn: &Connection) -> Option<(i64, String, i32)> {
        conn.query_row(
            "SELECT id, status, offset_ms FROM melody_references WHERE song_id = 's1' AND active = 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .unwrap()
    }

    #[test]
    fn worker_never_replaces_a_validated_reference() {
        let (_d, mut conn) = db();
        conn.execute(
            "INSERT INTO songs (id, path, file_name, title, extension, size_bytes, modified_ms, added_ms, updated_ms)
             VALUES ('s1', 'C:/x.mp4', 'x.mp4', 'x', 'mp4', 1, 0, 0, 0)",
            [],
        )
        .unwrap();
        // Karaoke + clip: experimental reference with the offset and the clip URL.
        let got = save_reference(&mut conn, "s1", notes(5), -12.0, Some((-1500, CLIP))).unwrap();
        assert_eq!(got, (JobStatus::Ready, None));
        let (first, status, offset) = active(&conn).unwrap();
        assert_eq!((status.as_str(), offset), ("experimental", -1500));
        let src: Option<String> = conn
            .query_row(
                "SELECT reference_source_url FROM songs WHERE id = 's1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(src.as_deref(), Some(CLIP));

        // Too few notes: nothing replaced, job without reference.
        let (status, msg) = save_reference(&mut conn, "s1", notes(1), -12.0, None).unwrap();
        assert_eq!(status, JobStatus::NoReference);
        assert!(msg.is_some());
        assert_eq!(active(&conn).unwrap().0, first);

        // The user validates it; a later preparation keeps it (song stays competitive).
        conn.execute(
            "UPDATE melody_references SET status = 'validated' WHERE id = ?1",
            [first],
        )
        .unwrap();
        let got = save_reference(
            &mut conn,
            "s1",
            notes(8),
            -12.0,
            Some((300, "https://www.youtube.com/watch?v=OTHERclip12")),
        )
        .unwrap();
        assert_eq!(got, (JobStatus::Ready, None));
        let (id, status, offset) = active(&conn).unwrap();
        assert_eq!((id, status.as_str(), offset), (first, "validated", -1500));
        let src: Option<String> = conn
            .query_row(
                "SELECT reference_source_url FROM songs WHERE id = 's1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(src.as_deref(), Some(CLIP), "clip URL unchanged");
    }

    #[test]
    fn mono_mix() {
        assert_eq!(
            mono(&[1.0, 0.0, -1.0], &[0.0, 1.0, -1.0]),
            vec![0.5, 0.5, -1.0]
        );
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
