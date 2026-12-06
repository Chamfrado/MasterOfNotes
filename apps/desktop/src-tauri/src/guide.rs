//! Guide vocal (SPEC-020, ADR-0008, contracts.md §2.11): the song's separated voice, kept as
//! `app_data/guides/<song_id>.m4a` (AAC mono 96 kbps, encoded by the YouTube tools' ffmpeg).
//! The only audio the app writes: never the microphone (Law 14). `songs.guide_offset_ms` =
//! video time (ms) where the guide's first sample plays; set only after the file is in place.
//! No priming compensation: ffmpeg writes an mp4 edit list and the WebView trims the AAC
//! priming in `<audio>` and `decodeAudioData` (measured 0 ms, T-020-02, performance.md §g).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ChildStdin;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use tauri::ipc::{Channel, Response};
use tauri::{AppHandle, Manager};

use crate::analysis::{self, AnalysisState};
use crate::commands::{AppState, blocking};
use crate::db::now_ms;
use crate::error::{AppError, AppResult};
use crate::library::{self, Song, lock};
use crate::live::LiveState;
use crate::prepare::{self, JobStage};
use crate::reference::Reference;
use crate::tools::{self, ProcError};
use crate::youtube;

const SAMPLE_RATE: u32 = 44_100;
const BITRATE: &str = "96k";
const ENCODE_TIMEOUT: Duration = Duration::from_secs(5 * 60);

/// Mirrors `GuideVocalProgress` in ipc.ts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum GuideStage {
    Download,
    Decode,
    Separate,
    Encode,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuideVocalProgress {
    pub stage: GuideStage,
    pub fraction: f32,
}

/// Mirrors `GuideVocalUsage` in ipc.ts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuideVocalUsage {
    pub count: u64,
    pub bytes: u64,
}

fn guides_dir(app: &AppHandle) -> AppResult<PathBuf> {
    app.path()
        .app_data_dir()
        .map(|d| d.join("guides"))
        .map_err(crate::error::data_dir_err)
}

/// Song ids are hex (blake3); anything else never reaches the file system.
fn file_in(dir: &Path, song_id: &str) -> AppResult<PathBuf> {
    if song_id.is_empty() || !song_id.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(AppError::new("not_found", "Música não encontrada."));
    }
    Ok(dir.join(format!("{song_id}.m4a")))
}

fn guide_offset(conn: &Connection, song_id: &str) -> AppResult<Option<i32>> {
    Ok(conn
        .query_row(
            "SELECT guide_offset_ms FROM songs WHERE id = ?1",
            [song_id],
            |r| r.get::<_, Option<i32>>(0),
        )
        .optional()?
        .flatten())
}

fn encode_failed(e: &ProcError) -> AppError {
    log::warn!("guide vocal encode failed: {e:?}");
    match e {
        ProcError::Cancelled => AppError::new("cancelled", "Operação cancelada."),
        _ => AppError::new(
            "analysis_failed",
            "Não foi possível gravar a voz guia desta música.",
        ),
    }
}

/// Mono f32 44.1 kHz → AAC mono 96 kbps in an mp4 container at `out`.
fn encode(ffmpeg: &Path, vocals: &[f32], out: &Path, cancel: &AtomicBool) -> AppResult<()> {
    let mut cmd = tools::command(ffmpeg);
    cmd.args([
        "-nostdin",
        "-v",
        "error",
        "-y",
        "-protocol_whitelist",
        "pipe",
    ])
    .args(["-f", "f32le", "-ar", "44100", "-ac", "1", "-i", "pipe:0"])
    .args([
        "-c:a",
        "aac",
        "-b:a",
        BITRATE,
        "-f",
        "mp4",
        "-movflags",
        "+faststart",
    ])
    .arg(out);
    let feed = |stdin: &mut ChildStdin| -> std::io::Result<()> {
        for block in vocals.chunks(1 << 14) {
            let bytes: Vec<u8> = block.iter().flat_map(|s| s.to_le_bytes()).collect();
            stdin.write_all(&bytes)?;
        }
        Ok(())
    };
    tools::run(cmd, ENCODE_TIMEOUT, cancel, Some(&feed), tools::read_to_end)
        .map(drop)
        .map_err(|e| encode_failed(&e))
}

