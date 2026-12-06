//! Live performance commands and persistence (SPEC-006 T-006-05, SPEC-007 R1/R2/R5).
//! Session logic (anchor, sync, scorer) lives in `performance.rs`; this module
//! decides what is competitive, stores the result and computes the records.
//! Lyrics scoring (SPEC-018 R6–R9): effective mode at start, analysis at the end.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use game::CompatKey;
use rusqlite::{Connection, OptionalExtension};
use scoring_engine::{
    ExploratoryMetrics, LYRICS_ALGORITHM_VERSION, LyricLine, LyricsMode, LyricsResult, ScoreResult,
    Segment, final_score, score_lyrics, scored_segments,
};
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Manager, Runtime, State, Webview};

use crate::commands::{AppState, blocking};
use crate::db::now_ms;
use crate::error::{AppError, AppResult};
use crate::library::{self, lock};
use crate::mic::MicMonitor;
use crate::performance::{
    LatencyVerdict, LeakVerdict, LivePerformance, LiveTick, LyricsVoice, PerformanceConfig,
    PerformanceSummary,
};
use crate::reference;
use crate::sessions::{self, difficulty_str};
use crate::settings::{self, Difficulty};
use crate::speech_model;

/// SPEC-007 R2: at least this fraction of the song must have been played.
const MIN_PLAYED_RATIO: f64 = 0.5;
/// Device-error polling period (watchdog for `audio://error`).
const WATCH_EVERY: Duration = Duration::from_millis(250);
/// Upper bound on latency-probe clicks accepted from the UI (Law 09).
const MAX_PROBE_CLICKS: usize = 500;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StartPerformance {
    pub song_id: String,
    pub round_id: Option<i64>,
    pub participant_id: Option<i64>,
    /// Leak check run (T-004-06): user silent, nothing stored in `performances`.
    #[serde(default)]
    pub leak_check: bool,
    /// Latency probe (T-004-07): click times in video ms. Exclusive with `leak_check`.
    #[serde(default)]
    pub latency_probe: Option<Vec<f64>>,
    /// Sung reference capture (T-005-07): the detected notes become the active reference.
    /// Exclusive with `leak_check` and `latency_probe`.
    #[serde(default)]
    pub reference_capture: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerformanceStarted {
    pub competitive: bool,
    pub reason: Option<String>,
    /// Lyrics mode in effect for this run: `Off` when the setting is off or lyrics/model are missing.
    pub lyrics_mode: LyricsMode,
    /// pt-BR: why lyrics scoring is off (or the run is training) although enabled in settings.
    pub lyrics_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerformanceOutcome {
    pub performance_id: Option<i64>,
    pub competitive: bool,
    pub result: Option<ScoreResult>,
    pub exploratory: Option<ExploratoryMetrics>,
    /// Only on leak check runs.
    pub leak: Option<LeakVerdict>,
    /// Only on latency probe runs.
    pub latency: Option<LatencyVerdict>,
    /// Only on reference capture runs: the new active reference (`None` = too few notes).
    pub captured_reference: Option<reference::Reference>,
    pub personal_best: Option<f32>,
    pub song_record: Option<f32>,
    /// pt-BR: why the run did not count for the ranking (`None` when competitive).
    pub reason: Option<String>,
    /// pt-BR: lyrics scoring was in effect but the analysis failed or was cancelled;
    /// the run was saved as pitch only.
    pub lyrics_reason: Option<String>,
}

const REASON_HALF: &str = "Menos da metade da música foi tocada: a apresentação valeu como treino.";
const REASON_NO_DURATION: &str =
    "A duração da música ainda não é conhecida: a apresentação valeu como treino.";
const REASON_TRAINING: &str = "A apresentação valeu como treino.";
/// A sung reference needs at least this many notes to be saved (T-005-07).
const MIN_CAPTURED_NOTES: usize = 3;
const REASON_FEW_NOTES: &str =
    "Poucas notas detectadas: cante a melodia mais perto do microfone e tente de novo.";
/// The guide vocal leaking from the speakers is read by the recognizer: lyrics need the
/// same passed leak check as competition (decision 2026-12-05, T-018-12).
const REASON_LYRICS_LEAK: &str =
    "Faça o teste de vazamento na tela Microfone para pontuar pela letra.";
const REASON_LYRICS_NO_LYRICS: &str =
    "Esta música não tem letra ativa: a nota desta apresentação é só de afinação.";
const REASON_LYRICS_NO_MODEL: &str = "O modelo de reconhecimento de fala não está instalado: a nota desta apresentação é só de afinação.";
const REASON_LYRICS_UNVALIDATED: &str =
    "A letra desta música ainda não foi validada: a apresentação é só treino.";
const REASON_LYRICS_FAILED: &str =
    "A análise da letra falhou: a apresentação foi gravada só com a nota de afinação.";
const REASON_LYRICS_CANCELLED: &str =
    "A análise da letra foi cancelada: a apresentação foi gravada só com a nota de afinação.";

/// Lyrics scoring of a run, resolved at start (SPEC-018 R6): mode in effect + active lyrics + model.
#[derive(Debug, Clone, PartialEq)]
pub struct LyricsRun {
    pub mode: LyricsMode,
    pub lyrics_id: i64,
    pub revision: i64,
    /// Only validated lyrics (and reference) rank (R9).
    pub validated: bool,
    pub lines: Vec<LyricLine>,
    /// Lyrics language, a hint for the recognizer (never the expected text, ADR-0007).
    pub language: Option<String>,
    pub model_id: String,
}

/// Why the recognizer gave no transcript.
#[derive(Debug)]
pub enum TranscribeError {
    Cancelled,
    Failed(String),
}

/// The speech recognizer as the end-of-song flow uses it: `speech::Recognizer` in the
/// app, a fake only in tests (Law 03). Segments are in ms from the buffer start;
/// `analyze_lyrics` maps them to song time.
pub trait Transcriber: Send {
    fn transcribe(
        &mut self,
        pcm16k: &[f32],
        language: Option<&str>,
        progress: &mut dyn FnMut(f32),
        cancel: &AtomicBool,
    ) -> Result<Vec<Segment>, TranscribeError>;

    /// `transcribe` + the language used or detected (lyrics from the voice, SPEC-018 R4).
    fn transcribe_detecting(
        &mut self,
        pcm16k: &[f32],
        language: Option<&str>,
        progress: &mut dyn FnMut(f32),
        cancel: &AtomicBool,
    ) -> Result<(Option<String>, Vec<Segment>), TranscribeError> {
        self.transcribe(pcm16k, language, progress, cancel)
            .map(|s| (language.map(str::to_owned), s))
    }
}

impl Transcriber for speech::Recognizer {
    fn transcribe(
        &mut self,
        pcm16k: &[f32],
        language: Option<&str>,
        progress: &mut dyn FnMut(f32),
        cancel: &AtomicBool,
    ) -> Result<Vec<Segment>, TranscribeError> {
        self.transcribe_detecting(pcm16k, language, progress, cancel)
            .map(|(_, s)| s)
    }

    fn transcribe_detecting(
        &mut self,
        pcm16k: &[f32],
        language: Option<&str>,
        progress: &mut dyn FnMut(f32),
        cancel: &AtomicBool,
    ) -> Result<(Option<String>, Vec<Segment>), TranscribeError> {
        // Whisper knows primary language codes only ("pt-br" → "pt").
        let language = language.and_then(|l| l.split(['-', '_']).next());
        speech::Recognizer::transcribe(self, pcm16k, language, progress, cancel)
            .map(|t| {
                let segments = t
                    .segments
                    .into_iter()
                    .map(|s| Segment {
                        start_ms: s.start_ms,
                        end_ms: s.end_ms,
                        text: s.text,
                    })
                    .collect();
                (Some(t.language).filter(|l| !l.is_empty()), segments)
            })
            .map_err(|e| match e {
                speech::SpeechError::Cancelled => TranscribeError::Cancelled,
                e => TranscribeError::Failed(e.to_string()),
            })
    }
}

/// Loads the installed speech model `model_id` (ONNX intra-op threads as the song
/// preparation, idle workers sleep). Err = log message.
pub(crate) fn load_recognizer(
    app: &AppHandle,
    model_id: &str,
) -> Result<Box<dyn Transcriber>, String> {
    let (dir, installed) = speech_model::installed_dir(app)
        .map_err(|e| e.to_string())?
        .ok_or("speech model not installed")?;
    let model = speech::known_speech_models()
        .iter()
        .find(|m| m.id == model_id && installed.id == model_id)
        .ok_or("installed speech model changed since the run started")?;
    let recognizer = speech::Recognizer::load(&dir, model, crate::prepare::intra_threads())
        .map_err(|e| e.to_string())?;
    Ok(Box::new(recognizer))
}

/// What the run needs to be stored when it finishes (captured at start).
#[derive(Debug, Clone, PartialEq)]
pub struct RunContext {
    pub song_id: String,
    pub round_id: Option<i64>,
    pub participant_id: Option<i64>,
    /// (reference id, revision) of the active reference at start.
    pub reference: Option<(i64, i64)>,
    pub difficulty: Difficulty,
    /// Leak check run: (device id, video volume) at start, saved with the verdict.
    pub leak_check: Option<(Option<String>, f64)>,
    /// Latency probe run (T-004-07).
    pub latency_probe: bool,
    /// Sung reference capture run (T-005-07).
    pub reference_capture: bool,
    /// Why the run was not competitive from the start (the `reason` of `PerformanceStarted`).
    pub start_reason: Option<String>,
    /// Lyrics scoring in effect for this run.
    pub lyrics: Option<LyricsRun>,
}

/// `P` is generic only so the ownership rules can be tested without a microphone.
struct Running<P = LivePerformance> {
    /// Label of the webview that started the run (QA Q1): only it may sync, finish or abort.
    owner: String,
    generation: u64,
    perf: P,
    ctx: RunContext,
}

/// QA Q1, start: a run of another window keeps the microphone (`busy`); a forgotten run of
/// the same window is handed back to be dropped (replaced).
fn claim<P>(slot: &mut Option<Running<P>>, owner: &str) -> AppResult<Option<Running<P>>> {
    match slot {
        Some(r) if r.owner != owner => Err(AppError::new(
            "busy",
            "A outra tela está usando o microfone.",
        )),
        _ => Ok(slot.take()),
    }
}

/// QA Q1, sync/finish: the caller's own run, or `no_performance`.
fn mine<'a, P>(slot: &'a Option<Running<P>>, owner: &str) -> AppResult<&'a Running<P>> {
    slot.as_ref()
        .filter(|r| r.owner == owner)
        .ok_or_else(not_running)
}

/// QA Q1, abort: takes the caller's own run (`None` when the slot is empty); another
/// window's run stays and the answer is `no_performance`.
fn abort_mine<P>(slot: &mut Option<Running<P>>, owner: &str) -> AppResult<Option<Running<P>>> {
    match slot {
        Some(r) if r.owner != owner => Err(not_running()),
        _ => Ok(slot.take()),
    }
}

/// The single live performance. Drop of `LivePerformance` = abort.
#[derive(Default)]
pub struct LiveState {
    running: Mutex<Option<Running>>,
    generation: AtomicU64,
    /// Loaded speech model (id, recognizer), kept between runs; its own lock (SPEC-018 R7).
    recognizer: Mutex<Option<(String, Box<dyn Transcriber>)>>,
    /// Set by `abort_performance`: cancels a lyrics analysis in progress.
    cancel_lyrics: AtomicBool,
    /// Owner of the last end-of-song lyrics analysis: only it may cancel it (QA Q1).
    /// ponytail: one cancel flag for all analyses; two overlapping analyses of different
    /// windows would share it (the recognizer runs one at a time anyway).
    lyrics_owner: Mutex<String>,
    /// The singer comes first (T-018-16b): on while the end-of-song analysis wants or holds
    /// the recognizer; a background recognition (queue job) stops when it sees it.
    preempt: AtomicBool,
}

