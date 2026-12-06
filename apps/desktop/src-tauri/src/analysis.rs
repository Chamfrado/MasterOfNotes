//! Automatic reference and alignment (SPEC-012, T-012-03): separation model management,
//! in-memory song audio (raw IPC upload, never on disk), generation job and auto-align.
//! The analysis itself lives in the `song-analysis` crate (Agent 2).

use std::hash::BuildHasher;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rusqlite::Connection;
use scoring_engine::Note;
use serde::Serialize;
use song_analysis::{AnalysisError, KnownModel, Separator};
use tauri::ipc::{Channel, InvokeBody, Request};
use tauri::{AppHandle, Manager, State};

use crate::commands::{AppState, blocking};
use crate::db::now_ms;
use crate::error::{AppError, AppResult};
use crate::library::{self, lock};
use crate::live::{self, LiveState};
use crate::reference::{self, Reference};
use crate::settings::{self, SeparationModel};
use crate::{guide, lyrics, speech_model};

/// The WebView decodes the video to mono 44.1 kHz f32 (SPEC-012 R6).
const SAMPLE_RATE: u32 = 44_100;
/// Upload limit: 20 min of audio (~212 MB of f32).
const MAX_AUDIO_SAMPLES: usize = 20 * 60 * SAMPLE_RATE as usize;
/// Fewer notes than this is not a usable reference (same rule as the sung reference).
const MIN_NOTES: usize = 3;
/// How long a new job waits for a cancelled one to stop (it checks between ~4 s chunks).
pub(crate) const CANCELLED_JOB_WAIT: Duration = Duration::from_secs(30);
/// SPEC-012 R3 (QA M3): the voice may be missing or just too quiet.
const REASON_NO_VOICE: &str = "Não encontramos uma voz clara neste vídeo: pode ser só instrumental ou a voz estar baixa demais. Use Gravar cantando ou importe um arquivo (MIDI ou UltraStar).";

/// Separated voice too far below the mix (R3). NaN counts as no voice (never "has voice").
pub(crate) fn no_voice(voice_level_db: f32) -> bool {
    voice_level_db.is_nan() || voice_level_db < song_analysis::NO_VOICE_DB
}
const REASON_FEW_NOTES: &str = "Quase nenhuma nota foi encontrada na voz do vídeo. Use Gravar cantando ou importe um arquivo (MIDI ou UltraStar).";