/// Encodes into `<id>.m4a.tmp`, renames it over `<id>.m4a`, then sets the column. Any failure
/// leaves no temporary and the previous guide (file and column) as it was.
fn store(
    ffmpeg: &Path,
    dir: &Path,
    db: &Mutex<Connection>,
    song_id: &str,
    vocals: &[f32],
    offset_ms: i32,
    cancel: &AtomicBool,
) -> AppResult<()> {
    if vocals.is_empty() {
        return Err(AppError::new(
            "no_voice",
            "Não encontramos uma voz clara nesta música: não há voz guia para guardar.",
        ));
    }
    let file = file_in(dir, song_id)?;
    let tmp = file.with_extension("m4a.tmp");
    std::fs::create_dir_all(dir)?;
    sweep_stale(dir);
    // Rename and column under the database lock: "Apagar todas" never runs in between.
    let conn = encode(ffmpeg, vocals, &tmp, cancel).and_then(|()| {
        let conn = lock(db);
        std::fs::rename(&tmp, &file)?;
        Ok(conn)
    });
    let conn = match conn {
        Ok(conn) => conn,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    };
    let updated = conn.execute(
        "UPDATE songs SET guide_offset_ms = ?2, updated_ms = ?3 WHERE id = ?1",
        (song_id, offset_ms, now_ms()),
    );
    match updated {
        Ok(1) => Ok(()),
        r => {
            let _ = std::fs::remove_file(&file); // no row to point at it
            r?;
            Err(AppError::new("not_found", "Música não encontrada."))
        }
    }
}

/// Saves the guide vocal of `song_id` (mono 44.1 kHz; `offset_ms` = video time of sample 0).
/// The database lock is taken only for the final update (ffmpeg takes seconds).
/// Err `tools_not_installed`, `busy` (tools being installed), `analysis_failed`.
pub fn save(app: &AppHandle, song_id: &str, vocals_44k: &[f32], offset_ms: i32) -> AppResult<()> {
    save_cancellable(app, song_id, vocals_44k, offset_ms, &AtomicBool::new(false))
}

fn save_cancellable(
    app: &AppHandle,
    song_id: &str,
    vocals: &[f32],
    offset_ms: i32,
    cancel: &AtomicBool,
) -> AppResult<()> {
    let tools = tools::installed(app)?;
    let _in_use = tools::ToolsInUse::acquire()?;
    let db = app.state::<AppState>();
    store(
        &tools.ffmpeg,
        &guides_dir(app)?,
        db.db()?,
        song_id,
        vocals,
        offset_ms,
        cancel,
    )
}

/// Hook for "Gerar automaticamente" / "Gerar da voz" (R2): a song that has a guide keeps it
/// (same file, same voice), and a failure only goes to the log. YouTube songs are skipped: their
/// library file is usually the instrumental (the job and "Preparar voz guia" handle them).
pub(crate) fn save_if_missing(app: &AppHandle, song_id: &str, vocals: &[f32]) {
    let skip = app.state::<AppState>().db().and_then(|db| {
        Ok(lock(db).query_row(
            "SELECT guide_offset_ms IS NOT NULL OR source_url IS NOT NULL FROM songs WHERE id = ?1",
            [song_id],
            |r| r.get::<_, bool>(0),
        )?)
    });
    match skip {
        Ok(true) => {}
        Ok(false) => match save(app, song_id, vocals, 0) {
            Ok(()) => log::info!("guide vocal saved for {song_id}"),
            Err(e) => log::warn!("guide vocal of {song_id} not saved: {e}"),
        },
        Err(e) => log::warn!("guide vocal of {song_id}: {e}"),
    }
}

/// SPEC-022 T-022-06 (QA Q12): a clip's guide vocal was placed with the clip's automatic
/// offset; when the user corrects that reference's offset (same clip ↔ karaoke shift), the
/// guide moves by the same amount. Only for the extracted reference of a karaoke + clip song:
/// library and YouTube-with-voice guides are already aligned to the video.
// ponytail: an extracted reference generated later from the karaoke itself would move the
// clip's guide too; "Gerar automaticamente" on a karaoke finds no voice, so not handled.
pub(crate) fn follow_reference_offset(
    conn: &Connection,
    before: &Reference,
    offset_ms: i32,
) -> AppResult<()> {
    let delta = offset_ms - before.offset_ms;
    if delta != 0 && before.source == "extracted" {
        conn.execute(
            "UPDATE songs SET guide_offset_ms = guide_offset_ms + ?2, updated_ms = ?3
             WHERE id = ?1 AND guide_offset_ms IS NOT NULL AND reference_source_url IS NOT NULL",
            (&before.song_id, delta, now_ms()),
        )?;
    }
    Ok(())
}