impl LiveState {
    /// A live run with lyrics scoring, or its end-of-song analysis, needs the recognizer:
    /// background work must not start recognizing now.
    pub(crate) fn lyrics_busy(&self) -> bool {
        self.preempt.load(Ordering::Acquire)
            || running(self)
                .as_ref()
                .is_some_and(|r| r.ctx.lyrics.is_some())
    }

    /// Set while the end-of-song analysis wants or holds the recognizer.
    pub(crate) fn preempt_flag(&self) -> &AtomicBool {
        &self.preempt
    }
}

/// Raises `preempt` for its lifetime (cleared even on panic).
struct Preempt<'a>(&'a AtomicBool);

impl<'a> Preempt<'a> {
    fn raise(flag: &'a AtomicBool) -> Self {
        flag.store(true, Ordering::Release);
        Self(flag)
    }
}

impl Drop for Preempt<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

fn running(state: &LiveState) -> std::sync::MutexGuard<'_, Option<Running>> {
    lock(&state.running)
}

/// Polls a device error every 250 ms. `check` returns `None` when the capture it watches is
/// gone (stop/replace → watchdog exits) and `Some(Some(err))` after it has stopped the
/// capture because of `err`; the error is then emitted as `audio://error`.
pub fn spawn_error_watch<R: Runtime>(
    app: AppHandle<R>,
    mut check: impl FnMut(&AppHandle<R>) -> Option<Option<AppError>> + Send + 'static,
) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(WATCH_EVERY);
            match check(&app) {
                None => return,
                Some(None) => {}
                Some(Some(e)) => {
                    log::error!("audio device failed: {e}");
                    if let Err(err) = app.emit("audio://error", &e) {
                        log::warn!("emit audio://error: {err}");
                    }
                    return;
                }
            }
        }
    });
}

/// SPEC-018 R6: the lyrics scoring of a scored run. `speech_ready(model id)` = that
/// model is installed and the engine can load it; `leak_ok` = the leak check passed for
/// the current device and volume. `(None, reason)` = pitch only.
fn resolve_lyrics(
    conn: &Connection,
    song_id: &str,
    leak_ok: bool,
    speech_ready: &dyn Fn(&str) -> bool,
) -> AppResult<(Option<LyricsRun>, Option<&'static str>)> {
    let settings = crate::settings::load(conn)?;
    let mode = settings.lyrics_scoring;
    if mode == LyricsMode::Off {
        return Ok((None, None));
    }
    if !leak_ok {
        return Ok((None, Some(REASON_LYRICS_LEAK)));
    }
    // Through `lyrics::active`: UltraStar lyrics come with their reference offset applied.
    let Some(active) = crate::lyrics::active(conn, song_id)? else {
        return Ok((None, Some(REASON_LYRICS_NO_LYRICS)));
    };
    let crate::lyrics::SongLyrics {
        id: lyrics_id,
        revision,
        status,
        lines,
        language,
        ..
    } = active;
    if lines.is_empty() {
        return Ok((None, Some(REASON_LYRICS_NO_LYRICS)));
    }
    let model_id = settings
        .speech_model
        .map(|m| m.id)
        .filter(|id| speech_ready(id));
    let Some(model_id) = model_id else {
        return Ok((None, Some(REASON_LYRICS_NO_MODEL)));
    };
    Ok((
        Some(LyricsRun {
            mode,
            lyrics_id,
            revision,
            validated: status == crate::lyrics::LyricsStatus::Validated,
            lines,
            language,
            model_id,
        }),
        None,
    ))
}

/// Validates the request and builds the session config. No device is touched.
pub fn prepare_run(
    conn: &Connection,
    args: &StartPerformance,
    speech_ready: &dyn Fn(&str) -> bool,
) -> AppResult<(PerformanceConfig, RunContext, PerformanceStarted)> {
    library::get_available_song(conn, &args.song_id)?;
    if let Some(pid) = args.participant_id {
        sessions::require_participant(conn, pid)?;
    }
    if let Some(round_id) = args.round_id {
        let (song_id, participant_id, status, session_status): (
            String,
            Option<i64>,
            String,
            String,
        ) = conn
            .query_row(
                "SELECT r.song_id, r.participant_id, r.status, s.status FROM rounds r
                 JOIN game_sessions s ON s.id = r.session_id WHERE r.id = ?1",
                [round_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?
            .ok_or_else(|| AppError::new("not_found", "Rodada não encontrada."))?;
        if session_status != "active" || status == "completed" {
            return Err(AppError::invalid_input(
                "Esta rodada não está mais disponível.",
            ));
        }
        if song_id != args.song_id || participant_id != args.participant_id {
            return Err(AppError::invalid_input(
                "A música ou o participante não correspondem à rodada.",
            ));
        }
    }

    let s = settings::load(conn)?;
    let active = reference::active(conn, &args.song_id)?;
    if args.leak_check {
        if args.round_id.is_some() || args.participant_id.is_some() {
            return Err(AppError::invalid_input(
                "O teste de vazamento não pertence a uma rodada nem a um participante.",
            ));
        }
        // The verdict compares the mic against the reference notes.
        if !active.as_ref().is_some_and(|r| r.status != "invalid") {
            return Err(AppError::invalid_input(
                "Escolha uma música com referência melódica para o teste de vazamento.",
            ));
        }
    }
    if let Some(clicks) = &args.latency_probe {
        if args.leak_check || args.round_id.is_some() || args.participant_id.is_some() {
            return Err(AppError::invalid_input(
                "A medição da latência roda sozinha: sem teste de vazamento, rodada ou participante.",
            ));
        }
        if clicks.is_empty() || clicks.len() > MAX_PROBE_CLICKS {
            return Err(AppError::invalid_input(
                "A medição da latência precisa de 1 a 500 cliques.",
            ));
        }
    }
    let capture_run = args.reference_capture;
    if capture_run
        && (args.leak_check
            || args.latency_probe.is_some()
            || args.round_id.is_some()
            || args.participant_id.is_some())
    {
        return Err(AppError::invalid_input(
            "A gravação da referência roda sozinha: sem teste de vazamento, medição da latência, rodada ou participante.",
        ));
    }
    let probe = args.latency_probe.is_some();
    let (competitive, reason) = match active.as_ref().map(|r| r.status.as_str()) {
        _ if capture_run => (
            false,
            Some("Gravação da referência: cante a melodia da música."),
        ),
        _ if probe => (
            false,
            Some("Medição da latência: bata palmas junto com os cliques."),
        ),
        _ if args.leak_check => (
            false,
            Some("Teste de vazamento: fique em silêncio enquanto a música toca."),
        ),
        // SPEC-006 A2: the guide vocal must not leak into the microphone.
        Some("validated") if s.leak_check_ok() => (true, None),
        Some("validated") => (
            false,
            Some(
                "Para valer ranking, faça o teste de vazamento na tela Microfone. Com fones de ouvido ele passa fácil.",
            ),
        ),
        Some("invalid") => (
            false,
            Some(
                "A referência desta música foi marcada como inválida: a apresentação é só treino.",
            ),
        ),
        Some(_) => (
            false,
            Some("A referência desta música ainda não foi validada: a apresentação é só treino."),
        ),
        None => (
            false,
            Some(
                "Esta música não tem referência melódica: não há nota, só as medidas do treino. Prepare a referência para pontuar.",
            ),
        ),
    };
    // Lyrics need a scored run: a reference and none of the special runs.
    let (lyrics, lyrics_reason) = if active.is_none() || capture_run || probe || args.leak_check {
        (None, None)
    } else {
        resolve_lyrics(conn, &args.song_id, s.leak_check_ok(), speech_ready)?
    };
    // R9: a lyrics run ranks only with validated lyrics too.
    let unvalidated = lyrics.as_ref().is_some_and(|l| !l.validated);
    let (competitive, reason) = if competitive && unvalidated {
        (false, Some(REASON_LYRICS_UNVALIDATED))
    } else {
        (competitive, reason)
    };
    let lyrics_reason = lyrics_reason.or(unvalidated.then_some(REASON_LYRICS_UNVALIDATED));
    let lyrics_mode = lyrics.as_ref().map_or(LyricsMode::Off, |l| l.mode);
    let reference = match &active {
        // The probe only listens for clicks; a capture writes a new reference.
        Some(_) if probe || capture_run => None,
        Some(r) => {
            let notes_json: String = conn.query_row(
                "SELECT notes_json FROM melody_references WHERE id = ?1",
                [r.id],
                |x| x.get(0),
            )?;
            Some((reference::parse_stored(&notes_json)?, r.offset_ms))
        }
        None => None,
    };
    let cfg = PerformanceConfig {
        reference,
        competitive,
        difficulty: s.difficulty,
        // The probe measures the raw latency, so it runs without the current correction.
        latency_offset_ms: if probe {
            0.0
        } else {
            s.latency_offset_ms as f64
        },
        device_id: s.input_device_id.clone(),
        capture: s.capture_config(),
        leak_check: args.leak_check,
        latency_probe: args.latency_probe.clone(),
        reference_capture: capture_run,
        lyrics: lyrics.is_some(),
    };
    let ctx = RunContext {
        song_id: args.song_id.clone(),
        round_id: args.round_id,
        participant_id: args.participant_id,
        reference: active
            .as_ref()
            .filter(|_| !capture_run)
            .map(|r| (r.id, r.revision)),
        difficulty: s.difficulty,
        leak_check: args
            .leak_check
            .then(|| (s.input_device_id.clone(), s.video_volume)),
        latency_probe: probe,
        reference_capture: capture_run,
        start_reason: reason.map(str::to_owned),
        lyrics,
    };
    Ok((
        cfg,
        ctx,
        PerformanceStarted {
            competitive,
            reason: reason.map(str::to_owned),
            lyrics_mode,
            lyrics_reason: lyrics_reason.map(str::to_owned),
        },
    ))
}

/// Completes the run's round: a competitive run completes any round (SPEC-008); in a queue
/// session the round ends with the song, competitive or not, stored or not (SPEC-016 R5), unless
/// the host skipped it meanwhile (QA I3).
const COMPLETE_ROUND: &str = "UPDATE rounds SET status = 'completed' WHERE id = ?1 AND session_id IN (
     SELECT id FROM game_sessions WHERE status = 'active' AND (
       (mode = 'queue' AND rounds.status = 'pending') OR (mode != 'queue' AND ?2 AND rounds.status != 'completed')))";

/// Stores a finished run. Without a reference nothing is stored (SPEC-007 R1).
pub fn persist(
    conn: &mut Connection,
    ctx: &RunContext,
    summary: PerformanceSummary,
) -> AppResult<PerformanceOutcome> {
    let not_stored = PerformanceOutcome {
        performance_id: None,
        competitive: false,
        result: None,
        exploratory: None,
        leak: None,
        latency: None,
        captured_reference: None,
        personal_best: None,
        song_record: None,
        reason: None,
        lyrics_reason: None,
    };
    // Sung reference (T-005-07): only the notes are kept, as the new active reference.
    if ctx.reference_capture {
        let notes = summary.captured_notes.unwrap_or_default();
        log::info!("reference capture: {} notes detected", notes.len());
        if notes.len() < MIN_CAPTURED_NOTES {
            return Ok(PerformanceOutcome {
                exploratory: summary.exploratory,
                reason: Some(REASON_FEW_NOTES.to_owned()),
                ..not_stored
            });
        }
        return Ok(PerformanceOutcome {
            exploratory: summary.exploratory,
            captured_reference: Some(reference::store_notes(
                conn,
                &ctx.song_id,
                "manual",
                notes,
                None,
            )?),
            ..not_stored
        });
    }
    // Latency probe (T-004-07): a passed measurement becomes the latency setting.
    if ctx.latency_probe {
        let Some(verdict) = summary.latency else {
            return Err(AppError::new(
                "internal",
                "A medição da latência não deu resultado. Tente de novo, com palmas secas junto com os cliques.",
            ));
        };
        if verdict.passed {
            let mut patch = serde_json::Map::new();
            patch.insert(
                "latencyOffsetMs".into(),
                serde_json::json!(verdict.result.offset_ms.round() as i64),
            );
            settings::write(conn, patch)?;
        }
        log::info!(
            "latency probe: passed {} (offset {:.1} ms, jitter {:.1} ms, {}/{})",
            verdict.passed,
            verdict.result.offset_ms,
            verdict.result.jitter_ms,
            verdict.result.detected,
            verdict.result.expected
        );
        return Ok(PerformanceOutcome {
            latency: Some(verdict),
            ..not_stored
        });
    }
    // Leak check run: only the verdict is kept, in settings (T-004-06). Any non-passed
    // verdict replaces an older pass: competitive play needs the latest check to pass.
    if let Some((device_id, video_volume)) = &ctx.leak_check {
        let Some(verdict) = summary.leak else {
            return Err(AppError::new(
                "internal",
                "O teste de vazamento não deu resultado. Tente de novo em silêncio.",
            ));
        };
        let check = settings::LeakCheck {
            device_id: device_id.clone(),
            video_volume: *video_volume,
            passed: verdict.passed,
            at_ms: now_ms(),
        };
        let mut patch = serde_json::Map::new();
        patch.insert("leakCheck".into(), serde_json::to_value(&check)?);
        settings::write(conn, patch)?;
        log::info!(
            "leak check: passed {} (guide score {:.3})",
            verdict.passed,
            verdict.guide_score
        );
        return Ok(PerformanceOutcome {
            leak: Some(verdict),
            ..not_stored
        });
    }
    let (Some(result), Some((ref_id, revision))) = (summary.result, ctx.reference) else {
        if let Some(round_id) = ctx.round_id {
            conn.execute(COMPLETE_ROUND, (round_id, false))?;
        }
        return Ok(PerformanceOutcome {
            exploratory: summary.exploratory,
            reason: ctx.start_reason.clone().or(summary.reason),
            ..not_stored
        });
    };
    let duration_ms: Option<i64> = library::get_song(conn, &ctx.song_id)?.duration_ms;
    // Unknown duration → cannot prove 50% was played → training.
    let played_enough = duration_ms
        .is_some_and(|d| d > 0 && summary.played_ms as f64 >= MIN_PLAYED_RATIO * d as f64);
    let competitive = summary.competitive && played_enough;
    // The Result screen always explains a training run: root cause known at start first
    // (no validated reference, leak check), then the session's (seek…), then this gate.
    let reason = if competitive {
        None
    } else if let Some(r) = &ctx.start_reason {
        Some(r.clone())
    } else if !summary.competitive {
        Some(summary.reason.unwrap_or_else(|| REASON_TRAINING.to_owned()))
    } else if duration_ms.is_none() {
        Some(REASON_NO_DURATION.to_owned())
    } else {
        Some(REASON_HALF.to_owned())
    };
    let difficulty = difficulty_str(ctx.difficulty);
    // SPEC-018: a lyrics run keeps its transcript (song time) and model id with the
    // metrics, so the lyrics score can be recomputed without the model (ADR-0007 §5).
    let lyrics_key = result.lyrics.as_ref().map(|l| {
        (
            l.mode.as_str(),
            (l.lyrics_id, l.lyrics_revision, l.lyrics_algorithm_version),
        )
    });
    let mut metrics = serde_json::to_value(&result)?;
    if let (Some(t), Some(m)) = (&summary.lyrics_transcript, metrics.as_object_mut()) {
        m.insert("transcript".into(), serde_json::to_value(t)?);
    }

    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO performances (round_id, song_id, participant_id, reference_id, reference_revision, algorithm_version,
         difficulty, competitive, score, metrics_json, capture_json, created_ms,
         lyrics_mode, lyrics_id, lyrics_revision, lyrics_algorithm_version)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
        rusqlite::params![
            ctx.round_id,
            &ctx.song_id,
            ctx.participant_id,
            ref_id,
            revision,
            result.algorithm_version,
            difficulty,
            competitive,
            result.score as f64,
            metrics.to_string(),
            serde_json::to_string(&summary.capture)?,
            now_ms(),
            lyrics_key.map_or("off", |k| k.0),
            lyrics_key.map(|k| k.1.0),
            lyrics_key.map(|k| k.1.1),
            lyrics_key.map(|k| k.1.2),
        ],
    )?;
    let performance_id = tx.last_insert_rowid();
    if let Some(round_id) = ctx.round_id {
        tx.execute(COMPLETE_ROUND, (round_id, competitive))?;
    }
    tx.commit()?;

    let compat = CompatKey {
        reference_id: ref_id,
        reference_revision: revision,
        algorithm_version: result.algorithm_version,
        difficulty: difficulty.to_owned(),
        lyrics_mode: lyrics_key.map_or("off", |k| k.0).to_owned(),
        lyrics: lyrics_key.map(|k| k.1),
    };
    let records = sessions::competitive_records(conn, &ctx.song_id, &compat)?;
    let best = |filter: &dyn Fn(Option<i64>) -> bool| {
        records
            .iter()
            .filter(|(_, _, r)| filter(r.participant_id))
            .map(|(_, _, r)| r.score)
            .reduce(f32::max)
    };
    Ok(PerformanceOutcome {
        performance_id: Some(performance_id),
        competitive,
        result: Some(result),
        personal_best: ctx.participant_id.and_then(|p| best(&|q| q == Some(p))),
        song_record: best(&|_| true),
        reason,
        lyrics_reason: summary.lyrics_reason,
        ..not_stored
    })
}