/// Mirrors `KnownSeparationModel` in ipc.ts.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownSeparationModel {
    pub id: &'static str,
    pub name: &'static str,
    pub file_name: &'static str,
    pub size_bytes: u64,
    /// Project page (credits/terms), read before downloading.
    pub page_url: &'static str,
    pub source_url: &'static str,
    pub license: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    Separating,
    Transcribing,
    Saving,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoReferenceProgress {
    pub stage: Stage,
    pub fraction: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoReferenceOutcome {
    /// New active reference (`extracted`, `experimental`); `None` = nothing saved.
    pub reference: Option<Reference>,
    pub reason: Option<String>,
    pub voice_level_db: f32,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlignProposal {
    /// Proposed new offset (current offset included). Nothing is saved.
    pub offset_ms: i32,
    pub confidence: f32,
}

struct SongAudio {
    token: String,
    song_id: String,
    samples: Arc<Vec<f32>>,
}

/// One uploaded song audio (replaced by the next upload) and one generation job at a time.
#[derive(Default)]
pub struct AnalysisState {
    audio: Mutex<Option<SongAudio>>,
    busy: AtomicBool,
    cancel: AtomicBool,
}

impl AnalysisState {
    fn put(&self, song_id: String, samples: Vec<f32>) -> String {
        // Unguessable enough for a local IPC handle; not a secret.
        let s = std::collections::hash_map::RandomState::new();
        let token = format!("{:016x}{:016x}", s.hash_one(now_ms()), s.hash_one(&song_id));
        *lock(&self.audio) = Some(SongAudio {
            token: token.clone(),
            song_id,
            samples: Arc::new(samples),
        });
        token
    }

    /// The uploaded mix of `song_id`. Err `audio_token_invalid`.
    pub(crate) fn audio(&self, token: &str, song_id: &str) -> AppResult<Arc<Vec<f32>>> {
        lock(&self.audio)
            .as_ref()
            .filter(|a| a.token == token && a.song_id == song_id)
            .map(|a| a.samples.clone())
            .ok_or_else(|| {
                AppError::new(
                    "audio_token_invalid",
                    "O áudio desta música não está mais carregado. Tente de novo.",
                )
            })
    }

    /// Takes the single job slot. A cancelled job still finishing its current chunk is waited
    /// for (never two separators at once: ~1.2 GB each); a live job → `busy`.
    pub fn acquire(&self, wait: Duration) -> AppResult<JobGuard<'_>> {
        let deadline = Instant::now() + wait;
        while self
            .busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            if !self.cancel.load(Ordering::SeqCst) || Instant::now() > deadline {
                return Err(AppError::new(
                    "busy",
                    "Já existe uma referência sendo gerada. Aguarde ou cancele.",
                ));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        self.cancel.store(false, Ordering::SeqCst);
        Ok(JobGuard(&self.busy))
    }

    /// Set by `cancel_generate_reference`; cleared when a job takes the slot.
    pub(crate) fn cancel_flag(&self) -> &AtomicBool {
        &self.cancel
    }
}

/// Clears `busy` even if the job panics.
#[derive(Debug)]
pub struct JobGuard<'a>(&'a AtomicBool);
impl Drop for JobGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// The decoded audio the WebView sent can't be used (MSG-21).
const AUDIO_UNREADABLE: &str = "Não foi possível ler o áudio deste vídeo. Tente de novo; se continuar, converta o vídeo para MP4 (H.264 e AAC).";

/// The app's text with a way out; the technical detail (ONNX Runtime, paths) goes to the
/// log only (T-022-14, MSG-20).
pub fn analysis_err(e: AnalysisError) -> AppError {
    let message = match &e {
        AnalysisError::Cancelled => return AppError::new("cancelled", "Geração cancelada."),
        AnalysisError::Runtime(_) => {
            "Falta um componente do app para separar a voz. Reinstale o Master Of Notes."
        }
        AnalysisError::Model(_) => {
            "O modelo de separação não funcionou. Remova e instale de novo em Ajustes → Referência automática."
        }
        AnalysisError::Inference(_) => {
            "Não foi possível separar a voz desta música. Tente de novo."
        }
        AnalysisError::Input(_) => AUDIO_UNREADABLE,
    };
    log::warn!("song analysis failed: {e}");
    AppError::new("analysis_failed", message)
}

/// f32 little-endian mono samples; rejects empty, ragged, oversized or non-finite input.
fn parse_audio(bytes: &[u8]) -> AppResult<Vec<f32>> {
    if bytes.is_empty() || !bytes.len().is_multiple_of(4) {
        return Err(AppError::new("audio_invalid", AUDIO_UNREADABLE));
    }
    if bytes.len() / 4 > MAX_AUDIO_SAMPLES {
        return Err(AppError::new(
            "audio_invalid",
            "Música longa demais para a análise automática (máximo 20 minutos).",
        ));
    }
    let samples: Vec<f32> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect();
    if samples.iter().any(|s| !s.is_finite()) {
        return Err(AppError::new("audio_invalid", AUDIO_UNREADABLE));
    }
    Ok(samples)
}

fn models_dir(app: &AppHandle) -> AppResult<PathBuf> {
    app.path()
        .app_data_dir()
        .map(|d| d.join("models"))
        .map_err(|e| AppError::new("io", format!("Pasta de dados indisponível: {e}")))
}

/// The installed separation model (file present), or None.
pub fn installed_model(app: &AppHandle) -> AppResult<Option<(PathBuf, &'static KnownModel)>> {
    let installed = settings::load(&lock(app.state::<AppState>().db()?))?.separation_model;
    let Some(model) =
        installed.and_then(|m| song_analysis::known_models().iter().find(|k| k.id == m.id))
    else {
        return Ok(None);
    };
    let path = model_file(&models_dir(app)?, model.id);
    Ok(path.is_file().then_some((path, model)))
}

fn model_file(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.onnx"))
}

/// Checks size, then SHA-256, against the known list (R1: only known models), copies the file
/// into `models_dir` and records it in settings. Replaces a previously installed model.
pub fn install(
    conn: &mut Connection,
    models_dir: &Path,
    file_path: &str,
    accept_terms: bool,
    known: &[KnownModel],
) -> AppResult<SeparationModel> {
    if !accept_terms {
        return Err(AppError::new(
            "terms_not_accepted",
            "Para instalar o modelo, confirme que leu e aceita os termos da fonte.",
        ));
    }
    let src = Path::new(file_path);
    if !src.is_absolute() {
        return Err(AppError::invalid_input("Caminho de arquivo inválido."));
    }
    let meta = std::fs::metadata(src)
        .map_err(|_| AppError::new("not_found", format!("Arquivo não encontrado: {file_path}.")))?;
    let unknown = || {
        AppError::new(
            "model_unknown",
            "Este arquivo não é um dos modelos conhecidos (o conteúdo não confere). Baixe um modelo da lista, na fonte indicada, sem alterá-lo.",
        )
    };
    // Exact size first: cheap rejection before hashing tens of MB.
    if !meta.is_file() || !known.iter().any(|m| m.size_bytes == meta.len()) {
        return Err(unknown());
    }
    // B1 (security review): hash the private COPY, not the source, so the file cannot be swapped
    // between the check and the copy.
    std::fs::create_dir_all(models_dir)?;
    let tmp = models_dir.join("install.onnx.part");
    std::fs::copy(src, &tmp)?;
    let verified = (std::fs::metadata(&tmp).map(|m| m.len()).ok() == Some(meta.len()))
        .then(|| song_analysis::sha256_file(&tmp).ok())
        .flatten()
        .and_then(|hash| known.iter().find(|m| m.id == hash));
    let Some(model) = verified else {
        let _ = std::fs::remove_file(&tmp);
        return Err(unknown());
    };
    let dest = model_file(models_dir, model.id);
    std::fs::rename(&tmp, &dest)?;

    let previous = settings::load(conn)?.separation_model;
    let installed = SeparationModel {
        id: model.id.to_owned(),
        name: model.name.to_owned(),
        accepted_ms: now_ms(),
    };
    let mut patch = serde_json::Map::new();
    patch.insert("separationModel".into(), serde_json::to_value(&installed)?);
    settings::write(conn, patch)?;
    if let Some(old) = previous.filter(|o| o.id != installed.id) {
        remove_file(&model_file(models_dir, &old.id))?;
    }
    log::info!("separation model installed: {}", model.name);
    Ok(installed)
}

pub fn remove(conn: &mut Connection, models_dir: &Path) -> AppResult<()> {
    if let Some(m) = settings::load(conn)?.separation_model {
        remove_file(&model_file(models_dir, &m.id))?;
    }
    let mut patch = serde_json::Map::new();
    patch.insert("separationModel".into(), serde_json::Value::Null);
    settings::write(conn, patch)?;
    Ok(())
}

fn remove_file(path: &Path) -> AppResult<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// Stores the transcribed notes with the measured voice level, or explains why nothing was saved.
pub fn store_generated(
    conn: &mut Connection,
    song_id: &str,
    notes: Vec<Note>,
    voice_level_db: f32,
) -> AppResult<(Option<Reference>, Option<String>)> {
    if notes.len() < MIN_NOTES {
        return Ok((None, Some(REASON_FEW_NOTES.to_owned())));
    }
    let r = reference::store_notes(conn, song_id, "extracted", notes, Some(voice_level_db))?;
    Ok((Some(r), None))
}

/// Reference notes as heard in the video: shifted by the current offset, those before 0 dropped.
fn shifted_notes(r: &Reference) -> Vec<Note> {
    r.notes
        .iter()
        .filter_map(|n| {
            let start = i64::from(n.start_ms) + i64::from(r.offset_ms);
            Some(Note {
                start_ms: u32::try_from(start).ok()?,
                dur_ms: n.dur_ms,
                midi: n.midi,
                lyric: None,
            })
        })
        .collect()
}

#[tauri::command]
pub async fn list_known_separation_models() -> AppResult<Vec<KnownSeparationModel>> {
    Ok(song_analysis::known_models()
        .iter()
        .map(KnownSeparationModel::from)
        .collect())
}

impl From<&KnownModel> for KnownSeparationModel {
    fn from(m: &KnownModel) -> Self {
        Self {
            id: m.id,
            name: m.name,
            file_name: m.file_name,
            size_bytes: m.size_bytes,
            page_url: m.page_url,
            source_url: m.source_url,
            license: m.license,
        }
    }
}

#[tauri::command]
pub async fn install_separation_model(
    app: AppHandle,
    file_path: String,
    accept_terms: bool,
) -> AppResult<SeparationModel> {
    // Hashing and copying tens of MB: off the async workers.
    blocking(move || {
        let dir = models_dir(&app)?;
        let state = app.state::<AppState>();
        let mut conn = lock(state.db()?);
        install(
            &mut conn,
            &dir,
            &file_path,
            accept_terms,
            song_analysis::known_models(),
        )
    })
    .await
}

#[tauri::command]
pub async fn remove_separation_model(app: AppHandle) -> AppResult<()> {
    let dir = models_dir(&app)?;
    remove(&mut lock(app.state::<AppState>().db()?), &dir)
}

/// Raw IPC: body = f32 LE mono 44.1 kHz, header `song-id`. Kept only in memory.
#[tauri::command]
pub async fn upload_song_audio(
    state: State<'_, AppState>,
    analysis: State<'_, AnalysisState>,
    request: Request<'_>,
) -> AppResult<String> {
    let song_id = request
        .headers()
        .get("song-id")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| AppError::new("audio_invalid", "Música não informada."))?
        .to_owned();
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(AppError::new("audio_invalid", AUDIO_UNREADABLE));
    };
    let samples = parse_audio(bytes)?;
    library::get_song(&lock(state.db()?), &song_id)?;
    log::info!(
        "song audio loaded: {song_id}, {:.1} s",
        samples.len() as f64 / f64::from(SAMPLE_RATE)
    );
    Ok(analysis.put(song_id, samples))
}