fn remove_file(path: &Path) -> AppResult<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// Column first: never a column pointing at a missing file.
fn delete_in(dir: &Path, conn: &Connection, song_id: &str) -> AppResult<()> {
    let file = file_in(dir, song_id)?;
    conn.execute(
        "UPDATE songs SET guide_offset_ms = NULL, updated_ms = ?2 WHERE id = ?1",
        (song_id, now_ms()),
    )?;
    remove_file(&file)
}

/// The files directly in `dir` with extension `ext`, with their metadata.
fn files_with(dir: &Path, ext: &str) -> Vec<(PathBuf, std::fs::Metadata)> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == ext))
        .filter_map(|e| Some((e.path(), e.metadata().ok().filter(|m| m.is_file())?)))
        .collect()
}

/// QA Q7: deletes `.tmp` files left by an encode cut short (app closed during ffmpeg). One
/// older than the encode timeout cannot belong to a running encode.
fn sweep_stale(dir: &Path) {
    for (path, meta) in files_with(dir, "tmp") {
        let stale = meta
            .modified()
            .ok()
            .and_then(|m| m.elapsed().ok())
            .is_some_and(|age| age > ENCODE_TIMEOUT);
        if stale && let Err(e) = std::fs::remove_file(&path) {
            log::warn!("stale guide temporary {}: {e}", path.display());
        }
    }
}

/// Columns first; then every guide file, orphans included (QA Q7). A `.tmp` still being
/// encoded is left to its "Preparar", which finishes normally.
fn delete_all_in(dir: &Path, conn: &Connection) -> AppResult<()> {
    conn.execute(
        "UPDATE songs SET guide_offset_ms = NULL, updated_ms = ?1 WHERE guide_offset_ms IS NOT NULL",
        [now_ms()],
    )?;
    sweep_stale(dir);
    let mut failed = None;
    for (path, _) in files_with(dir, "m4a") {
        if let Err(e) = remove_file(&path) {
            failed = Some(e);
        }
    }
    failed.map_or(Ok(()), Err)
}

/// QA Q7: only files of songs that have a guide vocal (the column) count.
fn usage_in(dir: &Path, conn: &Connection) -> AppResult<GuideVocalUsage> {
    sweep_stale(dir);
    let mut stmt = conn.prepare("SELECT id FROM songs WHERE guide_offset_ms IS NOT NULL")?;
    let ids = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<std::collections::HashSet<_>, _>>()?;
    let mut usage = GuideVocalUsage { count: 0, bytes: 0 };
    for (path, meta) in files_with(dir, "m4a") {
        if path
            .file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|id| ids.contains(id))
        {
            usage.count += 1;
            usage.bytes += meta.len();
        }
    }
    Ok(usage)
}

fn read_in(dir: &Path, conn: &Connection, song_id: &str) -> AppResult<Vec<u8>> {
    library::get_song(conn, song_id)?;
    let none = || AppError::new("not_found", "Esta música não tem voz guia.");
    guide_offset(conn, song_id)?.ok_or_else(none)?;
    std::fs::read(file_in(dir, song_id)?).map_err(|e| {
        log::warn!("guide vocal of {song_id} unreadable: {e}");
        none()
    })
}

#[tauri::command]
pub async fn get_guide_vocal(app: AppHandle, song_id: String) -> AppResult<Response> {
    blocking(move || {
        let dir = guides_dir(&app)?;
        let bytes = read_in(&dir, &lock(app.state::<AppState>().db()?), &song_id)?;
        Ok(Response::new(bytes))
    })
    .await
}

#[tauri::command]
pub async fn delete_guide_vocal(app: AppHandle, song_id: String) -> AppResult<()> {
    let dir = guides_dir(&app)?;
    let state = app.state::<AppState>();
    let conn = lock(state.db()?);
    library::get_song(&conn, &song_id)?;
    delete_in(&dir, &conn, &song_id)
}

#[tauri::command]
pub async fn delete_all_guide_vocals(app: AppHandle) -> AppResult<()> {
    let dir = guides_dir(&app)?;
    let state = app.state::<AppState>();
    let conn = lock(state.db()?);
    delete_all_in(&dir, &conn)
}