/// SPEC-018 R7 steps 2–3 (step 1, the pitch score, is already in `result`): run the
/// recognizer on the voice, discard the voice, then score the lyrics into `result`
/// (`score` = final score of the mode). Returns the transcript in song time, only the
/// segments near a lyric line ([`scored_segments`]).
/// Err = pt-BR reason; `result` is left pitch only.
pub fn analyze_lyrics(
    run: &LyricsRun,
    mut voice: LyricsVoice,
    result: &mut ScoreResult,
    recognizer: &mut dyn Transcriber,
    progress: &mut dyn FnMut(f32),
    cancel: &AtomicBool,
) -> Result<Vec<Segment>, &'static str> {
    // QA #10: past the 20-min buffer nothing was heard: those lines stay out (their
    // notes count normally), instead of scoring 0.
    let full_until = voice.full_until();
    let pcm = std::mem::take(&mut voice.pcm);
    let heard = if pcm.is_empty() {
        Ok(Vec::new()) // nothing was played: nothing to recognize
    } else {
        recognizer.transcribe(&pcm, run.language.as_deref(), progress, cancel)
    };
    drop(pcm); // the voice is gone before anything is saved (ADR-0007 §4)
    let heard = heard.map_err(|e| match e {
        TranscribeError::Cancelled => REASON_LYRICS_CANCELLED,
        TranscribeError::Failed(why) => {
            log::warn!("lyrics analysis failed: {why}");
            REASON_LYRICS_FAILED
        }
    })?;
    let transcript: Vec<Segment> = heard
        .into_iter()
        .map(|s| Segment {
            start_ms: voice.song_ms(s.start_ms),
            end_ms: voice.song_ms(s.end_ms),
            text: s.text,
        })
        .collect();
    let lines: Vec<LyricLine> = run
        .lines
        .iter()
        .filter(|l| full_until.is_none_or(|end| l.end_ms <= end))
        .cloned()
        .collect();
    let lyrics = score_lyrics(&lines, &transcript, &result.notes, &|a, b| {
        voice.voiced_fraction(a, b)
    });
    let pitch_score = result.score;
    result.score = final_score(run.mode, result, &lyrics, &lines);
    result.lyrics = Some(LyricsResult {
        mode: run.mode,
        ratio: lyrics.ratio,
        words_total: lyrics.words_total,
        words_hit: lyrics.words_hit,
        pitch_score,
        lines: lyrics.lines,
        lyrics_id: run.lyrics_id,
        lyrics_revision: run.revision,
        lyrics_algorithm_version: LYRICS_ALGORITHM_VERSION,
        speech_model_id: run.model_id.clone(),
    });
    // QA #7 (Law 14): keep only what the score reads, not talk in the instrumentals.
    Ok(scored_segments(&lines, &transcript))
}

/// Loads the recognizer of a speech model id (Err = log message).
pub(crate) type LoadRecognizer<'a> = &'a dyn Fn(&str) -> Result<Box<dyn Transcriber>, String>;

/// Runs `f` on the cached recognizer of `model_id`, loading it when needed (one model in
/// memory; the lock is held while `f` runs). The single cache of the app: the end of a song
/// and the lyrics from the voice (T-018-16) share it. Err = log message of a failed load.
pub(crate) fn with_recognizer<T>(
    live: &LiveState,
    load: LoadRecognizer,
    model_id: &str,
    f: impl FnOnce(&mut dyn Transcriber) -> T,
) -> Result<T, String> {
    let mut slot = lock(&live.recognizer);
    if slot.as_ref().is_none_or(|(id, _)| id != model_id) {
        *slot = None; // one model in memory at a time
        *slot = Some((model_id.to_owned(), load(model_id)?));
    }
    match slot.as_mut() {
        Some((_, recognizer)) => Ok(f(recognizer.as_mut())),
        None => Err("speech model not loaded".into()),
    }
}

/// The end-of-song lyrics analysis of a finished run, into `summary` (result, transcript
/// or `lyrics_reason`). `load(model id)` loads the recognizer when it is not cached.
/// The voice is dropped here whatever happens.
fn finish_lyrics(
    live: &LiveState,
    load: LoadRecognizer,
    run: Option<&LyricsRun>,
    summary: &mut PerformanceSummary,
    progress: &mut dyn FnMut(f32),
) {
    let (Some(run), Some(voice), Some(result)) =
        (run, summary.voice.take(), summary.result.as_mut())
    else {
        return;
    };
    // A queue job recognizing in the background yields the recognizer at once (T-018-16b).
    let _first = Preempt::raise(&live.preempt);
    let analyzed = with_recognizer(live, load, &run.model_id, |recognizer| {
        analyze_lyrics(
            run,
            voice,
            result,
            recognizer,
            progress,
            &live.cancel_lyrics,
        )
    });
    match analyzed {
        Ok(Ok(t)) => summary.lyrics_transcript = Some(t),
        Ok(Err(reason)) => summary.lyrics_reason = Some(reason.to_owned()),
        Err(e) => {
            log::warn!("speech model {} not loaded: {e}", run.model_id);
            summary.lyrics_reason = Some(REASON_LYRICS_FAILED.to_owned());
        }
    }
}