#[tauri::command]
pub async fn generate_reference(
    app: AppHandle,
    song_id: String,
    audio_token: String,
    on_progress: Channel<AutoReferenceProgress>,
) -> AppResult<AutoReferenceOutcome> {
    blocking(move || {
        let analysis = app.state::<AnalysisState>();
        let _guard = analysis.acquire(CANCELLED_JOB_WAIT)?;
        let started = Instant::now();
        let progress = |stage, fraction| {
            let _ = on_progress.send(AutoReferenceProgress { stage, fraction }); // UI gone: keep going
        };

        let mix = analysis.audio(&audio_token, &song_id)?;
        let state = app.state::<AppState>();
        let (path, model) = installed_model(&app)?.ok_or_else(|| {
            AppError::new(
                "model_not_installed",
                "Instale o modelo de separação em Ajustes → Referência automática.",
            )
        })?;

        progress(Stage::Separating, 0.0);
        let mut separator = Separator::load(&path, model).map_err(analysis_err)?;
        let vocals = separator
            .vocals(
                &mix,
                SAMPLE_RATE,
                &mut |f| progress(Stage::Separating, f),
                &analysis.cancel,
            )
            .map_err(analysis_err)?;
        drop(separator);
        let voice_level_db = song_analysis::voice_level_db(&vocals, &mix);
        let outcome =
            |(reference, reason): (Option<Reference>, Option<String>)| AutoReferenceOutcome {
                reference,
                reason,
                voice_level_db,
                elapsed_ms: started.elapsed().as_millis() as u64,
            };
        if no_voice(voice_level_db) {
            log::info!("auto reference: no voice ({voice_level_db:.1} dB)");
            return Ok(outcome((None, Some(REASON_NO_VOICE.to_owned()))));
        }

        progress(Stage::Transcribing, 0.0);
        let notes = song_analysis::transcribe(&vocals, SAMPLE_RATE);
        if analysis.cancel.load(Ordering::SeqCst) {
            return Err(analysis_err(AnalysisError::Cancelled));
        }
        progress(Stage::Transcribing, 1.0);

        progress(Stage::Saving, 0.0);
        let saved = store_generated(&mut lock(state.db()?), &song_id, notes, voice_level_db)?;
        // SPEC-020 R2: the separated voice becomes the guide vocal (a failure is only logged).
        guide::save_if_missing(&app, &song_id, &vocals);
        progress(Stage::Saving, 1.0);
        let out = outcome(saved);
        log::info!(
            "auto reference: saved {}, voice {:.1} dB, {} ms",
            out.reference.is_some(),
            out.voice_level_db,
            out.elapsed_ms
        );
        Ok(out)
    })
    .await
}