#[tauri::command]
pub async fn get_guide_vocal_usage(app: AppHandle) -> AppResult<GuideVocalUsage> {
    let dir = guides_dir(&app)?;
    blocking(move || usage_in(&dir, &lock(app.state::<AppState>().db()?))).await
}

fn no_voice() -> AppError {
    AppError::new(
        "no_voice",
        "Não encontramos uma voz clara nesta música: não há voz guia para guardar.",
    )
}

/// R3: a removed/private source video gets the guide's own message.
fn source_error(e: AppError) -> AppError {
    if e.code == "video_unavailable" {
        AppError::new(
            "video_unavailable",
            "O vídeo de origem não está mais disponível no YouTube.",
        )
    } else {
        e
    }
}

/// QA Q3: the job's acceptance test; a rejected clip's offset would put the guide out of sync.
fn clip_offset(confidence: f32, offset_ms: i32) -> AppResult<i32> {
    if prepare::clip_matches(confidence, offset_ms) {
        Ok(offset_ms)
    } else {
        Err(AppError::new(
            "clip_mismatch",
            "Não deu para alinhar o clipe com o vídeo de karaokê: a voz guia não foi gravada.",
        ))
    }
}

/// Between stages: `cancel_generate_reference` rejects the command with `cancelled`.
fn check(cancel: &AtomicBool) -> AppResult<()> {
    if cancel.load(Ordering::SeqCst) {
        return Err(AppError::new("cancelled", "Operação cancelada."));
    }
    Ok(())
}

fn mono(left: &[f32], right: &[f32]) -> Vec<f32> {
    left.iter().zip(right).map(|(l, r)| 0.5 * (l + r)).collect()
}