#[tauri::command]
pub async fn start_performance(
    app: AppHandle,
    webview: Webview,
    args: StartPerformance,
    on_tick: Channel<LiveTick>,
) -> AppResult<PerformanceStarted> {
    let owner = webview.label().to_owned();
    blocking(move || {
        let live = app.state::<LiveState>();
        // One microphone user at a time: replaces a forgotten run of this window and the
        // meter; another window's run is left alone (QA Q1).
        let forgotten = claim(&mut running(&live), &owner)?;
        drop(forgotten); // joins the audio thread outside the lock
        app.state::<MicMonitor>().stop();
        // Installed = the setting names a known model and all its files are there.
        let installed = speech_model::installed_dir(&app)?;
        let speech_ready = |id: &str| installed.as_ref().is_some_and(|(_, m)| m.id == id);
        let (cfg, ctx, started) =
            prepare_run(&lock(app.state::<AppState>().db()?), &args, &speech_ready)?;
        let perf = LivePerformance::start(cfg, move |t| {
            let _ = on_tick.send(t); // UI gone: the run continues until finish/abort
        })?;
        let generation = live.generation.fetch_add(1, Ordering::Relaxed) + 1;
        {
            let mut slot = running(&live);
            // Another window may have started while the microphone was opening.
            claim(&mut slot, &owner)?;
            *slot = Some(Running {
                owner,
                generation,
                perf,
                ctx,
            });
        }
        spawn_error_watch(app.clone(), move |app| {
            let live = app.state::<LiveState>();
            let mut slot = running(&live);
            let r = slot.as_ref().filter(|r| r.generation == generation)?;
            let err = r.perf.take_error()?;
            slot.take(); // stops the stream; the run is lost (not scored)
            Some(Some(err))
        });
        log::info!("performance started (competitive: {})", started.competitive);
        Ok(started)
    })
    .await
}

#[tauri::command]
pub async fn sync_performance(
    live: State<'_, LiveState>,
    webview: Webview,
    video_time_s: f64,
    playing: bool,
    seeked: bool,
    guide: bool,
) -> AppResult<()> {
    mine(&running(&live), webview.label())?
        .perf
        .sync(video_time_s, playing, seeked, guide);
    Ok(())
}

/// Takes the run to finish. A lyrics run raises `preempt` first, under the same lock
/// (QA N6): `lyrics_busy` never reads false between the run leaving `running` and the
/// end-of-song analysis, so a queue job cannot start recognizing during `perf.finish`.
fn take_for_finish<'a>(
    live: &'a LiveState,
    owner: &str,
) -> AppResult<(Running, Option<Preempt<'a>>)> {
    let mut slot = running(live);
    let first = mine(&slot, owner)?
        .ctx
        .lyrics
        .is_some()
        .then(|| Preempt::raise(&live.preempt));
    Ok((slot.take().ok_or_else(not_running)?, first))
}

/// SPEC-018 R7 order: pitch score (`perf.finish`), lyrics analysis with progress on
/// `on_lyrics_progress`, voice discarded, then the run is stored.
#[tauri::command]
pub async fn finish_performance(
    app: AppHandle,
    webview: Webview,
    on_lyrics_progress: Channel<f32>,
) -> AppResult<PerformanceOutcome> {
    let owner = webview.label().to_owned();
    blocking(move || {
        let live = app.state::<LiveState>();
        let (r, _first) = take_for_finish(&live, &owner)?;
        *lock(&live.lyrics_owner) = owner;
        live.cancel_lyrics.store(false, Ordering::Relaxed);
        let mut summary = r.perf.finish();
        finish_lyrics(
            &live,
            &|id| load_recognizer(&app, id),
            r.ctx.lyrics.as_ref(),
            &mut summary,
            &mut |f| {
                let _ = on_lyrics_progress.send(f); // UI gone: the analysis goes on
            },
        );
        let outcome = persist(&mut lock(app.state::<AppState>().db()?), &r.ctx, summary)?;
        // SPEC-021: the queue marks the item done without waiting for the next get_queue.
        crate::queue::changed(&app);
        log::info!(
            "performance finished: id {:?}, competitive {}",
            outcome.performance_id,
            outcome.competitive
        );
        Ok(outcome)
    })
    .await
}

#[tauri::command]
pub async fn abort_performance(app: AppHandle, webview: Webview) -> AppResult<()> {
    abort_owned_by(app, webview.label().to_owned()).await
}

/// Aborts `owner`'s run and cancels its lyrics analysis in progress (the run is then saved
/// as pitch only). Another window's run or analysis is left alone (QA Q1/Q2); with the
/// slot empty it is a no-op.
pub async fn abort_owned_by(app: AppHandle, owner: String) -> AppResult<()> {
    // Dropping the capture joins the audio thread (43–500 ms): keep it off the async workers.
    blocking(move || {
        let live = app.state::<LiveState>();
        if *lock(&live.lyrics_owner) == owner {
            live.cancel_lyrics.store(true, Ordering::Relaxed);
        }
        let mine = abort_mine(&mut running(&live), &owner)?;
        drop(mine);
        Ok(())
    })
    .await
}