/// Mirrors `AutoLyricsStage` in ipc.ts.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AutoLyricsStage {
    Separating,
    Recognizing,
    Saving,
}

/// Mirrors `AutoLyricsProgress` in ipc.ts.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoLyricsProgress {
    pub stage: AutoLyricsStage,
    pub fraction: f32,
}

/// SPEC-018 R4 (T-018-16): lyrics recognized in the song's own voice, from an
/// `upload_song_audio` token (memory only). Same slot and cancel as `generate_reference`;
/// the recognizer is the app's single cached one (live.rs). Ok(None) = no voice / no text.
#[tauri::command]
pub async fn generate_lyrics(
    app: AppHandle,
    song_id: String,
    audio_token: String,
    on_progress: Channel<AutoLyricsProgress>,
) -> AppResult<Option<lyrics::SongLyrics>> {
    blocking(move || {
        let analysis = app.state::<AnalysisState>();
        let _guard = analysis.acquire(CANCELLED_JOB_WAIT)?;
        let progress = |stage, fraction| {
            let _ = on_progress.send(AutoLyricsProgress { stage, fraction }); // UI gone: keep going
        };
        let mix = analysis.audio(&audio_token, &song_id)?;
        let (_, speech) = speech_model::installed_dir(&app)?.ok_or_else(|| {
            AppError::new(
                "speech_model_not_installed",
                "Instale o modelo de reconhecimento de fala em Ajustes → Pontuação pela letra.",
            )
        })?;
        let (path, model) = installed_model(&app)?.ok_or_else(|| {
            AppError::new(
                "model_not_installed",
                "Instale o modelo de separação em Ajustes → Referência automática.",
            )
        })?;

        progress(AutoLyricsStage::Separating, 0.0);
        let mut separator =
            Separator::load_with_threads(&path, model, crate::prepare::intra_threads())
                .map_err(analysis_err)?;
        let vocals = separator
            .vocals(
                &mix,
                SAMPLE_RATE,
                &mut |f| progress(AutoLyricsStage::Separating, f),
                &analysis.cancel,
            )
            .map_err(analysis_err)?;
        drop(separator);
        let level = song_analysis::voice_level_db(&vocals, &mix);
        drop(mix);
        if no_voice(level) {
            log::info!("auto lyrics: no voice ({level:.1} dB)");
            return Ok(None);
        }

        // SPEC-020 R2: before recognition takes the voice (a failure is only logged).
        guide::save_if_missing(&app, &song_id, &vocals);
        progress(AutoLyricsStage::Recognizing, 0.0);
        let state = app.state::<AppState>();
        let db = state.db()?;
        let live = app.state::<LiveState>();
        let found = live::with_recognizer(
            &live,
            &|id| live::load_recognizer(&app, id),
            &speech.id,
            |recognizer| {
                lyrics::recognize_and_store(
                    db,
                    &song_id,
                    vocals,
                    recognizer,
                    &mut |f| progress(AutoLyricsStage::Recognizing, f),
                    &analysis.cancel,
                )
            },
        )
        .map_err(|e| {
            log::warn!("speech model {} not loaded: {e}", speech.id);
            AppError::new(
                "analysis_failed",
                "Não foi possível carregar o modelo de reconhecimento de fala.",
            )
        })??;
        progress(AutoLyricsStage::Saving, 1.0);
        if let Some(l) = &found {
            lyrics::emit_changed(&app, &l.song_id);
        }
        Ok(found)
    })
    .await
}