/// R3: "Preparar voz guia". Library songs separate the uploaded audio (`audio_token`); YouTube
/// songs download their source again (`reference_source_url` for a karaoke + clip, else
/// `source_url`) into `downloads/`, deleted at the end. Same slot and cancel as the reference
/// generation (`cancel_generate_reference`).
#[tauri::command]
pub async fn prepare_guide_vocal(
    app: AppHandle,
    song_id: String,
    audio_token: Option<String>,
    on_progress: Channel<GuideVocalProgress>,
) -> AppResult<Song> {
    blocking(move || {
        if app.state::<LiveState>().lyrics_busy() {
            return Err(AppError::new(
                "busy",
                "Espere terminar a apresentação com pontuação pela letra e prepare a voz guia em seguida.",
            ));
        }
        let analysis = app.state::<AnalysisState>();
        let _slot = analysis.acquire(analysis::CANCELLED_JOB_WAIT)?;
        let cancel = analysis.cancel_flag();
        let progress = |stage, fraction| {
            let _ = on_progress.send(GuideVocalProgress { stage, fraction }); // UI gone: keep going
        };
        let song = library::get_song(&lock(app.state::<AppState>().db()?), &song_id)?;
        let tools = tools::installed(&app)?;
        let (model_path, model) = analysis::installed_model(&app)?.ok_or_else(|| {
            AppError::new(
                "model_not_installed",
                "Instale o modelo de separação em Ajustes → Referência automática.",
            )
        })?;
        let separate = |mix: &[f32]| {
            prepare::separate(
                &model_path,
                model,
                mix,
                &mut |s, f| {
                    if s == JobStage::Separate {
                        progress(GuideStage::Separate, f);
                    }
                },
                cancel,
            )
            .map_err(analysis::analysis_err)
        };

        let (vocals, offset_ms) = match (&song.source_url, audio_token) {
            (Some(source), _) => {
                let clip = song.reference_source_url.as_deref();
                let _in_use = tools::ToolsInUse::acquire()?;
                let tmp = app
                    .path()
                    .app_data_dir()
                    .map_err(crate::error::data_dir_err)?
                    .join("downloads")
                    .join(format!("guide-{}", song.id));
                let result = (|| {
                    progress(GuideStage::Download, 0.0);
                    let file = youtube::download_audio(
                        &tools,
                        clip.unwrap_or(source),
                        &tmp,
                        &mut |f| progress(GuideStage::Download, f),
                        cancel,
                    )
                    .map_err(source_error)?;
                    check(cancel)?;
                    progress(GuideStage::Decode, 0.0);
                    let (l, r) = tools::decode_stereo_44k(&tools, &file, cancel)?;
                    let mix = mono(&l, &r);
                    drop((l, r));
                    check(cancel)?;
                    let vocals = separate(&mix)?;
                    if analysis::no_voice(song_analysis::voice_level_db(&vocals, &mix)) {
                        return Err(no_voice());
                    }
                    let offset_ms = match clip {
                        None => 0,
                        // Same alignment as the job (SPEC-016 R4): the clip minus its voice
                        // against the karaoke in the library.
                        Some(_) => {
                            let karaoke = library::get_available_song(
                                &lock(app.state::<AppState>().db()?),
                                &song.id,
                            )?;
                            let (kl, kr) =
                                tools::decode_stereo_44k(&tools, Path::new(&karaoke.path), cancel)?;
                            let acc: Vec<f32> =
                                mix.iter().zip(&vocals).map(|(m, v)| m - v).collect();
                            let a =
                                song_analysis::align_audio_ms(&acc, &mono(&kl, &kr), SAMPLE_RATE);
                            log::info!(
                                "guide vocal of {}: clip offset {} ms, confidence {:.2}",
                                song.id,
                                a.offset_ms,
                                a.confidence
                            );
                            clip_offset(a.confidence, a.offset_ms)?
                        }
                    };
                    Ok((vocals, offset_ms))
                })();
                if let Err(e) = std::fs::remove_dir_all(&tmp)
                    && e.kind() != std::io::ErrorKind::NotFound
                {
                    log::warn!("guide download temporaries: {e}");
                }
                result?
            }
            (None, Some(token)) => {
                let mix = analysis.audio(&token, &song.id)?;
                let vocals = separate(&mix)?;
                if analysis::no_voice(song_analysis::voice_level_db(&vocals, &mix)) {
                    return Err(no_voice());
                }
                (vocals, 0)
            }
            (None, None) => {
                return Err(AppError::invalid_input(
                    "Não foi possível ler o áudio desta música. Tente de novo.",
                ));
            }
        };
        check(cancel)?;
        progress(GuideStage::Encode, 0.0);
        save_cancellable(&app, &song.id, &vocals, offset_ms, cancel)?;
        progress(GuideStage::Encode, 1.0);
        library::get_song(&lock(app.state::<AppState>().db()?), &song.id)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> (tempfile::TempDir, Mutex<Connection>) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(&dir.path().join("t.db")).unwrap();
        conn.execute(
            "INSERT INTO songs (id, path, file_name, title, extension, size_bytes, modified_ms, added_ms, updated_ms)
             VALUES ('s1', 'C:/v/s1.mp4', 's1.mp4', 's1', 'mp4', 1, 1, 1, 1)",
            [],
        )
        .unwrap();
        (dir, Mutex::new(conn))
    }

    fn column(db: &Mutex<Connection>) -> Option<i32> {
        guide_offset(&lock(db), "s1").unwrap()
    }

    fn files(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    #[test]
    fn ids_that_are_not_plain_hex_never_reach_the_disk() {
        let dir = Path::new("C:/g");
        assert_eq!(file_in(dir, "ab12").unwrap(), dir.join("ab12.m4a"));
        for bad in ["", "..", "../x", "a/b", "a\\b", "a.m4a", "C:"] {
            assert_eq!(file_in(dir, bad).unwrap_err().code, "not_found", "{bad}");
        }
    }

    /// A failing ffmpeg (here: an exe that rejects the arguments) leaves nothing behind: no
    /// temporary, the previous guide and its column untouched.
    #[test]
    fn a_failed_encode_writes_nothing() {
        let (tmp, db) = env();
        let guides = tmp.path().join("guides");
        std::fs::create_dir_all(&guides).unwrap();
        std::fs::write(guides.join("s1.m4a"), b"previous").unwrap();
        lock(&db)
            .execute("UPDATE songs SET guide_offset_ms = 7 WHERE id = 's1'", [])
            .unwrap();
        for ffmpeg in [
            PathBuf::from("C:/Windows/System32/where.exe"),
            tmp.path().join("missing.exe"),
        ] {
            let r = store(
                &ffmpeg,
                &guides,
                &db,
                "s1",
                &[0.1; 4410],
                0,
                &AtomicBool::new(false),
            );
            assert_eq!(
                r.unwrap_err().code,
                "analysis_failed",
                "{}",
                ffmpeg.display()
            );
            assert_eq!(files(&guides), ["s1.m4a"]);
            assert_eq!(std::fs::read(guides.join("s1.m4a")).unwrap(), b"previous");
            assert_eq!(column(&db), Some(7));
        }
        let r = store(
            Path::new("C:/Windows/System32/where.exe"),
            &guides,
            &db,
            "s1",
            &[],
            0,
            &AtomicBool::new(false),
        );
        assert_eq!(r.unwrap_err().code, "no_voice");
    }

    fn aged(path: &Path, secs: u64) {
        let f = std::fs::File::options().write(true).open(path).unwrap();
        f.set_modified(std::time::SystemTime::now() - Duration::from_secs(secs))
            .unwrap();
    }

    /// QA Q7: usage counts only guides with a column; stale temporaries are swept; "Apagar
    /// todas" removes orphans too and leaves a running encode's temporary alone.
    #[test]
    fn delete_usage_and_leftovers() {
        let (tmp, db) = env();
        let guides = tmp.path().join("guides");
        let usage = || usage_in(&guides, &lock(&db)).unwrap();
        assert_eq!(usage(), GuideVocalUsage { count: 0, bytes: 0 });
        std::fs::create_dir_all(&guides).unwrap();
        std::fs::write(guides.join("s1.m4a"), [0u8; 300]).unwrap();
        std::fs::write(guides.join("s2.m4a"), [0u8; 200]).unwrap(); // orphan: no column
        std::fs::write(guides.join("s3.m4a.tmp"), [0u8; 50]).unwrap(); // encode cut short
        std::fs::write(guides.join("s4.m4a.tmp"), [0u8; 50]).unwrap(); // encode running
        aged(&guides.join("s3.m4a.tmp"), ENCODE_TIMEOUT.as_secs() + 60);
        lock(&db)
            .execute("UPDATE songs SET guide_offset_ms = 0 WHERE id = 's1'", [])
            .unwrap();
        assert_eq!(
            usage(),
            GuideVocalUsage {
                count: 1,
                bytes: 300
            }
        );
        assert_eq!(files(&guides), ["s1.m4a", "s2.m4a", "s4.m4a.tmp"]);
        assert_eq!(read_in(&guides, &lock(&db), "s1").unwrap().len(), 300);

        delete_in(&guides, &lock(&db), "s1").unwrap();
        assert_eq!(column(&db), None);
        assert_eq!(files(&guides), ["s2.m4a", "s4.m4a.tmp"]);
        assert_eq!(
            read_in(&guides, &lock(&db), "s1").unwrap_err().code,
            "not_found"
        );
        delete_in(&guides, &lock(&db), "s1").unwrap(); // twice is fine

        std::fs::write(guides.join("s1.m4a"), [0u8; 300]).unwrap();
        lock(&db)
            .execute("UPDATE songs SET guide_offset_ms = 3 WHERE id = 's1'", [])
            .unwrap();
        delete_all_in(&guides, &lock(&db)).unwrap();
        assert_eq!(column(&db), None);
        assert_eq!(files(&guides), ["s4.m4a.tmp"]);
        delete_all_in(&tmp.path().join("none"), &lock(&db)).unwrap();
    }

    /// T-022-06: a manual correction of the clip reference moves the clip's guide vocal by the
    /// same amount; nothing else moves it.
    #[test]
    fn the_clip_guide_follows_a_manual_offset_correction() {
        let (_tmp, db) = env();
        let mut conn = lock(&db);
        let notes = vec![
            scoring_engine::Note {
                start_ms: 1000,
                dur_ms: 400,
                midi: 60.0,
                lyric: None,
            };
            3
        ];
        let r = crate::reference::store_notes(&mut conn, "s1", "extracted", notes, Some(-20.0))
            .unwrap();
        let r = crate::reference::set_offset(&conn, r.id, 2340).unwrap(); // the job's offset
        let guide = |conn: &Connection| guide_offset(conn, "s1").unwrap();
        let set = |sql: &str| conn.execute(sql, []).unwrap();
        set(
            "UPDATE songs SET guide_offset_ms = 2340, reference_source_url = 'https://www.youtube.com/watch?v=clip' WHERE id = 's1'",
        );

        follow_reference_offset(&conn, &r, 2490).unwrap();
        assert_eq!(guide(&conn), Some(2490), "+150 ms, like the reference");
        let r2 = Reference {
            offset_ms: 2490,
            ..r.clone()
        };
        follow_reference_offset(&conn, &r2, 2490).unwrap();
        assert_eq!(guide(&conn), Some(2490), "same offset: no change");

        let sung = Reference {
            source: "manual".into(),
            ..r2.clone()
        };
        follow_reference_offset(&conn, &sung, 0).unwrap();
        assert_eq!(
            guide(&conn),
            Some(2490),
            "a sung reference is not the clip's"
        );

        set("UPDATE songs SET reference_source_url = NULL, guide_offset_ms = 0 WHERE id = 's1'");
        follow_reference_offset(&conn, &r2, 2000).unwrap();
        assert_eq!(
            guide(&conn),
            Some(0),
            "library/YouTube voice: aligned to the video"
        );

        set("UPDATE songs SET reference_source_url = 'x', guide_offset_ms = NULL WHERE id = 's1'");
        follow_reference_offset(&conn, &r2, 2000).unwrap();
        assert_eq!(guide(&conn), None, "no guide vocal: stays none");
    }

    /// QA Q3: "Preparar voz guia" keeps a clip's offset only when the job would accept it.
    #[test]
    fn a_clip_that_does_not_match_the_karaoke_is_refused() {
        assert_eq!(clip_offset(0.8, 2340).unwrap(), 2340);
        assert_eq!(clip_offset(0.1, 2340).unwrap_err().code, "clip_mismatch");
        assert_eq!(clip_offset(0.9, 40_000).unwrap_err().code, "clip_mismatch");
    }

    #[test]
    fn progress_serializes_like_ipc() {
        let p = GuideVocalProgress {
            stage: GuideStage::Encode,
            fraction: 0.5,
        };
        assert_eq!(
            serde_json::to_value(p).unwrap(),
            serde_json::json!({"stage": "encode", "fraction": 0.5})
        );
    }

    /// Real ffmpeg (MON_TOOLS_DIR with the pinned ffmpeg.exe): 10 s of a synthetic tone with
    /// clicks, encoded and decoded back by ffmpeg. Duration ±25 ms, offset column as given.
    #[test]
    #[ignore = "needs ffmpeg.exe in MON_TOOLS_DIR"]
    fn round_trip_keeps_duration_and_offset() {
        let ffmpeg = PathBuf::from(std::env::var("MON_TOOLS_DIR").expect("MON_TOOLS_DIR"))
            .join("ffmpeg.exe");
        let (tmp, db) = env();
        let guides = tmp.path().join("guides");
        let n = 10 * SAMPLE_RATE as usize;
        let sr = SAMPLE_RATE as f32;
        let mut voice: Vec<f32> = (0..n)
            .map(|i| 0.2 * (std::f32::consts::TAU * 220.0 * i as f32 / sr).sin())
            .collect();
        for s in &mut voice[SAMPLE_RATE as usize..SAMPLE_RATE as usize + 441] {
            *s = 0.9; // a 10 ms click at 1 s
        }
        store(
            &ffmpeg,
            &guides,
            &db,
            "s1",
            &voice,
            1234,
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(files(&guides), ["s1.m4a"]);
        assert_eq!(column(&db), Some(1234));
        let size = std::fs::metadata(guides.join("s1.m4a")).unwrap().len();
        assert!(
            (100_000..140_000).contains(&size),
            "~96 kbps × 10 s: {size} B"
        );

        let t = tools::Tools {
            yt_dlp: PathBuf::new(),
            ffmpeg,
        };
        let (l, _) =
            tools::decode_stereo_44k(&t, &guides.join("s1.m4a"), &AtomicBool::new(false)).unwrap();
        let err_ms = (l.len() as f64 - n as f64) / 44.1;
        assert!(err_ms.abs() <= 25.0, "duration off by {err_ms:.1} ms");
        let click = l.iter().position(|s| s.abs() > 0.6).unwrap();
        let click_ms = click as f64 / 44.1 - 1000.0;
        eprintln!("ffmpeg decode: duration {err_ms:+.1} ms, click {click_ms:+.1} ms");
        assert!(click_ms.abs() <= 5.0, "click at {click_ms:+.1} ms");
    }

    /// T-022-20 (b): a real voice separated from a mix (written by song-analysis's
    /// `real_voice` test in SA_OUT), through this module's encoder and ffmpeg's decoder, is
    /// located every 30 s against the clean voice and against itself before the AAC.
    /// SPEC-020 target: |error| ≤ 30 ms, drift ≤ 50 ms in 5 min.
    #[test]
    #[ignore = "needs ffmpeg.exe in MON_TOOLS_DIR and the stems in SA_OUT"]
    fn real_separated_voice_stays_in_sync() {
        let dir = PathBuf::from(std::env::var("SA_OUT").expect("SA_OUT"));
        let read = |name: &str| -> Vec<f32> {
            std::fs::read(dir.join(name))
                .unwrap()
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| f32::from_le_bytes(*c))
                .collect()
        };
        let (clean, sep) = (read("clean.f32"), read("sep_+3.f32"));
        let ffmpeg = PathBuf::from(std::env::var("MON_TOOLS_DIR").expect("MON_TOOLS_DIR"))
            .join("ffmpeg.exe");
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("g.m4a");
        encode(&ffmpeg, &sep, &file, &AtomicBool::new(false)).unwrap();
        let t = tools::Tools {
            yt_dlp: PathBuf::new(),
            ffmpeg,
        };
        let (guide, _) = tools::decode_stereo_44k(&t, &file, &AtomicBool::new(false)).unwrap();
        let sr = SAMPLE_RATE as usize;
        let err_ms = (guide.len() as f64 - sep.len() as f64) * 1000.0 / sr as f64;
        // Normalised cross-correlation of a 5 s window, ±50 ms: coarse on 10-sample means,
        // then exact within ±4 ms of the coarse peak: the decimated peak may land one pitch
        // period off on a voice (each lag computed once).
        let ncc = |x: &[f32], y: &[f32]| {
            let (mut xy, mut xx, mut yy) = (0.0f64, 0.0f64, 0.0f64);
            for (&a, &b) in x.iter().zip(y) {
                xy += a as f64 * b as f64;
                xx += a as f64 * a as f64;
                yy += b as f64 * b as f64;
            }
            xy / (xx * yy).sqrt().max(1e-12)
        };
        let argmax = |v: Vec<(isize, f64)>| v.into_iter().max_by(|a, b| a.1.total_cmp(&b.1));
        let means = |x: &[f32]| -> Vec<f32> {
            x.chunks(10)
                .map(|c| c.iter().sum::<f32>() / c.len() as f32)
                .collect()
        };
        let lag = |x: &[f32], y: &[f32], at: usize| -> Option<f64> {
            let (w, max) = (5 * sr, sr / 20);
            if at < max || at + w + max > x.len().min(y.len()) {
                return None;
            }
            let (xd, yd) = (means(&x[at..at + w]), means(&y[at - max..at + w + max]));
            let coarse = argmax(
                (0..=2 * max / 10)
                    .map(|k| (k as isize * 10 - max as isize, ncc(&xd, &yd[k..])))
                    .collect(),
            )?
            .0;
            let (l, c) = argmax(
                (coarse - 180..=coarse + 180)
                    .map(|l| (l, ncc(&x[at..at + w], &y[(at as isize + l) as usize..])))
                    .collect(),
            )?;
            (c >= 0.5).then(|| l as f64 * 1000.0 / sr as f64)
        };
        eprintln!(
            "decoded {:.1} min, duration {err_ms:+.1} ms",
            guide.len() as f64 / sr as f64 / 60.0
        );
        for (name, reference) in [("voz limpa", &clean), ("voz separada antes do AAC", &sep)] {
            let lags: Vec<(usize, f64)> = (0..clean.len())
                .step_by(30 * sr)
                .filter_map(|at| lag(reference, &guide, at).map(|l| (at / sr, l)))
                .collect();
            let (lo, hi) = lags
                .iter()
                .fold((f64::MAX, f64::MIN), |(a, b), l| (a.min(l.1), b.max(l.1)));
            let first4 = lags.iter().filter(|l| l.0 < 240).map(|l| l.1);
            let (lo4, hi4) = first4.fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
            eprintln!(
                "guia × {name}: {} janelas; {lo:+.2} a {hi:+.2} ms (4 min: {lo4:+.2} a {hi4:+.2} ms)",
                lags.len()
            );
            assert!(
                lo.abs().max(hi.abs()) <= 30.0,
                "{name}: {lo:+.2}..{hi:+.2} ms"
            );
            assert!(hi - lo <= 50.0, "{name}: drift {:.2} ms", hi - lo);
        }
    }
}