fn not_running() -> AppError {
    AppError::new("no_performance", "Nenhuma apresentação em andamento.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::performance::CaptureStats;

    /// Runs without a speech model (every pre-lyrics test).
    fn prepare(
        conn: &Connection,
        a: &StartPerformance,
    ) -> AppResult<(PerformanceConfig, RunContext, PerformanceStarted)> {
        prepare_run(conn, a, &|_| false)
    }

    const REF: &str =
        r#"{"format":"mon-melody","version":1,"notes":[{"startMs":1000,"durMs":500,"midi":60}]}"#;

    fn env(ref_status: Option<&str>, duration_ms: Option<i64>) -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(&dir.path().join("t.db")).unwrap();
        conn.execute(
            "INSERT INTO songs (id, path, file_name, title, extension, size_bytes, modified_ms, duration_ms, added_ms, updated_ms)
             VALUES ('s1', 'C:/v/s1.mp4', 's1.mp4', 's1', 'mp4', 1, 1, ?1, 1, 1)",
            [duration_ms],
        )
        .unwrap();
        if let Some(st) = ref_status {
            conn.execute(
                "INSERT INTO melody_references (song_id, source, format_version, status, offset_ms, notes_json, created_ms, updated_ms)
                 VALUES ('s1', 'json', 1, ?1, 120, ?2, 1, 1)",
                (st, REF),
            )
            .unwrap();
        }
        // Passed leak check for the default device at full volume (competitive gate).
        let mut conn = conn;
        set(&mut conn, check(None, 1.0, true));
        (dir, conn)
    }

    fn set(conn: &mut Connection, v: serde_json::Value) {
        settings::write(conn, v.as_object().cloned().unwrap()).unwrap();
    }

    fn check(device: Option<&str>, volume: f64, passed: bool) -> serde_json::Value {
        serde_json::json!({"leakCheck": {"deviceId": device, "videoVolume": volume, "passed": passed, "atMs": 1}})
    }

    #[test]
    fn leak_check_gates_competitive() {
        let reason_leak = "Para valer ranking, faça o teste de vazamento na tela Microfone. Com fones de ouvido ele passa fácil.";
        let competitive = |conn: &Connection| prepare(conn, &args()).unwrap().2;
        let (_d, mut conn) = env(Some("validated"), Some(10_000));

        set(&mut conn, check(None, 0.6, true));
        set(&mut conn, serde_json::json!({"videoVolume": 0.65}));
        assert!(competitive(&conn).competitive, "volume within +0.05");
        set(&mut conn, serde_json::json!({"videoVolume": 0.7}));
        let s = competitive(&conn);
        assert!(!s.competitive, "louder than checked");
        assert_eq!(s.reason.as_deref(), Some(reason_leak));

        set(&mut conn, serde_json::json!({"videoVolume": 0.5}));
        set(&mut conn, check(None, 0.6, false));
        assert!(!competitive(&conn).competitive, "failed check");
        set(&mut conn, check(Some("USB Mic"), 0.6, true));
        assert!(!competitive(&conn).competitive, "checked another device");
        set(&mut conn, serde_json::json!({"inputDeviceId": "USB Mic"}));
        assert!(competitive(&conn).competitive, "same device");

        // Never checked → training.
        conn.execute("DELETE FROM settings WHERE key = 'leakCheck'", [])
            .unwrap();
        assert!(!competitive(&conn).competitive);
    }

    #[test]
    fn leak_check_run_saves_verdict_only() {
        let (_d, mut conn) = env(Some("experimental"), Some(10_000));
        set(
            &mut conn,
            serde_json::json!({"videoVolume": 0.8, "inputDeviceId": "Mic"}),
        );
        let run = StartPerformance {
            leak_check: true,
            ..args()
        };
        let (cfg, ctx, started) = prepare(&conn, &run).unwrap();
        assert!(cfg.leak_check && !cfg.competitive && !started.competitive);

        let verdict = |passed: bool| {
            let mut s = summary(false, 9_000, Some(3.0));
            s.leak = Some(LeakVerdict {
                passed,
                guide_score: if passed { 0.01 } else { 0.4 },
                reason: (!passed).then(|| "vazou".to_owned()),
            });
            s
        };
        let out = persist(&mut conn, &ctx, verdict(true)).unwrap();
        assert_eq!(
            (out.performance_id, out.result, out.competitive),
            (None, None, false)
        );
        assert!(out.leak.as_ref().is_some_and(|l| l.passed));
        let saved = settings::load(&conn).unwrap().leak_check.unwrap();
        assert_eq!(
            (saved.device_id.as_deref(), saved.video_volume, saved.passed),
            (Some("Mic"), 0.8, true)
        );
        let n: i64 = conn
            .query_row("SELECT count(*) FROM performances", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0, "leak runs never reach performances");

        // A later failed check replaces the pass.
        let out = persist(&mut conn, &ctx, verdict(false)).unwrap();
        assert_eq!(out.leak.and_then(|l| l.reason).as_deref(), Some("vazou"));
        assert!(!settings::load(&conn).unwrap().leak_check.unwrap().passed);

        // Not inside a round / for a participant, and needs a usable reference.
        let ana = sessions::create_participant(&conn, "Ana").unwrap().id;
        let in_round = StartPerformance {
            participant_id: Some(ana),
            ..run.clone()
        };
        assert_eq!(prepare_err(&conn, &in_round), "invalid_input");
        for status in [None, Some("invalid")] {
            let (_d, conn) = env(status, Some(10_000));
            assert_eq!(prepare_err(&conn, &run), "invalid_input");
        }
    }

    #[test]
    fn latency_probe_saves_offset_only_when_passed() {
        let (_d, mut conn) = env(None, Some(10_000));
        set(&mut conn, serde_json::json!({"latencyOffsetMs": 120}));
        let probe = StartPerformance {
            latency_probe: Some(vec![1000.0, 2000.0, 3000.0]),
            ..args()
        };
        let (cfg, ctx, started) = prepare(&conn, &probe).unwrap();
        assert_eq!(cfg.latency_offset_ms, 0.0, "probe measures raw latency");
        assert_eq!(
            cfg.latency_probe.as_deref(),
            Some(&[1000.0, 2000.0, 3000.0][..])
        );
        assert!(!cfg.leak_check && !started.competitive && ctx.latency_probe);

        let verdict = |passed: bool, offset_ms: f32| {
            let mut s = summary(false, 3_000, None);
            s.exploratory = None;
            s.latency = Some(LatencyVerdict {
                result: audio_engine::LatencyResult {
                    offset_ms,
                    jitter_ms: 4.0,
                    detected: 3,
                    expected: 3,
                },
                passed,
                reason: (!passed).then(|| "palmas fora do tempo".to_owned()),
            });
            s
        };
        let out = persist(&mut conn, &ctx, verdict(false, 300.0)).unwrap();
        assert!(out.latency.is_some_and(|l| !l.passed));
        assert_eq!(
            settings::load(&conn).unwrap().latency_offset_ms,
            120,
            "failed probe keeps the setting"
        );
        let out = persist(&mut conn, &ctx, verdict(true, 187.6)).unwrap();
        assert_eq!((out.performance_id, out.competitive), (None, false));
        assert_eq!(settings::load(&conn).unwrap().latency_offset_ms, 188);
        let json = serde_json::to_value(&out).unwrap();
        assert_eq!(
            json["latency"]["offsetMs"], 187.6_f32 as f64,
            "flattened as in ipc.ts"
        );
        let n: i64 = conn
            .query_row("SELECT count(*) FROM performances", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);

        for bad in [
            StartPerformance {
                leak_check: true,
                ..probe.clone()
            },
            StartPerformance {
                latency_probe: Some(vec![]),
                ..args()
            },
            StartPerformance {
                latency_probe: Some(vec![1.0; 501]),
                ..args()
            },
        ] {
            assert_eq!(prepare_err(&conn, &bad), "invalid_input");
        }
    }

    #[test]
    fn reference_capture_stores_notes_as_new_active_reference() {
        // Works over an existing reference and without one.
        let (_d, mut conn) = env(Some("validated"), Some(10_000));
        let old = reference::active(&conn, "s1").unwrap().unwrap();
        let run = StartPerformance {
            reference_capture: true,
            ..args()
        };
        let (cfg, ctx, started) = prepare(&conn, &run).unwrap();
        assert!(cfg.reference_capture && cfg.reference.is_none() && !cfg.competitive);
        assert!(!started.competitive && started.reason.is_some());
        assert_eq!(ctx.reference, None, "nothing scored against the old one");

        let sung = |n: u32| {
            let mut s = summary(false, 9_000, None);
            s.captured_notes = Some(
                (0..n)
                    .map(|i| scoring_engine::Note {
                        start_ms: 1_000 + i * 600,
                        dur_ms: 500,
                        midi: 60.0 + i as f32,
                        lyric: None,
                    })
                    .collect(),
            );
            s
        };
        // Too few notes: nothing stored, the old reference stays active.
        let out = persist(&mut conn, &ctx, sung(2)).unwrap();
        assert_eq!(out.captured_reference, None);
        assert_eq!(out.reason.as_deref(), Some(REASON_FEW_NOTES));
        assert_eq!(reference::active(&conn, "s1").unwrap().unwrap().id, old.id);
        let out = persist(&mut conn, &ctx, summary(false, 9_000, None)).unwrap();
        assert_eq!(out.reason.as_deref(), Some(REASON_FEW_NOTES), "no notes");

        let out = persist(&mut conn, &ctx, sung(3)).unwrap();
        let new = out.captured_reference.clone().unwrap();
        assert_eq!(
            (
                new.source.as_str(),
                new.status.as_str(),
                new.revision,
                new.offset_ms
            ),
            ("manual", "experimental", 1, 0)
        );
        assert_eq!(new.notes.len(), 3);
        assert_eq!((new.notes[2].start_ms, new.notes[2].midi), (2_200, 62.0));
        assert_eq!(reference::active(&conn, "s1").unwrap(), Some(new));
        assert_eq!(
            (out.performance_id, out.competitive, out.reason.as_deref()),
            (None, false, None)
        );
        let (refs, perfs): (i64, i64) = conn
            .query_row(
                "SELECT (SELECT count(*) FROM melody_references), (SELECT count(*) FROM performances)",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((refs, perfs), (2, 0), "old reference kept for history");
        let json = serde_json::to_value(&out).unwrap();
        assert_eq!(json["capturedReference"]["source"], "manual");

        // Song without a reference.
        let (_d, mut conn) = env(None, None);
        let (_, ctx, _) = prepare(&conn, &run).unwrap();
        persist(&mut conn, &ctx, sung(4)).unwrap();
        assert_eq!(
            reference::active(&conn, "s1").unwrap().unwrap().notes.len(),
            4
        );

        // Runs alone.
        let ana = sessions::create_participant(&conn, "Ana").unwrap().id;
        for bad in [
            StartPerformance {
                leak_check: true,
                ..run.clone()
            },
            StartPerformance {
                latency_probe: Some(vec![1.0]),
                ..run.clone()
            },
            StartPerformance {
                participant_id: Some(ana),
                ..run.clone()
            },
        ] {
            assert_eq!(prepare_err(&conn, &bad), "invalid_input");
        }
    }

    #[test]
    fn leak_check_is_read_only_for_update_settings() {
        let (_d, mut conn) = env(None, None);
        let patch = check(None, 1.0, true).as_object().cloned().unwrap();
        assert_eq!(
            settings::update(&mut conn, patch).unwrap_err().code,
            "invalid_setting"
        );
    }

    fn prepare_err(conn: &Connection, a: &StartPerformance) -> &'static str {
        match prepare(conn, a) {
            Err(e) => e.code,
            Ok(_) => panic!("expected an error"),
        }
    }

    fn args() -> StartPerformance {
        StartPerformance {
            song_id: "s1".into(),
            round_id: None,
            participant_id: None,
            leak_check: false,
            latency_probe: None,
            reference_capture: false,
        }
    }

    fn summary(competitive: bool, played_ms: u64, score: Option<f32>) -> PerformanceSummary {
        PerformanceSummary {
            competitive,
            reason: None,
            played_ms,
            result: score.map(|score| ScoreResult {
                score,
                pitch: 0.9,
                rhythm: 0.9,
                sustain: 0.9,
                coverage: 1.0,
                notes_total: 1,
                notes_hit: 1,
                algorithm_version: scoring_engine::ALGORITHM_VERSION,
                ..Default::default()
            }),
            exploratory: score.is_none().then_some(ExploratoryMetrics {
                voiced_ratio: 0.5,
                pitch_stability: 0.8,
            }),
            leak: None,
            latency: None,
            captured_notes: None,
            voice: None,
            lyrics_transcript: None,
            lyrics_reason: None,
            capture: CaptureStats {
                device_id: None,
                sample_rate: 48_000,
                noise_floor_dbfs: -60.0,
                gate_margin_db: 10.0,
                latency_offset_ms: 0.0,
                clipped_ratio: 0.0,
                leak_suspected: false,
                missing_ratio: 0.0,
            },
        }
    }

    #[test]
    fn prepare_reports_competitiveness() {
        let (_d, conn) = env(Some("validated"), Some(10_000));
        let (cfg, ctx, started) = prepare(&conn, &args()).unwrap();
        assert!(started.competitive && cfg.competitive && started.reason.is_none());
        assert_eq!(
            cfg.reference.as_ref().map(|(r, o)| (r.notes.len(), *o)),
            Some((1, 120))
        );
        assert_eq!(ctx.reference.map(|(_, rev)| rev), Some(1));

        for (status, competitive) in [
            (Some("experimental"), false),
            (Some("invalid"), false),
            (None, false),
        ] {
            let (_d, conn) = env(status, Some(10_000));
            let (cfg, _, started) = prepare(&conn, &args()).unwrap();
            assert_eq!(started.competitive, competitive);
            assert!(started.reason.is_some());
            assert_eq!(cfg.reference.is_some(), status.is_some());
        }
        let (_d, conn) = env(None, None);
        let bad = StartPerformance {
            song_id: "nope".into(),
            ..args()
        };
        assert_eq!(prepare_err(&conn, &bad), "not_found");
        let bad = StartPerformance {
            round_id: Some(9),
            ..args()
        };
        assert_eq!(prepare_err(&conn, &bad), "not_found");
    }

    #[test]
    fn competitive_needs_half_the_song() {
        let (_d, mut conn) = env(Some("validated"), Some(10_000));
        let (_, ctx, _) = prepare(&conn, &args()).unwrap();
        let short = persist(&mut conn, &ctx, summary(true, 4_999, Some(70.0))).unwrap();
        assert!(!short.competitive, "below 50% → training");
        assert!(short.performance_id.is_some(), "training is stored too");
        assert_eq!(short.song_record, None, "training does not set records");
        let full = persist(&mut conn, &ctx, summary(true, 5_000, Some(80.0))).unwrap();
        assert!(full.competitive);
        assert_eq!(full.song_record, Some(80.0));
        let seeked = persist(&mut conn, &ctx, summary(false, 10_000, Some(95.0))).unwrap();
        assert!(!seeked.competitive);
        assert_eq!(seeked.song_record, Some(80.0));
        let n: i64 = conn
            .query_row("SELECT count(*) FROM performances", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 3);
        let stored: String = conn
            .query_row("SELECT capture_json FROM performances LIMIT 1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(stored.contains("\"noiseFloorDbfs\""));
    }

    #[test]
    fn training_runs_always_explain_why() {
        let (_d, mut conn) = env(Some("validated"), Some(10_000));
        let (_, ctx, _) = prepare(&conn, &args()).unwrap();
        // Competitive run: no reason.
        let ok = persist(&mut conn, &ctx, summary(true, 9_000, Some(80.0))).unwrap();
        assert!(ok.competitive);
        assert_eq!(ok.reason, None);
        // The session's own reason (e.g. a seek) is passed through.
        let mut seek = summary(false, 9_000, Some(80.0));
        seek.reason = Some("Houve um salto no vídeo.".into());
        let out = persist(&mut conn, &ctx, seek).unwrap();
        assert_eq!(out.reason.as_deref(), Some("Houve um salto no vídeo."));
        // This module's 50% gate.
        let short = persist(&mut conn, &ctx, summary(true, 4_000, Some(80.0))).unwrap();
        assert!(!short.competitive);
        assert_eq!(short.reason.as_deref(), Some(REASON_HALF));

        // Reason known at start wins (reference not validated).
        let (_d, mut conn) = env(Some("experimental"), Some(10_000));
        let (_, ctx, started) = prepare(&conn, &args()).unwrap();
        let out = persist(&mut conn, &ctx, summary(false, 9_000, Some(80.0))).unwrap();
        assert_eq!(out.reason, started.reason);
        // Unknown duration.
        let (_d, mut conn) = env(Some("validated"), None);
        let (_, ctx, _) = prepare(&conn, &args()).unwrap();
        let out = persist(&mut conn, &ctx, summary(true, 9_000, Some(80.0))).unwrap();
        assert_eq!(out.reason.as_deref(), Some(REASON_NO_DURATION));
        // capture_json carries whatever CaptureStats serializes (missingRatio included).
        let capture: serde_json::Value = serde_json::from_str(
            &conn
                .query_row("SELECT capture_json FROM performances LIMIT 1", [], |r| {
                    r.get::<_, String>(0)
                })
                .unwrap(),
        )
        .unwrap();
        assert!(capture.get("missingRatio").is_some());
    }

    #[test]
    fn unknown_duration_is_training_and_no_reference_stores_nothing() {
        let (_d, mut conn) = env(Some("validated"), None);
        let (_, ctx, _) = prepare(&conn, &args()).unwrap();
        assert!(
            !persist(&mut conn, &ctx, summary(true, 60_000, Some(90.0)))
                .unwrap()
                .competitive
        );

        let (_d, mut conn) = env(None, Some(10_000));
        let (_, ctx, _) = prepare(&conn, &args()).unwrap();
        let out = persist(&mut conn, &ctx, summary(false, 10_000, None)).unwrap();
        assert_eq!(
            (out.performance_id, out.result, out.competitive),
            (None, None, false)
        );
        assert!(out.exploratory.is_some());
        let n: i64 = conn
            .query_row("SELECT count(*) FROM performances", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn round_completes_and_records_per_participant() {
        let (_d, mut conn) = env(Some("validated"), Some(10_000));
        let a = sessions::create_participant(&conn, "Ana").unwrap().id;
        let b = sessions::create_participant(&conn, "Bia").unwrap().id;
        let s = sessions::create_session(
            &mut conn,
            serde_json::from_value(serde_json::json!({
                "mode": "duel", "name": null, "participantIds": [a, b], "songIds": ["s1"], "order": "manual"
            }))
            .unwrap(),
        )
        .unwrap();
        let (ra, rb) = (&s.rounds[0], &s.rounds[1]);
        let wrong = StartPerformance {
            song_id: "s1".into(),
            round_id: Some(ra.id),
            participant_id: Some(b),
            leak_check: false,
            latency_probe: None,
            reference_capture: false,
        };
        assert_eq!(prepare_err(&conn, &wrong), "invalid_input");

        let start = |round: &sessions::Round| StartPerformance {
            song_id: "s1".into(),
            round_id: Some(round.id),
            participant_id: round.participant_id,
            leak_check: false,
            latency_probe: None,
            reference_capture: false,
        };
        let (_, ctx_a, _) = prepare(&conn, &start(ra)).unwrap();
        // Training run: round stays pending.
        persist(&mut conn, &ctx_a, summary(true, 1_000, Some(99.0))).unwrap();
        assert_eq!(
            sessions::get_session(&conn, s.id).unwrap().rounds[0].status,
            "pending"
        );
        let out = persist(&mut conn, &ctx_a, summary(true, 9_000, Some(70.0))).unwrap();
        assert_eq!(
            (out.personal_best, out.song_record),
            (Some(70.0), Some(70.0))
        );
        let (_, ctx_b, _) = prepare(&conn, &start(rb)).unwrap();
        let out = persist(&mut conn, &ctx_b, summary(true, 9_000, Some(60.0))).unwrap();
        assert_eq!(
            (out.personal_best, out.song_record),
            (Some(60.0), Some(70.0))
        );

        let s = sessions::get_session(&conn, s.id).unwrap();
        assert!(s.rounds.iter().all(|r| r.status == "completed"));
        assert_eq!(s.standings[0].participant_id, a);
        assert_eq!(
            prepare_err(&conn, &start(ra)),
            "invalid_input",
            "completed round"
        );
    }

    /// SPEC-016 R5: a queue round ends with the song, competitive or not, stored or not;
    /// other sessions still need a competitive run (SPEC-008).
    #[test]
    fn queue_rounds_complete_with_the_song() {
        let round_in = |conn: &Connection, mode: &str, pid: i64| -> i64 {
            conn.execute(
                "INSERT INTO game_sessions (mode, status, started_ms) VALUES (?1, 'active', 1)",
                [mode],
            )
            .unwrap();
            let sid = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO rounds (session_id, position, song_id, participant_id, status) VALUES (?1, 1, 's1', ?2, 'pending')",
                (sid, pid),
            )
            .unwrap();
            conn.last_insert_rowid()
        };
        let status = |conn: &Connection, round: i64| -> String {
            conn.query_row("SELECT status FROM rounds WHERE id = ?1", [round], |r| {
                r.get(0)
            })
            .unwrap()
        };
        let perfs = |conn: &Connection, round: i64| -> Vec<bool> {
            conn.prepare("SELECT competitive FROM performances WHERE round_id = ?1")
                .unwrap()
                .query_map([round], |r| r.get(0))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap()
        };
        let run = |conn: &mut Connection, round: i64, pid: i64, s: PerformanceSummary| {
            let args = StartPerformance {
                song_id: "s1".into(),
                round_id: Some(round),
                participant_id: Some(pid),
                leak_check: false,
                latency_probe: None,
                reference_capture: false,
            };
            let (_, ctx, _) = prepare(conn, &args).unwrap();
            persist(conn, &ctx, s).unwrap()
        };

        // Queue + experimental reference: stored as training, round completed.
        let (_d, mut conn) = env(Some("experimental"), Some(10_000));
        let ana = sessions::create_participant(&conn, "Ana").unwrap().id;
        let q = round_in(&conn, "queue", ana);
        let out = run(&mut conn, q, ana, summary(false, 9_000, Some(70.0)));
        assert!(!out.competitive && out.performance_id.is_some());
        assert_eq!(status(&conn, q), "completed");
        assert_eq!(perfs(&conn, q), [false]);

        // Queue without reference: nothing stored, round completed.
        let (_d, mut conn) = env(None, Some(10_000));
        let ana = sessions::create_participant(&conn, "Ana").unwrap().id;
        let q = round_in(&conn, "queue", ana);
        let out = run(&mut conn, q, ana, summary(false, 10_000, None));
        assert_eq!(out.performance_id, None);
        assert_eq!(status(&conn, q), "completed");
        assert!(perfs(&conn, q).is_empty());

        // Queue, the host skipped the item while it played (QA I3): the run is stored, but the
        // round stays skipped and is not on the night scoreboard.
        let (_d, mut conn) = env(Some("experimental"), Some(10_000));
        let ana = sessions::create_participant(&conn, "Ana").unwrap().id;
        let q = round_in(&conn, "queue", ana);
        let args = StartPerformance {
            song_id: "s1".into(),
            round_id: Some(q),
            participant_id: Some(ana),
            leak_check: false,
            latency_probe: None,
            reference_capture: false,
        };
        let (_, ctx, _) = prepare(&conn, &args).unwrap();
        conn.execute("UPDATE rounds SET status = 'skipped' WHERE id = ?1", [q])
            .unwrap(); // queue::skip
        let out = persist(&mut conn, &ctx, summary(false, 9_000, Some(70.0))).unwrap();
        assert!(out.performance_id.is_some());
        assert_eq!(status(&conn, q), "skipped");
        let sid: i64 = conn
            .query_row("SELECT session_id FROM rounds WHERE id = ?1", [q], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(sessions::night_scoreboard(&conn, sid).unwrap().is_empty());

        // Party, training run (below 50%): round stays pending.
        let (_d, mut conn) = env(Some("validated"), Some(10_000));
        let ana = sessions::create_participant(&conn, "Ana").unwrap().id;
        let p = round_in(&conn, "party", ana);
        let out = run(&mut conn, p, ana, summary(true, 1_000, Some(90.0)));
        assert!(!out.competitive);
        assert_eq!(status(&conn, p), "pending");
        assert_eq!(perfs(&conn, p), [false]);
    }

    // ---------- Lyrics scoring (SPEC-018 R6–R9) ----------

    const LINES: &str = r#"[{"startMs":1000,"endMs":1500,"text":"sol do mar"}]"#;

    fn raw(conn: &Connection, key: &str, value: &str) {
        conn.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
            (key, value),
        )
        .unwrap();
    }

    fn add_lyrics(conn: &Connection, status: &str) -> i64 {
        conn.execute(
            "INSERT INTO song_lyrics (song_id, source, language, lines_json, status, revision, active, created_ms)
             VALUES ('s1', 'manual', 'pt', ?1, ?2, 1, 1, 1)",
            (LINES, status),
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    /// Validated reference + lyrics with `status`, gate mode on, model "m1" installed.
    fn lyrics_env(status: &str) -> (tempfile::TempDir, Connection, i64) {
        let (d, conn) = env(Some("validated"), Some(10_000));
        let id = add_lyrics(&conn, status);
        raw(&conn, "lyricsScoring", r#""gate""#);
        raw(
            &conn,
            "speechModel",
            r#"{"id":"m1","name":"m","acceptedMs":0}"#,
        );
        (d, conn, id)
    }

    fn ready(id: &str) -> bool {
        id == "m1"
    }

    /// A scored run whose single note (song 1120–1620 ms) is worth `score / 100`.
    fn scored(score: f32) -> PerformanceSummary {
        let mut s = summary(true, 9_000, Some(score));
        s.result.as_mut().unwrap().notes = vec![scoring_engine::NoteScore {
            start_ms: 1120,
            dur_ms: 500,
            points: score / 100.0,
        }];
        s
    }

    /// One second of voice starting at song 500 ms, voiced from 500 to 1600 ms.
    fn voice() -> LyricsVoice {
        LyricsVoice::for_test(
            vec![0.0; 16_000],
            vec![(0, 500.0)],
            (500..1600).step_by(10).map(f64::from).collect(),
        )
    }

    /// Test double of the speech recognizer (Law 03: tests only).
    struct FakeRecognizer {
        text: Option<&'static str>,
        seen: usize,
    }

    impl Transcriber for FakeRecognizer {
        fn transcribe(
            &mut self,
            pcm16k: &[f32],
            _language: Option<&str>,
            progress: &mut dyn FnMut(f32),
            cancel: &AtomicBool,
        ) -> Result<Vec<Segment>, TranscribeError> {
            self.seen = pcm16k.len();
            progress(0.5);
            if cancel.load(Ordering::Relaxed) {
                return Err(TranscribeError::Cancelled);
            }
            progress(1.0);
            let text = self.text.ok_or(TranscribeError::Failed("boom".into()))?;
            Ok(vec![Segment {
                start_ms: 400,
                end_ms: 1200,
                text: text.into(),
            }])
        }
    }

    fn fake(text: Option<&'static str>) -> FakeRecognizer {
        FakeRecognizer { text, seen: 0 }
    }

    #[test]
    fn lyrics_mode_in_effect_needs_setting_lyrics_and_model() {
        let (_d, mut conn) = env(Some("validated"), Some(10_000));
        let start = |conn: &Connection, ready: &dyn Fn(&str) -> bool| {
            prepare_run(conn, &args(), ready).unwrap()
        };
        let mode = |s: &PerformanceStarted| (s.lyrics_mode, s.lyrics_reason.clone());
        assert_eq!(
            mode(&start(&conn, &|_| true).2),
            (LyricsMode::Off, None),
            "setting off"
        );
        raw(&conn, "lyricsScoring", r#""gate""#);
        let no_lyrics = Some(REASON_LYRICS_NO_LYRICS.to_owned());
        assert_eq!(
            mode(&start(&conn, &|_| true).2),
            (LyricsMode::Off, no_lyrics)
        );
        let lyrics_id = add_lyrics(&conn, "validated");
        let no_model = Some(REASON_LYRICS_NO_MODEL.to_owned());
        assert_eq!(
            mode(&start(&conn, &|_| true).2),
            (LyricsMode::Off, no_model.clone())
        );
        raw(
            &conn,
            "speechModel",
            r#"{"id":"m1","name":"m","acceptedMs":0}"#,
        );
        assert_eq!(
            mode(&start(&conn, &|_| false).2),
            (LyricsMode::Off, no_model)
        );

        let (cfg, ctx, s) = start(&conn, &ready);
        assert_eq!(mode(&s), (LyricsMode::Gate, None));
        assert!(s.competitive && cfg.lyrics);
        // The leak check gates lyrics like competition: a failed check, another device
        // or a louder video than checked turns lyrics off with a reason.
        let leak = Some(REASON_LYRICS_LEAK.to_owned());
        for c in [
            check(None, 1.0, false),
            check(Some("other-mic"), 1.0, true),
            check(None, 0.5, true),
        ] {
            set(&mut conn, c);
            let (cfg, ctx, s) = start(&conn, &ready);
            assert_eq!(mode(&s), (LyricsMode::Off, leak.clone()));
            assert!(!cfg.lyrics && ctx.lyrics.is_none());
        }
        set(&mut conn, check(None, 1.0, true));
        let run = ctx.lyrics.unwrap();
        assert_eq!(
            (run.lyrics_id, run.revision, run.validated),
            (lyrics_id, 1, true)
        );
        assert_eq!(
            (run.model_id.as_str(), run.language.as_deref()),
            ("m1", Some("pt"))
        );

        // Experimental lyrics: still scored with lyrics, but training (R9).
        conn.execute("UPDATE song_lyrics SET status = 'experimental'", [])
            .unwrap();
        let (cfg, _, s) = start(&conn, &ready);
        let unvalidated = Some(REASON_LYRICS_UNVALIDATED.to_owned());
        assert_eq!(mode(&s), (LyricsMode::Gate, unvalidated.clone()));
        assert!(!s.competitive && cfg.lyrics);
        assert_eq!(s.reason, unvalidated);
        // Special runs never score lyrics.
        let leak = StartPerformance {
            leak_check: true,
            ..args()
        };
        let (cfg, ctx, s) = prepare_run(&conn, &leak, &ready).unwrap();
        assert!(!cfg.lyrics && ctx.lyrics.is_none() && s.lyrics_mode == LyricsMode::Off);
    }

    fn files(dir: &std::path::Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    #[test]
    fn lyrics_run_is_scored_stored_and_ranked_apart() {
        let (dir, mut conn, lyrics_id) = lyrics_env("validated");
        // A pitch-only run of the same song first.
        raw(&conn, "lyricsScoring", r#""off""#);
        let (_, ctx, _) = prepare_run(&conn, &args(), &ready).unwrap();
        let pitch = persist(&mut conn, &ctx, scored(80.0)).unwrap();
        assert!(pitch.competitive);

        raw(&conn, "lyricsScoring", r#""gate""#);
        let (_, ctx, _) = prepare_run(&conn, &args(), &ready).unwrap();
        let mut sum = scored(80.0);
        let mut rec = fake(Some("Sol de mar!"));
        let mut progress = Vec::new();
        let transcript = analyze_lyrics(
            ctx.lyrics.as_ref().unwrap(),
            voice(),
            sum.result.as_mut().unwrap(),
            &mut rec,
            &mut |f| progress.push(f),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!((rec.seen, progress), (16_000, vec![0.5, 1.0]));
        // Buffer 400–1200 ms → song time 900–1700 ms.
        assert_eq!((transcript[0].start_ms, transcript[0].end_ms), (900, 1700));
        let r = sum.result.as_ref().unwrap();
        let l = r.lyrics.as_ref().unwrap();
        // Gate: 80 × 2/3 of the words ("de" is not "do").
        assert_eq!(r.score, 53.3);
        assert_eq!((l.pitch_score, l.words_hit, l.words_total), (80.0, 2, 3));
        assert_eq!(l.lines[0].missed, ["do"]);
        assert!(l.lines[0].voiced);
        assert_eq!((l.lyrics_id, l.lyrics_revision), (lyrics_id, 1));
        assert_eq!(
            (l.lyrics_algorithm_version, l.speech_model_id.as_str()),
            (1, "m1")
        );
        sum.lyrics_transcript = Some(transcript);
        let out = persist(&mut conn, &ctx, sum).unwrap();
        assert!(out.competitive && out.lyrics_reason.is_none());
        assert_eq!(out.result.as_ref().unwrap().score, 53.3);
        // The 80 of the pitch-only run is not this ranking's record.
        assert_eq!(out.song_record, Some(53.3));

        let row = |id: i64| -> (String, Option<i64>, Option<i64>, Option<u32>, String) {
            conn.query_row(
                "SELECT lyrics_mode, lyrics_id, lyrics_revision, lyrics_algorithm_version, metrics_json
                 FROM performances WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .unwrap()
        };
        let (m, id, rev, ver, metrics) = row(out.performance_id.unwrap());
        assert_eq!(
            (m.as_str(), id, rev, ver),
            ("gate", Some(lyrics_id), Some(1), Some(1))
        );
        let metrics: serde_json::Value = serde_json::from_str(&metrics).unwrap();
        assert_eq!(metrics["transcript"][0]["text"], "Sol de mar!");
        assert_eq!(metrics["transcript"][0]["startMs"], 900);
        assert_eq!(metrics["lyrics"]["speechModelId"], "m1");
        assert_eq!(metrics["lyrics"]["pitchScore"], 80.0);
        let (m, id, _, _, metrics) = row(pitch.performance_id.unwrap());
        assert_eq!((m.as_str(), id), ("off", None));
        assert!(!metrics.contains("transcript"));

        // Rankings never mix (R9).
        let board = |conn: &Connection, mode| -> Vec<f32> {
            sessions::leaderboard(conn, "s1", Difficulty::Normal, mode)
                .unwrap()
                .iter()
                .map(|r| r.score)
                .collect()
        };
        assert_eq!(board(&conn, LyricsMode::Off), [80.0]);
        assert_eq!(board(&conn, LyricsMode::Gate), [53.3]);
        assert!(board(&conn, LyricsMode::Combined).is_empty());
        // Edited lyrics (new revision): the old lyrics runs leave the current ranking.
        conn.execute("UPDATE song_lyrics SET revision = 2", [])
            .unwrap();
        assert!(board(&conn, LyricsMode::Gate).is_empty());
        assert_eq!(board(&conn, LyricsMode::Off), [80.0]);
        let history = sessions::list_performances(
            &conn,
            &sessions::ListPerformances {
                song_id: Some("s1".into()),
                participant_id: None,
                limit: 10,
            },
        )
        .unwrap();
        let keys: Vec<_> = history
            .iter()
            .map(|r| (r.lyrics_mode, r.is_current_key))
            .collect();
        assert_eq!(keys, [(LyricsMode::Gate, false), (LyricsMode::Off, true)]);

        // ADR-0007: no audio file anywhere; only the database exists in the data dir.
        assert!(
            files(dir.path()).iter().all(|f| f.starts_with("t.db")),
            "{:?}",
            files(dir.path())
        );
    }

    /// Recognizer double returning fixed segments (buffer time).
    struct Says(Vec<Segment>);

    impl Transcriber for Says {
        fn transcribe(
            &mut self,
            _: &[f32],
            _: Option<&str>,
            _: &mut dyn FnMut(f32),
            _: &AtomicBool,
        ) -> Result<Vec<Segment>, TranscribeError> {
            Ok(self.0.clone())
        }
    }

    fn seg(start_ms: u32, end_ms: u32, text: &str) -> Segment {
        Segment {
            start_ms,
            end_ms,
            text: text.into(),
        }
    }

    /// QA #7 and #10: a 20-min buffer (song time = buffer time) with talk in an
    /// instrumental. Only segments near a line are kept for `metrics_json`, and the
    /// lines past the buffer stay out of the score instead of counting 0.
    #[test]
    fn transcript_keeps_only_line_segments_and_lines_past_the_buffer_stay_out() {
        let line = |start_ms: u32, text: &str| LyricLine {
            start_ms,
            end_ms: start_ms + 2000,
            text: text.into(),
        };
        let run = LyricsRun {
            mode: LyricsMode::Combined,
            lyrics_id: 1,
            revision: 1,
            validated: true,
            lines: vec![
                line(1000, "sol de mar"),
                line(1_199_000, "no fim do buffer"), // ends after 20 min
                line(1_300_000, "depois do buffer"),
            ],
            language: None,
            model_id: "m1".into(),
        };
        let pcm_len = (crate::performance::MAX_VOICE_MS * 16) as usize;
        let voice = LyricsVoice::for_test(
            vec![0.0; pcm_len],
            vec![(0, 0.0)],
            (1000..3000).step_by(10).map(f64::from).collect(),
        );
        let mut result = summary(true, 9_000, Some(80.0)).result.unwrap();
        let mut rec = Says(vec![
            seg(1000, 3000, "sol de mar"),
            seg(500_000, 503_000, "conversa no intervalo"),
        ]);
        let transcript = analyze_lyrics(
            &run,
            voice,
            &mut result,
            &mut rec,
            &mut |_| {},
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(transcript, [seg(1000, 3000, "sol de mar")]);
        let l = result.lyrics.as_ref().unwrap();
        assert_eq!((l.lines.len(), l.words_hit, l.words_total), (1, 3, 3));
        // Combined: 0.7 × 80 + 30 × 3/3.
        assert_eq!(result.score, 86.0);
    }

    #[test]
    fn failed_or_cancelled_analysis_is_saved_as_pitch_only() {
        let (_d, mut conn, _) = lyrics_env("validated");
        let (_, ctx, _) = prepare_run(&conn, &args(), &ready).unwrap();
        let run = ctx.lyrics.clone().unwrap();
        for (text, cancel, reason) in [
            (None, false, REASON_LYRICS_FAILED),
            (Some("sol do mar"), true, REASON_LYRICS_CANCELLED),
        ] {
            let mut sum = scored(80.0);
            let err = analyze_lyrics(
                &run,
                voice(),
                sum.result.as_mut().unwrap(),
                &mut fake(text),
                &mut |_| {},
                &AtomicBool::new(cancel),
            )
            .unwrap_err();
            assert_eq!(err, reason);
            let r = sum.result.as_ref().unwrap();
            assert!(r.lyrics.is_none() && r.score == 80.0);
            sum.lyrics_reason = Some(err.to_owned());
            let out = persist(&mut conn, &ctx, sum).unwrap();
            assert_eq!(out.lyrics_reason.as_deref(), Some(reason));
            let mode: String = conn
                .query_row(
                    "SELECT lyrics_mode FROM performances WHERE id = ?1",
                    [out.performance_id.unwrap()],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(mode, "off");
        }
        // The model does not load (files gone, broken install): the voice is dropped and
        // the run is pitch only.
        let mut sum = scored(80.0);
        sum.voice = Some(voice());
        finish_lyrics(
            &LiveState::default(),
            &|_| Err("gone".into()),
            Some(&run),
            &mut sum,
            &mut |_| {},
        );
        assert!(sum.voice.is_none() && sum.result.as_ref().unwrap().lyrics.is_none());
        assert_eq!(sum.lyrics_reason.as_deref(), Some(REASON_LYRICS_FAILED));
    }

    /// T-018-16: the lyrics from the voice share this cache (one model in memory).
    #[test]
    fn with_recognizer_shares_one_cached_model() {
        let live = LiveState::default();
        let loads = std::cell::Cell::new(Vec::new());
        let load = |id: &str| -> Result<Box<dyn Transcriber>, String> {
            let mut l = loads.take();
            l.push(id.to_owned());
            loads.set(l);
            if id == "bad" {
                return Err("no such model".into());
            }
            Ok(Box::new(fake(Some("sol"))))
        };
        let heard = |r: &mut dyn Transcriber| {
            r.transcribe_detecting(
                &[0.0; 160],
                Some("pt-BR"),
                &mut |_| {},
                &AtomicBool::new(false),
            )
            .unwrap()
        };
        for _ in 0..2 {
            let (lang, segs) = with_recognizer(&live, &load, "m1", heard).unwrap();
            assert_eq!(
                (lang.as_deref(), segs.len()),
                (Some("pt-BR"), 1),
                "default: the hint"
            );
        }
        with_recognizer(&live, &load, "m2", heard).unwrap();
        assert!(with_recognizer(&live, &load, "bad", heard).is_err());
        assert!(
            lock(&live.recognizer).is_none(),
            "a failed load leaves nothing cached"
        );
        assert_eq!(
            loads.take(),
            vec!["m1", "m2", "bad"],
            "loaded once per model change"
        );
    }

    /// A recognizer that, on its first call (the queue job), spins until its cancel flag is
    /// set (or 10 s); later calls (the end of the song) answer at once.
    struct SpinFirst {
        calls: usize,
        spinning: std::sync::Arc<AtomicBool>,
    }

    impl Transcriber for SpinFirst {
        fn transcribe(
            &mut self,
            _pcm16k: &[f32],
            _language: Option<&str>,
            _progress: &mut dyn FnMut(f32),
            cancel: &AtomicBool,
        ) -> Result<Vec<Segment>, TranscribeError> {
            self.calls += 1;
            if self.calls == 1 {
                self.spinning.store(true, Ordering::SeqCst);
                let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
                while !cancel.load(Ordering::SeqCst) {
                    assert!(std::time::Instant::now() < until, "never preempted");
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                return Err(TranscribeError::Cancelled);
            }
            Ok(vec![Segment {
                start_ms: 400,
                end_ms: 1200,
                text: "sol do mar".into(),
            }])
        }
    }

    /// T-018-16b: the singer comes first. A queue job recognizing in the background stops as
    /// soon as the end-of-song analysis asks for the recognizer.
    #[test]
    fn end_of_song_preempts_a_background_recognition() {
        let (_d, conn, _) = lyrics_env("validated");
        let (_, ctx, _) = prepare_run(&conn, &args(), &ready).unwrap();
        let run = ctx.lyrics.unwrap();
        let db = Mutex::new(conn);
        let live = LiveState::default();
        let spinning = std::sync::Arc::new(AtomicBool::new(false));
        std::thread::scope(|s| {
            let job = s.spawn(|| {
                let spin = spinning.clone();
                let load = move |_: &str| -> Result<Box<dyn Transcriber>, String> {
                    Ok(Box::new(SpinFirst {
                        calls: 0,
                        spinning: spin.clone(),
                    }))
                };
                crate::jobs::recognize_yielding(
                    &live,
                    &load,
                    "m1",
                    &db,
                    "s1",
                    vec![0.1; 44_100],
                    &mut |_| {},
                    &AtomicBool::new(false),
                )
            });
            while !spinning.load(Ordering::SeqCst) {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            let t0 = std::time::Instant::now();
            let mut sum = scored(80.0);
            sum.voice = Some(voice());
            let never = |_: &str| -> Result<Box<dyn Transcriber>, String> {
                panic!("the cached model is used")
            };
            finish_lyrics(&live, &never, Some(&run), &mut sum, &mut |_| {});
            let waited = t0.elapsed();
            assert!(
                waited < std::time::Duration::from_secs(2),
                "waited {waited:?}"
            );
            assert!(sum.lyrics_reason.is_none() && sum.lyrics_transcript.is_some());
            let got = job.join().unwrap();
            assert!(
                matches!(got, Ok(None)),
                "the job yields, no lyrics: {got:?}"
            );
        });
        assert!(!live.lyrics_busy(), "flag dropped after the analysis");
        let auto: i64 = lock(&db)
            .query_row(
                "SELECT COUNT(*) FROM song_lyrics WHERE source = 'auto'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(auto, 0);
    }

    /// T-018-16b + QA #6: while the singer needs the recognizer, the job skips the
    /// recognition at once (no wait: the song is playable right away).
    #[test]
    fn background_recognition_skips_while_the_singer_sings() {
        let (_d, conn, _) = lyrics_env("validated");
        let db = Mutex::new(conn);
        let live = LiveState::default();
        live.preempt_flag().store(true, Ordering::SeqCst); // end-of-song analysis running
        let calls = std::cell::Cell::new(0);
        let load = |_: &str| -> Result<Box<dyn Transcriber>, String> {
            calls.set(calls.get() + 1);
            Ok(Box::new(fake(Some("sol do mar"))))
        };
        let t0 = std::time::Instant::now();
        let got = crate::jobs::recognize_yielding(
            &live,
            &load,
            "m1",
            &db,
            "s1",
            vec![0.1; 44_100],
            &mut |_| {},
            &AtomicBool::new(false),
        );
        assert!(matches!(got, Ok(None)), "skipped: {got:?}");
        assert!(
            t0.elapsed() < std::time::Duration::from_millis(100),
            "no wait"
        );
        assert_eq!(calls.get(), 0, "the model is not even loaded");
        // The singer done: the next job recognizes and stores.
        live.preempt_flag().store(false, Ordering::SeqCst);
        let got = crate::jobs::recognize_yielding(
            &live,
            &load,
            "m1",
            &db,
            "s1",
            vec![0.1; 44_100],
            &mut |_| {},
            &AtomicBool::new(false),
        )
        .unwrap();
        assert!(got.is_some() && calls.get() == 1);
    }

    #[test]
    fn recognizer_is_loaded_once_and_kept_between_runs() {
        let (_d, conn, _) = lyrics_env("validated");
        let (_, ctx, _) = prepare_run(&conn, &args(), &ready).unwrap();
        let run = ctx.lyrics.unwrap();
        let live = LiveState::default();
        let loads = std::cell::Cell::new(0);
        let load = |id: &str| -> Result<Box<dyn Transcriber>, String> {
            assert_eq!(id, "m1");
            loads.set(loads.get() + 1);
            Ok(Box::new(fake(Some("sol do mar"))))
        };
        for _ in 0..2 {
            let mut sum = scored(80.0);
            sum.voice = Some(voice());
            finish_lyrics(&live, &load, Some(&run), &mut sum, &mut |_| {});
            assert!(sum.voice.is_none() && sum.lyrics_reason.is_none());
            assert_eq!(sum.result.as_ref().unwrap().score, 80.0, "all words right");
            assert_eq!(sum.lyrics_transcript.as_ref().unwrap()[0].start_ms, 900);
        }
        assert_eq!(loads.get(), 1);
        // Pitch-only runs never touch the recognizer.
        let mut sum = scored(80.0);
        finish_lyrics(&live, &load, None, &mut sum, &mut |_| {});
        assert!(sum.result.as_ref().unwrap().lyrics.is_none() && loads.get() == 1);
    }

    /// T-018-12: the real recognizer through the `Transcriber` the end-of-song flow uses,
    /// on a synthetic sung vowel (no text assertion: only that it runs and maps errors).
    /// Model: `MON_SPEECH_MODEL_DIR` (installed layout, `known_speech_models()[0]`) or the
    /// measurement copy in C:/tmp/mon-speech (T-019-01); never the app's data folder.
    /// `cargo test -p master-of-notes real_recognizer -- --ignored --nocapture`
    #[test]
    #[ignore = "needs the speech model files (~232 MB)"]
    fn real_recognizer_transcribes_a_synthetic_voice() {
        use std::f64::consts::TAU;
        use std::path::Path;
        let threads = crate::prepare::intra_threads();
        let loaded = match std::env::var_os("MON_SPEECH_MODEL_DIR") {
            Some(dir) => speech::Recognizer::load(
                Path::new(&dir),
                &speech::known_speech_models()[0],
                threads,
            ),
            None => {
                let d = Path::new("C:/tmp/mon-speech/models/whisper-base");
                if !d.is_dir() {
                    eprintln!("skipped: no speech model (set MON_SPEECH_MODEL_DIR)");
                    return;
                }
                speech::Recognizer::load_files(
                    &d.join("onnx/encoder_model_quantized.onnx"),
                    &d.join("onnx/decoder_model_merged.onnx"),
                    d,
                    threads,
                )
            }
        };
        let mut recognizer = loaded.expect("the speech model loads");
        // 3 s of a sung /a/ (20 harmonics, formants 700/1220/2600 Hz) on three notes, 1 s silence.
        let formant = |f: f64| {
            [
                (700.0, 8.0, 130.0),
                (1220.0, 6.0, 150.0),
                (2600.0, 3.0, 250.0),
            ]
            .iter()
            .map(|&(fc, a, bw)| a * (-((f - fc) / bw).powi(2)).exp())
            .sum::<f64>()
                + 1.0
        };
        let pcm: Vec<f32> = (0..64_000)
            .map(|i| {
                let t = i as f64 / 16_000.0;
                let Some(f0) = [220.0, 247.0, 262.0].get(t as usize) else {
                    return 0.0;
                };
                let x: f64 = (1..=20)
                    .map(|k| {
                        let f = f0 * k as f64;
                        formant(f) / k as f64 * (TAU * f * t).sin()
                    })
                    .sum();
                (0.02 * x) as f32
            })
            .collect();
        let t: &mut dyn Transcriber = &mut recognizer;
        let started = std::time::Instant::now();
        let mut last = 0.0f32;
        let segments = t
            .transcribe(
                &pcm,
                Some("pt-br"),
                &mut |f| last = f,
                &AtomicBool::new(false),
            )
            .expect("transcribes");
        eprintln!(
            "real recognizer: {:.1} s, progress {last}, segments {segments:?}",
            started.elapsed().as_secs_f64()
        );
        assert!(
            segments
                .iter()
                .all(|s| s.start_ms <= s.end_ms && s.end_ms <= 30_000)
        );
        let cancelled = t.transcribe(&pcm, None, &mut |_| {}, &AtomicBool::new(true));
        assert!(
            matches!(cancelled, Err(TranscribeError::Cancelled)),
            "{cancelled:?}"
        );
    }

    /// QA Q1/Q2: the run belongs to the window that started it.
    #[test]
    fn a_run_is_owned_by_the_window_that_started_it() {
        let run = |owner: &str, generation| Running {
            owner: owner.to_owned(),
            generation,
            perf: (),
            ctx: RunContext {
                song_id: "s1".into(),
                round_id: Some(1),
                participant_id: None,
                reference: None,
                difficulty: Difficulty::Normal,
                leak_check: None,
                latency_probe: false,
                reference_capture: false,
                start_reason: None,
                lyrics: None,
            },
        };
        let mut slot = None;
        assert!(claim(&mut slot, "tv").expect("free slot").is_none());
        slot = Some(run("tv", 1));
        // The notebook starts the latency probe while the TV sings: busy, TV run untouched.
        let busy = claim(&mut slot, "main").map(|_| ()).unwrap_err();
        assert_eq!(busy.code, "busy");
        assert_eq!(slot.as_ref().map(|r| r.generation), Some(1));
        // The notebook cannot sync, finish or abort the TV run.
        assert_eq!(
            mine(&slot, "main").err().map(|e| e.code),
            Some("no_performance")
        );
        assert_eq!(
            abort_mine(&mut slot, "main").err().map(|e| e.code),
            Some("no_performance")
        );
        assert!(mine(&slot, "tv").is_ok());
        // Same window: a forgotten run is replaced.
        assert_eq!(
            claim(&mut slot, "tv")
                .expect("own run")
                .map(|r| r.generation),
            Some(1)
        );
        // Q2: the TV closing aborts only a TV run.
        slot = Some(run("main", 2));
        assert!(abort_mine(&mut slot, "tv").is_err());
        assert_eq!(slot.as_ref().map(|r| r.generation), Some(2));
        assert!(abort_mine(&mut slot, "main").expect("own").is_some());
        assert!(abort_mine(&mut slot, "main").expect("empty slot").is_none());
    }
}