#[tauri::command]
pub async fn cancel_generate_reference(analysis: State<'_, AnalysisState>) -> AppResult<()> {
    analysis.cancel.store(true, Ordering::SeqCst);
    Ok(())
}

#[tauri::command]
pub async fn auto_align_reference(
    app: AppHandle,
    reference_id: i64,
    audio_token: String,
) -> AppResult<AlignProposal> {
    blocking(move || {
        let r = reference::get_active_by_id(&lock(app.state::<AppState>().db()?), reference_id)?;
        let mix = app
            .state::<AnalysisState>()
            .audio(&audio_token, &r.song_id)?;
        let notes = shifted_notes(&r);
        if notes.is_empty() {
            return Err(AppError::invalid_input(
                "A referência não tem notas para alinhar.",
            ));
        }
        let res = song_analysis::align_offset_ms(&notes, &mix, SAMPLE_RATE);
        Ok(AlignProposal {
            offset_ms: r.offset_ms + res.offset_ms,
            confidence: res.confidence,
        })
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(&dir.path().join("t.db")).unwrap();
        conn.execute(
            "INSERT INTO songs (id, path, file_name, title, extension, size_bytes, modified_ms, added_ms, updated_ms)
             VALUES ('s1', 'C:/v/s1.mp4', 's1.mp4', 's1', 'mp4', 1, 1, 1, 1)",
            [],
        )
        .unwrap();
        (dir, conn)
    }

    fn fake_model(id: &'static str, size: u64) -> KnownModel {
        KnownModel {
            id,
            name: "Modelo de teste",
            file_name: "test.onnx",
            size_bytes: size,
            page_url: "https://example.invalid/project",
            source_url: "https://example.invalid/model",
            license: "teste",
            sample_rate: SAMPLE_RATE,
        }
    }

    fn note(start_ms: u32) -> Note {
        Note {
            start_ms,
            dur_ms: 400,
            midi: 60.0,
            lyric: None,
        }
    }

    #[test]
    fn install_checks_terms_size_and_hash_then_remove_cleans_up() {
        let (dir, mut conn) = env();
        let models = dir.path().join("models");
        let file = dir.path().join("dl.onnx");
        std::fs::write(&file, b"not really a model").unwrap();
        let hash: &'static str = song_analysis::sha256_file(&file).unwrap().leak();
        let path = file.to_str().unwrap();
        let good = [fake_model(hash, 18)];

        let err = |r: AppResult<SeparationModel>| r.unwrap_err().code;
        assert_eq!(
            err(install(&mut conn, &models, path, false, &good)),
            "terms_not_accepted"
        );
        assert_eq!(
            err(install(&mut conn, &models, "rel.onnx", true, &good)),
            "invalid_input"
        );
        let wrong_size = [fake_model(hash, 19)];
        assert_eq!(
            err(install(&mut conn, &models, path, true, &wrong_size)),
            "model_unknown"
        );
        let wrong_hash = [fake_model("00", 18)];
        assert_eq!(
            err(install(&mut conn, &models, path, true, &wrong_hash)),
            "model_unknown"
        );
        // B1: the copy happens before the check; a refusal must leave no file behind.
        let leftovers = std::fs::read_dir(&models).map(|d| d.count()).unwrap_or(0);
        assert_eq!(leftovers, 0, "nothing left in models/ when refused");
        assert_eq!(settings::load(&conn).unwrap().separation_model, None);

        let m = install(&mut conn, &models, path, true, &good).unwrap();
        assert_eq!((m.id.as_str(), m.name.as_str()), (hash, "Modelo de teste"));
        assert_eq!(
            std::fs::read(model_file(&models, hash)).unwrap(),
            b"not really a model"
        );
        assert_eq!(settings::load(&conn).unwrap().separation_model, Some(m));
        let json = serde_json::to_value(settings::load(&conn).unwrap()).unwrap();
        assert!(json["separationModel"]["acceptedMs"].is_i64());

        // Read-only for update_settings.
        let patch = serde_json::json!({"separationModel": null});
        assert_eq!(
            settings::update(&mut conn, patch.as_object().cloned().unwrap())
                .unwrap_err()
                .code,
            "invalid_setting"
        );

        remove(&mut conn, &models).unwrap();
        assert!(!model_file(&models, hash).exists());
        assert_eq!(settings::load(&conn).unwrap().separation_model, None);
        remove(&mut conn, &models).unwrap(); // idempotent
    }

    #[test]
    fn audio_upload_is_validated_and_kept_once() {
        let bytes: Vec<u8> = [0.5f32, -0.25]
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        assert_eq!(parse_audio(&bytes).unwrap(), vec![0.5, -0.25]);
        assert!(parse_audio(&[]).is_err());
        assert!(parse_audio(&bytes[..7]).is_err());
        assert!(parse_audio(&f32::NAN.to_le_bytes()).is_err());
        assert!(parse_audio(&vec![0u8; (MAX_AUDIO_SAMPLES + 1) * 4]).is_err());

        let st = AnalysisState::default();
        let t1 = st.put("s1".into(), vec![1.0]);
        assert_eq!(*st.audio(&t1, "s1").unwrap(), vec![1.0]);
        assert_eq!(st.audio(&t1, "s2").unwrap_err().code, "audio_token_invalid");
        let t2 = st.put("s2".into(), vec![2.0]);
        assert_ne!(t1, t2);
        assert_eq!(
            st.audio(&t1, "s1").unwrap_err().code,
            "audio_token_invalid",
            "replaced"
        );
        assert_eq!(*st.audio(&t2, "s2").unwrap(), vec![2.0]);
    }

    #[test]
    fn no_voice_verdict_and_message() {
        assert!(no_voice(song_analysis::NO_VOICE_DB - 0.1));
        assert!(!no_voice(song_analysis::NO_VOICE_DB));
        assert!(!no_voice(-3.0), "clear voice");
        assert!(no_voice(f32::NAN), "NaN never reads as voice");
        assert_eq!(
            REASON_NO_VOICE,
            "Não encontramos uma voz clara neste vídeo: pode ser só instrumental ou a voz estar baixa demais. Use Gravar cantando ou importe um arquivo (MIDI ou UltraStar)."
        );
    }

    #[test]
    fn analysis_errors_reach_the_screen_without_the_technical_detail() {
        // T-022-14 (MSG-20/21): the crate's text (ONNX Runtime, paths) goes to the log only.
        let detail = r"C:\x\onnxruntime.dll: ONNX Runtime falhou (formato inesperado)";
        let cases = [
            (
                AnalysisError::Runtime(detail.into()),
                "Reinstale o Master Of Notes.",
            ),
            (
                AnalysisError::Model(detail.into()),
                "Ajustes → Referência automática",
            ),
            (AnalysisError::Inference(detail.into()), "Tente de novo."),
            (
                AnalysisError::Input(detail.into()),
                "converta o vídeo para MP4",
            ),
        ];
        for (e, way_out) in cases {
            let shown = analysis_err(e);
            assert_eq!(shown.code, "analysis_failed");
            assert!(shown.message.contains(way_out), "{}", shown.message);
            for word in [
                "onnxruntime",
                "ONNX",
                "C:\\",
                "formato inesperado",
                "falhou",
            ] {
                assert!(!shown.message.contains(word), "{word} in {}", shown.message);
            }
        }
        assert_eq!(analysis_err(AnalysisError::Cancelled).code, "cancelled");
    }

    #[test]
    fn known_models_serialize_as_in_ipc_ts() {
        let json = serde_json::to_value(KnownSeparationModel::from(&fake_model("ab", 7))).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"id": "ab", "name": "Modelo de teste", "fileName": "test.onnx", "sizeBytes": 7,
                "pageUrl": "https://example.invalid/project", "sourceUrl": "https://example.invalid/model",
                "license": "teste"})
        );
        for m in song_analysis::known_models() {
            assert!(m.page_url.starts_with("https://") && m.source_url.starts_with("https://"));
        }
    }

    #[test]
    fn new_job_waits_for_a_cancelled_one_but_not_for_a_live_one() {
        let st = AnalysisState::default();
        // Live job: a second generate is refused at once.
        let guard = st.acquire(Duration::from_secs(5)).unwrap();
        let t = Instant::now();
        assert_eq!(st.acquire(Duration::from_secs(5)).unwrap_err().code, "busy");
        assert!(t.elapsed() < Duration::from_secs(1));
        drop(guard);

        // Cancel, then a new generate right away: it waits for the old job to see the flag.
        std::thread::scope(|s| {
            let job = st.acquire(Duration::from_secs(5)).unwrap();
            let old = s.spawn(|| {
                let _job = job;
                // A chunk in progress; the flag is only checked between chunks.
                std::thread::sleep(Duration::from_millis(200));
                st.cancel.load(Ordering::SeqCst)
            });
            st.cancel.store(true, Ordering::SeqCst); // cancel_generate_reference
            let new = st
                .acquire(Duration::from_secs(5))
                .expect("no busy after cancel");
            assert!(old.join().unwrap(), "old job saw the cancel (→ cancelled)");
            assert!(
                !st.cancel.load(Ordering::SeqCst),
                "new job starts uncancelled"
            );
            drop(new);
        });
        assert!(!st.busy.load(Ordering::SeqCst));
    }

    #[test]
    fn generated_reference_is_extracted_experimental_and_active() {
        let (_d, mut conn) = env();
        let old = reference::store_notes(
            &mut conn,
            "s1",
            "manual",
            vec![note(0), note(500), note(1000)],
            None,
        )
        .unwrap();
        assert_eq!(old.voice_level_db, None);

        let (r, reason) =
            store_generated(&mut conn, "s1", vec![note(100), note(600)], -14.0).unwrap();
        assert_eq!((r, reason.as_deref()), (None, Some(REASON_FEW_NOTES)));
        assert_eq!(reference::active(&conn, "s1").unwrap().unwrap().id, old.id);

        let (r, reason) = store_generated(
            &mut conn,
            "s1",
            vec![note(100), note(600), note(1100)],
            -14.0,
        )
        .unwrap();
        let r = r.unwrap();
        assert_eq!(reason, None);
        assert_eq!(
            (
                r.source.as_str(),
                r.status.as_str(),
                r.revision,
                r.offset_ms
            ),
            ("extracted", "experimental", 1, 0)
        );
        assert_eq!(
            r.voice_level_db,
            Some(-14.0),
            "kept for the weak-voice warning"
        );
        assert_eq!(reference::active(&conn, "s1").unwrap(), Some(r));
    }

    #[test]
    fn align_uses_notes_as_heard_in_the_video() {
        let (_d, mut conn) = env();
        let r = reference::store_notes(
            &mut conn,
            "s1",
            "json",
            vec![note(100), note(500), note(900)],
            None,
        )
        .unwrap();
        let r = reference::set_offset(&conn, r.id, -300).unwrap();
        let starts: Vec<u32> = shifted_notes(&r).iter().map(|n| n.start_ms).collect();
        assert_eq!(starts, vec![200, 600], "note before 0 dropped");
    }
}
