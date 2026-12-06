//! Live performance session (SPEC-006 T-006-03). Owner: Agent 2; registered in
//! `lib.rs` by Agent 1. Sync model: docs/architecture/overview.md.
//!
//! No database access here: the commands load the reference and settings,
//! decide whether the reference allows a competitive run, forward ticks to the
//! UI channel and persist the [`PerformanceSummary`].
//!
//! Clocks: the `<video>` is the music clock, the microphone sample counter is
//! the voice clock. `sync()` anchors `(video_time, callback_sample_count)`; a
//! frame's song time is
//! `anchor_video + (frame_centre_sample − anchor_sample) / sr − latency_offset`.

use crate::error::AppError;
use crate::library::lock;
use audio_engine::{
    AnalysisFrame, Capture, CaptureConfig, LatencyResult, NoiseGate, detect_onsets, latency_from,
    window_len,
};
use scoring_engine::{
    Difficulty, ExploratoryMetrics, LiveFeedback, MelodyReference, Note, OctaveHold, ScoreResult,
    Scorer, VoiceFrame, exploratory_metrics, segment_notes,
};
use serde::Serialize;
use speech::Resampler16k;
use std::sync::{Arc, Mutex};

/// Re-anchor when the estimated song time drifts more than this from the video. A run
/// may therefore carry an offset up to this bound (drifting within it between
/// re-anchors); the final score searches the best constant one (scoring v6,
/// T-022-02), which absorbs most of it but not all: the two move together.
const RESYNC_MS: f64 = scoring_engine::SYNC_TOLERANCE_MS;
/// T-022-11: the anchor is the median of the offsets implied by the last syncs (8 × 250 ms
/// = 2 s), not the first sync after play. Each sync carries its own error (one display
/// frame of rVFC lead, the IPC delay, the mic counter moving once per audio block); the
/// median keeps the typical one and drops the outliers. The first sync after a (re)start
/// is the `play`/`seeked` event's `currentTime` (measured 58–91 ms ahead in Chromium): it
/// anchors until the first periodic sync arrives and never enters the window.
const SYNC_WINDOW: usize = 8;
/// Re-anchor only when the median moved more than this: each re-anchor shifts song time.
const REANCHOR_MS: f64 = 4.0;
/// One UI tick every N analysis frames (10 ms each) ≈ 33 Hz. The scorer gets every frame.
const TICK_EVERY: u64 = 3;
/// Leak heuristic (SPEC-004 R9, indicative only): voiced frames farther than
/// this from any note count as "outside notes".
const LEAK_MARGIN_MS: f64 = 300.0;
const LEAK_MIN_FRAMES: u32 = 100;
const LEAK_RATIO: f32 = 0.2;
/// Leak check (T-004-06, SPEC-004 R9): the user stays silent while the song
/// plays; whatever pitch credit the scorer finds came from the speakers.
/// Threshold and evidence: SPEC-004 R9 / `leak_threshold_evidence` below.
const LEAK_MAX_GUIDE_SCORE: f32 = 0.05;
const LEAK_MIN_PLAYED_MS: u64 = 8000;
const LEAK_MIN_NOTES: u32 = 3;
/// Latency probe (T-004-07, SPEC-004 R7): minimum clicks played and valid range.
const PROBE_MIN_CLICKS: usize = 4;
const PROBE_MAX_OFFSET_MS: f32 = 500.0;
/// SPEC-006 v3 N2: above this share of missing mic audio the run is training.
pub const MAX_MISSING_RATIO: f32 = 0.05;

#[derive(Debug, Clone)]
pub struct PerformanceConfig {
    /// Active reference and its offset (ms). `None` = exploratory metrics only.
    pub reference: Option<(MelodyReference, i32)>,
    /// The reference is `validated` (the command decides). A seek or a missing
    /// reference makes the run non-competitive regardless.
    pub competitive: bool,
    pub difficulty: Difficulty,
    /// Microphone input + video output latency (settings, SPEC-004 R7).
    pub latency_offset_ms: f64,
    pub device_id: Option<String>,
    pub capture: CaptureConfig,
    /// Leak check run (user silent): never competitive, yields `PerformanceSummary::leak`.
    pub leak_check: bool,
    /// Latency probe: click times in VIDEO time (ms) of the click track the UI
    /// plays. Exclusive with `leak_check`; requires `latency_offset_ms == 0`
    /// (otherwise it would measure the residual). No analysis, no `LiveTick`.
    pub latency_probe: Option<Vec<f64>>,
    /// Sung reference capture (T-005-07, ADR-0004 front A): no reference, never
    /// competitive; the frames become `PerformanceSummary::captured_notes`.
    /// Exclusive with `leak_check` and `latency_probe`. A seek to T discards the
    /// frames already captured from T on (re-recording from there).
    pub reference_capture: bool,
    /// SPEC-018 R7 (lyrics mode in effect): keep the singer's voice at 16 kHz in
    /// memory for the end-of-song analysis ([`PerformanceSummary::voice`]).
    /// Needs a reference; exclusive with the three special runs above.
    pub lyrics: bool,
}

/// SPEC-020 R8: the guide vocal was heard during a competitive run.
pub const REASON_GUIDE: &str = "Voz guia ligada: esta vez é treino.";
/// SPEC-020 R8: the lyrics analysis would hear the guide vocal through the speakers.
pub const REASON_GUIDE_LYRICS: &str = "Com a voz guia ligada, a letra não é analisada.";

/// Longest voice kept for the lyrics analysis (ADR-0007: 20 min).
pub const MAX_VOICE_MS: u64 = 20 * 60 * 1000;
/// Initial voice capacity (5 min): a longer song grows it a few times on the
/// analysis thread instead of holding the 20 min maximum (77 MB) for every run.
const VOICE_RESERVE_MS: u64 = 5 * 60 * 1000;
const VOICE_RATE: u64 = 16_000;

/// The singer's voice at 16 kHz for the lyrics analysis (SPEC-018 R7, ADR-0007):
/// only in memory, only the played stretches, never written anywhere.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LyricsVoice {
    /// Mono 16 kHz, at most [`MAX_VOICE_MS`]. Take it with `std::mem::take` and drop it
    /// right after the recognizer: the rest of the struct maps and scores without it.
    pub pcm: Vec<f32>,
    /// (index in `pcm`, song ms of that sample), one per play stretch or re-anchor.
    marks: Vec<(usize, f64)>,
    /// Song ms of every voiced analysis frame, sorted by `summary`.
    voiced_ms: Vec<f64>,
}

impl LyricsVoice {
    /// Song time (ms) of a time in the buffer (ms from its first sample), as the
    /// recognizer reports it.
    pub fn song_ms(&self, buffer_ms: u32) -> u32 {
        let pos = (buffer_ms as u64 * VOICE_RATE / 1000) as usize;
        let i = self.marks.partition_point(|m| m.0 <= pos);
        let Some(&(start, ms)) = i.checked_sub(1).and_then(|i| self.marks.get(i)) else {
            return buffer_ms;
        };
        let t = ms + (pos - start) as f64 * 1000.0 / VOICE_RATE as f64;
        t.round().clamp(0.0, u32::MAX as f64) as u32
    }

    /// Song ms where the buffer reached [`MAX_VOICE_MS`]; `None` when it never did.
    /// Read it before taking `pcm`.
    pub fn full_until(&self) -> Option<u32> {
        (self.pcm.len() as u64 >= MAX_VOICE_MS * VOICE_RATE / 1000)
            .then(|| self.song_ms(MAX_VOICE_MS as u32))
    }

    /// Fraction of the analysis frames (one per 10 ms) in `[t0, t1)` song ms where
    /// the singer was voiced; frames that never arrived count as unvoiced.
    pub fn voiced_fraction(&self, t0: u32, t1: u32) -> f32 {
        if t1 <= t0 {
            return 0.0;
        }
        let (a, b) = (t0 as f64, t1 as f64);
        let n =
            self.voiced_ms.partition_point(|&t| t < b) - self.voiced_ms.partition_point(|&t| t < a);
        (n as f64 / ((b - a) / 10.0)).min(1.0) as f32
    }

    /// Test fixture for the end-of-song flow (live.rs).
    #[cfg(test)]
    pub fn for_test(pcm: Vec<f32>, marks: Vec<(usize, f64)>, voiced_ms: Vec<f64>) -> Self {
        Self {
            pcm,
            marks,
            voiced_ms,
        }
    }
}

/// Voice collection state of a lyrics run.
struct VoiceTap {
    voice: LyricsVoice,
    resampler: Option<Resampler16k>,
    /// Anchor of the last mark and the sample index expected next: a change of either
    /// starts a new mark.
    anchor: Option<Anchor>,
    next: u64,
    /// Noise gate (created at the first block, at the device rate) and the gated block.
    gate: Option<NoiseGate>,
    gated: Vec<f32>,
}

/// Outcome of a latency probe run.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LatencyVerdict {
    /// `offsetMs` = median(onset song time − click time); goes to `latencyOffsetMs`.
    #[serde(flatten)]
    pub result: LatencyResult,
    pub passed: bool,
    /// pt-BR, why it did not pass; `None` when passed.
    pub reason: Option<String>,
}

/// Outcome of a leak check run.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeakVerdict {
    pub passed: bool,
    /// Pitch component P over the reference notes fully played (0..1).
    pub guide_score: f32,
    /// pt-BR, why it did not pass; `None` when passed.
    pub reason: Option<String>,
}

/// Meter data for the UI; also used by the mic monitor command.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MicFrame {
    pub rms_dbfs: f32,
    pub f0_hz: Option<f32>,
    pub confidence: f32,
    pub voiced: bool,
    pub clipped: bool,
}

impl From<&AnalysisFrame> for MicFrame {
    fn from(f: &AnalysisFrame) -> Self {
        Self {
            rms_dbfs: f.rms_dbfs,
            f0_hz: f.f0_hz,
            confidence: f.confidence,
            voiced: f.voiced,
            clipped: f.clipped,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveTick {
    pub mic: MicFrame,
    /// Latest scorer feedback; `None` outside notes, while paused or without reference.
    /// Its `sung_midi` is the position shown, with octave hysteresis (T-022-41,
    /// `OctaveHold`); every other field is the scorer's.
    pub feedback: Option<LiveFeedback>,
}

/// Goes to `performances.capture_json`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureStats {
    pub device_id: Option<String>,
    pub sample_rate: u32,
    pub noise_floor_dbfs: f32,
    pub gate_margin_db: f32,
    pub latency_offset_ms: f64,
    /// Over the frames that were scored (music playing).
    pub clipped_ratio: f32,
    /// Indicative only (the singer may hum in instrumentals); never invalidates a run.
    pub leak_suspected: bool,
    /// 0..1: microphone audio that never arrived while the music played
    /// (1 − callback samples / (played video time · sample rate)). Above
    /// [`MAX_MISSING_RATIO`] the run is training (SPEC-006 v3 N2).
    pub missing_ratio: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerformanceSummary {
    /// Validated reference, a result, no seek and ≤ 5% missing audio. The
    /// command still requires `played_ms ≥ 50%` of the song (SPEC-007 R2).
    pub competitive: bool,
    /// pt-BR: why a run that started competitive ended as training (seek, guide
    /// vocal, missing audio, in this order). `None` otherwise; the start reason
    /// covers the rest.
    pub reason: Option<String>,
    /// Song time actually played (playing = true), skipped stretches excluded.
    pub played_ms: u64,
    pub result: Option<ScoreResult>,
    /// Set when there is no reference.
    pub exploratory: Option<ExploratoryMetrics>,
    pub capture: CaptureStats,
    /// Set for leak check runs only.
    pub leak: Option<LeakVerdict>,
    /// Set for latency probe runs only.
    pub latency: Option<LatencyVerdict>,
    /// Set for reference capture runs only (`scoring_engine::segment_notes`):
    /// sorted, non-overlapping notes in song time; may be empty.
    pub captured_notes: Option<Vec<Note>>,
    /// Set for lyrics runs only ([`PerformanceConfig::lyrics`]). Never serialized.
    #[serde(skip)]
    pub voice: Option<LyricsVoice>,
    /// Filled by the end-of-song lyrics analysis (live.rs): the transcript in song
    /// time, or why there is none. Never serialized here.
    #[serde(skip)]
    pub lyrics_transcript: Option<Vec<scoring_engine::Segment>>,
    #[serde(skip)]
    pub lyrics_reason: Option<String>,
}

/// Running performance: microphone capture + session state. Drop = abort.
pub struct LivePerformance {
    capture: Capture,
    session: Arc<Mutex<Session>>,
}

impl LivePerformance {
    /// Opens the microphone. Frames are discarded until the first
    /// `sync(.., playing = true, ..)`. `on_tick` runs on the analysis thread.
    pub fn start(
        cfg: PerformanceConfig,
        mut on_tick: impl FnMut(LiveTick) + Send + 'static,
    ) -> Result<Self, AppError> {
        validate(&cfg)?;
        let session = Arc::new(Mutex::new(Session::new(&cfg)));
        let shared = session.clone();
        let device = cfg.device_id.as_deref();
        let frames = {
            let shared = shared.clone();
            move |f| {
                // The lock is released before `on_tick` runs.
                let tick = lock(&shared).on_frame(&f);
                if let Some(t) = tick {
                    on_tick(t);
                }
            }
        };
        let capture = if cfg.latency_probe.is_some() {
            Capture::start_raw(device, move |i, block| lock(&shared).on_samples(i, block))
        } else if cfg.lyrics {
            Capture::start_tapped(
                device,
                cfg.capture,
                move |i, sr, block| lock(&shared).on_voice(i, sr, block),
                frames,
            )
        } else {
            Capture::start(device, cfg.capture, frames)
        }
        .map_err(crate::mic::audio_err)?;
        lock(&session).set_sample_rate(capture.sample_rate());
        Ok(Self { capture, session })
    }

    /// Call on play, pause, seeking/seeked and every ~250 ms with the video's
    /// media time. Non-finite or negative times are ignored. `guide`: the guide
    /// vocal is audible; the first `true` makes the run training (SPEC-020 R8).
    pub fn sync(&self, video_time_s: f64, playing: bool, seeked: bool, guide: bool) {
        let (now, dropped) = (
            self.capture.captured_samples(),
            self.capture.dropped_samples(),
        );
        let mut session = lock(&self.session);
        session.dropped = dropped;
        if guide {
            session.guide();
        }
        session.sync(video_time_s, playing, seeked, now);
    }

    /// Driver error (e.g. microphone unplugged); the run stops receiving frames.
    /// The app's text with a way out, the driver's detail in the log (mic::audio_err).
    pub fn take_error(&self) -> Option<AppError> {
        self.capture.take_error().map(crate::mic::audio_err)
    }

    pub fn finish(self) -> PerformanceSummary {
        let (now, dropped) = (
            self.capture.captured_samples(),
            self.capture.dropped_samples(),
        );
        let Self { capture, session } = self;
        drop(capture); // joins the analysis thread: no frame arrives after this
        let mut session = lock(&session);
        session.dropped = dropped;
        if let Some(r) = session.anchor_report() {
            log::info!("{r}");
        }
        session.summary(now)
    }
}

fn validate(cfg: &PerformanceConfig) -> Result<(), AppError> {
    let bad = |m: &str| Err(AppError::new("invalid_input", m));
    if cfg.lyrics
        && (cfg.reference.is_none()
            || cfg.leak_check
            || cfg.latency_probe.is_some()
            || cfg.reference_capture)
    {
        return bad("A pontuação pela letra precisa de uma apresentação normal com referência.");
    }
    if cfg.reference_capture {
        if cfg.leak_check || cfg.latency_probe.is_some() {
            return bad(
                "A gravação da referência não pode rodar junto com o teste de vazamento ou a medição da latência.",
            );
        }
        if cfg.reference.is_some() {
            return bad(
                "A gravação da referência cria uma referência nova: não use uma existente.",
            );
        }
    }
    let Some(clicks) = &cfg.latency_probe else {
        return Ok(());
    };
    if cfg.leak_check {
        return bad("A medição da latência e o teste de vazamento não podem rodar juntos.");
    }
    if cfg.latency_offset_ms != 0.0 {
        return bad("A medição da latência precisa rodar com o ajuste de latência em 0.");
    }
    if clicks.iter().any(|t| !t.is_finite() || *t < 0.0) {
        return bad("Os instantes dos cliques da medição são inválidos.");
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Anchor {
    video_ms: f64,
    sample: u64,
}

/// Hardware-free session logic (unit-tested below).
#[derive(Default)]
struct Session {
    scorer: Option<Scorer>,
    /// Note spans in song time, for the leak heuristic.
    spans: Vec<(f64, f64)>,
    /// Frames kept only without a reference (exploratory metrics).
    voice: Vec<VoiceFrame>,
    competitive: bool,
    latency_ms: f64,
    device_id: Option<String>,
    capture_cfg: CaptureConfig,
    sample_rate: u32,
    half_window: u64,
    /// `None` = paused / not started: frames are discarded.
    anchor: Option<Anchor>,
    /// Frames centred before this callback sample predate the current play
    /// segment (captured while paused or before a seek).
    discard_before: u64,
    last_video_ms: f64,
    /// Measured on the video clock: the mic sample clock can lose samples
    /// (WASAPI delivered 40–46 k/s at a nominal 48 k on the dev machine).
    played_ms: f64,
    /// Callback samples delivered over the same played stretches (N2).
    played_samples: u64,
    last_sync_sample: u64,
    /// Callback samples the ring dropped so far (`Capture::dropped_samples`):
    /// counted by the callback but never analysed, so missing too (E2).
    dropped: u64,
    last_sync_dropped: u64,
    /// Competitive at start: a later loss of competitiveness gets a reason.
    started_competitive: bool,
    frames_seen: u64,
    scored_frames: u32,
    clipped_frames: u32,
    outside_frames: u32,
    outside_voiced: u32,
    feedback: Option<LiveFeedback>,
    /// T-022-41: octave hysteresis of the `sung_midi` the ticks carry (display only).
    shown: OctaveHold,
    leak_check: bool,
    reference_capture: bool,
    /// Video time where playback first started (leak check coverage).
    play_from: Option<f64>,
    seeked: bool,
    /// The guide vocal was heard (SPEC-020 R8): training, lyrics skipped.
    guided: bool,
    /// A lyrics run whose voice was dropped because of the guide vocal.
    lyrics_skipped: bool,
    /// Latency probe: click times (video ms), raw samples since the first play
    /// and every anchor used, so each onset maps with the anchor of its time.
    probe: Option<Vec<f64>>,
    probe_samples: Vec<f32>,
    probe_first: u64,
    anchors: Vec<Anchor>,
    /// T-022-11: offsets (video ms − mic ms) implied by the periodic syncs since the play
    /// stretch began, newest last; `provisional` = the anchor still comes from the event sync.
    offsets: std::collections::VecDeque<f64>,
    provisional: bool,
    /// The last periodic sync was off by more than `RESYNC_MS` and was set aside: a jump is
    /// believed only when the next one agrees (T-022-31: mid driver burst, the mic count lags
    /// the wall clock by the lost packets until the gap fill). Holds its offset: a confirmed jump
    /// restarts the window with both.
    suspect: Option<f64>,
    /// T-022-11 diagnostics, only with `MON_ANCHOR_LOG` set: one log line per periodic sync
    /// and a summary at the end (the anchor alone, apart from the delivery to the WebView).
    anchor_log: Option<AnchorLog>,
    /// Lyrics runs only: the 16 kHz voice and the voiced frames.
    lyrics: Option<VoiceTap>,
}

/// T-022-11 diagnostics: raw offsets (video ms − mic ms) of the periodic syncs; `restarts` =
/// windows restarted (first sync after play/seek, or a confirmed jump > `RESYNC_MS`);
/// `reanchors` = median moves > `REANCHOR_MS` inside a window; `set_aside` = syncs off by
/// more than `RESYNC_MS` left out until the next one agrees (T-022-31, driver bursts).
#[derive(Default)]
struct AnchorLog {
    raw: Vec<f64>,
    restarts: u32,
    reanchors: u32,
    set_aside: u32,
}

impl Session {
    fn new(cfg: &PerformanceConfig) -> Self {
        let (scorer, spans) = match &cfg.reference {
            Some((r, offset)) => (
                Some(Scorer::new(r, *offset, cfg.difficulty)),
                r.notes
                    .iter()
                    .map(|n| {
                        let s = n.start_ms as f64 + *offset as f64;
                        (s, s + n.dur_ms as f64)
                    })
                    .collect(),
            ),
            None => (None, Vec::new()),
        };
        let competitive =
            cfg.competitive && scorer.is_some() && !cfg.leak_check && cfg.latency_probe.is_none();
        Self {
            competitive,
            started_competitive: competitive,
            scorer,
            spans,
            latency_ms: cfg.latency_offset_ms,
            device_id: cfg.device_id.clone(),
            capture_cfg: cfg.capture,
            leak_check: cfg.leak_check,
            reference_capture: cfg.reference_capture,
            probe: cfg.latency_probe.clone().map(|mut c| {
                c.sort_by(f64::total_cmp);
                c
            }),
            anchor_log: std::env::var_os("MON_ANCHOR_LOG").map(|_| AnchorLog::default()),
            lyrics: cfg.lyrics.then(|| VoiceTap {
                voice: LyricsVoice {
                    pcm: Vec::with_capacity((VOICE_RESERVE_MS * VOICE_RATE / 1000) as usize),
                    ..LyricsVoice::default()
                },
                resampler: None,
                anchor: None,
                next: 0,
                gate: None,
                gated: Vec::new(),
            }),
            ..Self::default()
        }
    }

    fn set_sample_rate(&mut self, sr: u32) {
        self.sample_rate = sr;
        self.half_window = window_len(sr) as u64 / 2;
    }

    fn samples_to_ms(&self, samples: f64) -> f64 {
        if self.sample_rate == 0 {
            0.0
        } else {
            samples * 1000.0 / self.sample_rate as f64
        }
    }

    /// Callback samples since the last sync that reached the analysis (N2, E2).
    fn delivered_since_sync(&self, now: u64) -> u64 {
        now.saturating_sub(self.last_sync_sample)
            .saturating_sub(self.dropped.saturating_sub(self.last_sync_dropped))
    }

    /// Song (video) time at callback sample `n`, extrapolated from the anchor.
    fn video_ms_at(&self, a: Anchor, n: u64) -> f64 {
        a.video_ms + self.samples_to_ms(n as f64 - a.sample as f64)
    }

    fn close_segment(&mut self) {
        self.anchor = None;
        self.suspect = None;
    }

    /// The guide vocal is audible: hearing the original singer is training, and the
    /// mic hears it through the speakers, so the lyrics voice stops being kept.
    fn guide(&mut self) {
        if !self.guided {
            self.guided = true;
            self.competitive = false;
            self.lyrics_skipped = self.lyrics.take().is_some();
        }
    }

    fn sync(&mut self, video_s: f64, playing: bool, seeked: bool, now: u64) {
        if !video_s.is_finite() || video_s < 0.0 {
            return;
        }
        let video_ms = video_s * 1000.0;
        let position = match self.anchor {
            Some(a) => self.video_ms_at(a, now),
            None => self.last_video_ms,
        };
        if self.anchor.is_some() {
            let reached = if seeked { position } else { video_ms };
            self.played_ms += (reached - self.last_video_ms).max(0.0);
            self.played_samples += self.delivered_since_sync(now);
        }
        self.last_video_ms = video_ms;
        self.last_sync_sample = now;
        self.last_sync_dropped = self.dropped;
        if seeked && self.reference_capture {
            // Re-record from the new position: what was captured from there on goes.
            self.voice.retain(|f| f.t_ms < video_ms);
        }
        if seeked {
            // Seek = training (overview §6). Notes jumped over are ignored, not zeroed.
            // ponytail: a backward seek re-sings notes on top of their first pass;
            // fine for training, revisit if seeks ever count.
            self.competitive = false;
            self.seeked = true;
            if video_ms > position
                && let Some(s) = &mut self.scorer
            {
                s.skip(position, video_ms);
            }
            self.close_segment();
        }
        if !playing {
            self.close_segment();
            return;
        }
        let offset = video_ms - self.samples_to_ms(now as f64);
        match self.anchor {
            Some(a) => {
                // A jump (stall, clock step) restarts the window once a second sync confirms it;
                // so does the first periodic sync after the event one. Re-anchoring never
                // reprocesses frames, and played time stays continuous.
                let jumped = (self.video_ms_at(a, now) - video_ms).abs() > RESYNC_MS;
                if jumped && !self.provisional && self.suspect.is_none() {
                    self.suspect = Some(offset);
                    let (mic_ms, off_by) = (
                        self.samples_to_ms(now as f64),
                        video_ms - self.video_ms_at(a, now),
                    );
                    if let Some(l) = &mut self.anchor_log {
                        log::info!(
                            "anchor: set aside video_ms={video_ms:.1} mic_ms={mic_ms:.1} offset={offset:.1} off_by={off_by:.1}"
                        );
                        l.set_aside += 1;
                    }
                    return;
                }
                let confirmed = self.suspect.take().filter(|_| jumped);
                let restart = self.provisional || jumped;
                if restart {
                    self.offsets.clear();
                    self.offsets.extend(confirmed);
                }
                self.provisional = false;
                if self.offsets.len() == SYNC_WINDOW {
                    self.offsets.pop_front();
                }
                self.offsets.push_back(offset);
                let mut w: Vec<f64> = self.offsets.iter().copied().collect();
                w.sort_by(f64::total_cmp);
                let m = (w[(w.len() - 1) / 2] + w[w.len() / 2]) / 2.0; // len ≥ 1
                let current = a.video_ms - self.samples_to_ms(a.sample as f64);
                let jump = restart;
                let moved = (m - current).abs() > REANCHOR_MS || jump;
                if moved {
                    self.anchor = Some(Anchor {
                        video_ms: m + self.samples_to_ms(now as f64),
                        sample: now,
                    });
                }
                let mic_ms = self.samples_to_ms(now as f64);
                if let Some(l) = &mut self.anchor_log {
                    let in_use = if moved { m } else { current };
                    log::info!(
                        "anchor: video_ms={video_ms:.1} mic_ms={:.1} offset={offset:.1} median={m:.1} in_use={in_use:.1}{}",
                        mic_ms,
                        if jump {
                            " restart"
                        } else if moved {
                            " reanchor"
                        } else {
                            ""
                        }
                    );
                    l.raw.push(offset);
                    l.restarts += u32::from(jump);
                    l.reanchors += u32::from(moved && !jump);
                }
            }
            None => {
                self.anchor = Some(Anchor {
                    video_ms,
                    sample: now,
                });
                self.offsets.clear();
                self.provisional = true;
                self.discard_before = now;
                self.play_from.get_or_insert(video_ms);
            }
        }
        if let Some(a) = self.anchor
            && self.anchors.last() != Some(&a)
        {
            self.anchors.push(a);
        }
    }

    /// T-022-11: summary of the anchor diagnostics (None unless `MON_ANCHOR_LOG` is set).
    fn anchor_report(&self) -> Option<String> {
        let l = self.anchor_log.as_ref()?;
        let mut v = l.raw.clone();
        v.sort_by(f64::total_cmp);
        let pct = |p: f64| {
            v.get(((v.len() as f64 - 1.0) * p).round() as usize)
                .copied()
        };
        let (Some(p5), Some(p50), Some(p95)) = (pct(0.05), pct(0.5), pct(0.95)) else {
            return Some("anchor summary: no periodic sync".into());
        };
        Some(format!(
            "anchor summary: syncs={} raw offset median={p50:.1} p5={p5:.1} p95={p95:.1} range={:.1} (p95−p5 {:.1}) restarts={} reanchors={} set_aside={}",
            v.len(),
            v[v.len() - 1] - v[0],
            p95 - p5,
            l.restarts,
            l.reanchors,
            l.set_aside
        ))
    }

    /// Latency probe: keeps raw samples from the first play on (no pre-roll).
    fn on_samples(&mut self, first: u64, block: &[f32]) {
        let Some(start) = self.anchors.first().map(|a| a.sample) else {
            return;
        };
        if self.probe.is_none() {
            return;
        }
        let skip = start.saturating_sub(first).min(block.len() as u64) as usize;
        let block = &block[skip..];
        if block.is_empty() {
            return;
        }
        let first = first + skip as u64;
        if self.probe_samples.is_empty() {
            self.probe_first = first;
        }
        // A gap in the numbering (never expected) is filled with silence to keep
        // sample positions exact.
        let expected = self.probe_first + self.probe_samples.len() as u64;
        if first > expected {
            self.probe_samples
                .resize(self.probe_samples.len() + (first - expected) as usize, 0.0);
        }
        self.probe_samples.extend_from_slice(block);
    }

    /// Lyrics runs: the played stretches of the voice, resampled to 16 kHz on the
    /// analysis thread (never in the audio callback), up to [`MAX_VOICE_MS`].
    fn on_voice(&mut self, first: u64, sample_rate: u32, block: &[f32]) {
        let Some(a) = self.anchor else {
            return; // paused or not started
        };
        let skip = self
            .discard_before
            .saturating_sub(first)
            .min(block.len() as u64);
        let (first, block) = (first + skip, &block[skip as usize..]);
        let song_ms = self.video_ms_at(a, first) - self.latency_ms;
        let cfg = self.capture_cfg;
        let Some(tap) = &mut self.lyrics else {
            return;
        };
        let max = (MAX_VOICE_MS * VOICE_RATE / 1000) as usize;
        if block.is_empty() || tap.voice.pcm.len() >= max {
            return;
        }
        if tap.anchor != Some(a) || tap.next != first {
            tap.voice.marks.push((tap.voice.pcm.len(), song_ms));
            tap.anchor = Some(a);
        }
        tap.next = first + block.len() as u64;
        // QA #8: the recognizer hears only what passes the noise gate of the pitch
        // analysis (noise floor + margin), so a guide voice leaking below it is silence.
        tap.gated.clear();
        tap.gated.extend_from_slice(block);
        tap.gate
            .get_or_insert_with(|| {
                NoiseGate::new(sample_rate, cfg.noise_floor_dbfs + cfg.gate_margin_db)
            })
            .apply(first, &mut tap.gated);
        tap.resampler
            .get_or_insert_with(|| Resampler16k::new(sample_rate))
            .push(&tap.gated, &mut tap.voice.pcm);
        tap.voice.pcm.truncate(max);
    }

    fn latency_verdict(&self, end_ms: f64) -> LatencyVerdict {
        let from = self.play_from.unwrap_or(f64::INFINITY);
        let clicks: Vec<f64> = self
            .probe
            .iter()
            .flatten()
            .copied()
            .filter(|&c| c >= from && c <= end_ms)
            .collect();
        let sr = self.sample_rate as f64;
        let mut onsets: Vec<f64> = if sr > 0.0 {
            detect_onsets(
                &self.probe_samples,
                self.sample_rate,
                self.capture_cfg.noise_floor_dbfs,
            )
            .into_iter()
            .filter_map(|ms| {
                let n = self.probe_first as f64 + ms * sr / 1000.0;
                let a = self.anchors.iter().rev().find(|a| a.sample as f64 <= n)?;
                Some(a.video_ms + (n - a.sample as f64) * 1000.0 / sr - self.latency_ms)
            })
            .collect()
        } else {
            Vec::new()
        };
        onsets.sort_by(f64::total_cmp);
        let result = latency_from(&onsets, &clicks);
        let reason = if self.seeked {
            Some("A medição foi interrompida: deixe os cliques tocarem sem avançar ou voltar.")
        } else if clicks.len() < PROBE_MIN_CLICKS {
            Some("Medição curta demais: deixe todos os cliques tocarem.")
        } else if result.detected * 2 < result.expected {
            Some(
                "Não detectamos os cliques ou as palmas. Aumente o volume ou bata palmas mais forte.",
            )
        } else if result.offset_ms.abs() > PROBE_MAX_OFFSET_MS {
            Some("A latência medida ficou fora da faixa de −500 a +500 ms. Repita a medição.")
        } else {
            None
        };
        LatencyVerdict {
            result,
            passed: reason.is_none(),
            reason: reason.map(str::to_owned),
        }
    }

    fn on_frame(&mut self, f: &AnalysisFrame) -> Option<LiveTick> {
        self.frames_seen += 1;
        let centre = f.sample_index + self.half_window;
        match self.anchor {
            Some(a) if centre >= self.discard_before => {
                let t_ms = self.video_ms_at(a, centre) - self.latency_ms;
                self.score(f, t_ms);
            }
            _ => self.feedback = None,
        }
        if !self.frames_seen.is_multiple_of(TICK_EVERY) {
            return None;
        }
        let sung = self.shown.show(self.feedback.and_then(|fb| fb.sung_midi));
        Some(LiveTick {
            mic: MicFrame::from(f),
            feedback: self.feedback.map(|fb| LiveFeedback {
                sung_midi: sung,
                ..fb
            }),
        })
    }

    fn score(&mut self, f: &AnalysisFrame, t_ms: f64) {
        self.scored_frames += 1;
        self.clipped_frames += u32::from(f.clipped);
        let near_note = self
            .spans
            .iter()
            .any(|&(s, e)| t_ms >= s - LEAK_MARGIN_MS && t_ms < e + LEAK_MARGIN_MS);
        if !self.spans.is_empty() && !near_note {
            self.outside_frames += 1;
            self.outside_voiced += u32::from(f.voiced);
        }
        if f.voiced
            && let Some(tap) = &mut self.lyrics
        {
            tap.voice.voiced_ms.push(t_ms);
        }
        let vf = VoiceFrame {
            t_ms,
            f0_hz: f.f0_hz,
            confidence: f.confidence,
            voiced: f.voiced,
        };
        match &mut self.scorer {
            Some(s) => self.feedback = s.push(vf),
            None => self.voice.push(vf),
        }
    }

    fn summary(&mut self, now: u64) -> PerformanceSummary {
        let end_ms = match self.anchor {
            Some(a) => self.video_ms_at(a, now),
            None => self.last_video_ms,
        };
        if self.anchor.is_some() {
            // Tail since the last sync, estimated on the mic clock (≤ one sync period).
            self.played_ms += (end_ms - self.last_video_ms).max(0.0);
            self.played_samples += self.delivered_since_sync(now);
        }
        self.close_segment();
        let mut covered = 0u32;
        if self.leak_check
            && let Some(scorer) = &mut self.scorer
        {
            // Judge only the notes that were played in full.
            let from = self.play_from.unwrap_or(f64::INFINITY);
            for &(s, e) in &self.spans {
                if s >= from && e <= end_ms {
                    covered += 1;
                } else {
                    scorer.skip(s, s + 0.5);
                }
            }
        }
        let result = self.scorer.take().map(Scorer::finish);
        let leak = self
            .leak_check
            .then(|| self.leak_verdict(result.as_ref(), covered));
        let latency = self.probe.is_some().then(|| self.latency_verdict(end_ms));
        let ratio = |n: u32, d: u32| if d == 0 { 0.0 } else { n as f32 / d as f32 };
        let missing_ratio = if self.played_ms > 0.0 {
            (1.0 - self.samples_to_ms(self.played_samples as f64) / self.played_ms).max(0.0) as f32
        } else {
            0.0
        };
        let gappy = missing_ratio > MAX_MISSING_RATIO;
        let reason = if !self.started_competitive {
            None
        } else if self.seeked {
            Some(
                "A música foi avançada ou voltada durante a performance. Esta performance conta como treino."
                    .to_owned(),
            )
        } else if self.guided {
            Some(REASON_GUIDE.to_owned())
        } else if gappy {
            let pct = format!("{:.1}", missing_ratio * 100.0).replace('.', ",");
            Some(format!(
                "O áudio do microfone teve falhas ({pct}% do áudio não chegou). Esta performance conta como treino."
            ))
        } else {
            None
        };
        PerformanceSummary {
            competitive: self.competitive && result.is_some() && !gappy,
            reason,
            played_ms: self.played_ms.round() as u64,
            captured_notes: self.reference_capture.then(|| segment_notes(&self.voice)),
            exploratory: (result.is_none() && self.probe.is_none() && !self.reference_capture)
                .then(|| exploratory_metrics(&self.voice)),
            result,
            capture: CaptureStats {
                device_id: self.device_id.clone(),
                sample_rate: self.sample_rate,
                noise_floor_dbfs: self.capture_cfg.noise_floor_dbfs,
                gate_margin_db: self.capture_cfg.gate_margin_db,
                latency_offset_ms: self.latency_ms,
                clipped_ratio: ratio(self.clipped_frames, self.scored_frames),
                leak_suspected: self.outside_frames >= LEAK_MIN_FRAMES
                    && ratio(self.outside_voiced, self.outside_frames) > LEAK_RATIO,
                missing_ratio,
            },
            leak,
            latency,
            voice: self.lyrics.take().map(|tap| {
                let mut voice = tap.voice;
                voice.voiced_ms.sort_by(f64::total_cmp);
                voice
            }),
            lyrics_transcript: None,
            lyrics_reason: self.lyrics_skipped.then(|| REASON_GUIDE_LYRICS.to_owned()),
        }
    }

    fn leak_verdict(&self, result: Option<&ScoreResult>, covered: u32) -> LeakVerdict {
        let guide_score = result.map_or(0.0, |r| r.pitch);
        let played = self.played_ms.round() as u64;
        let reason = if result.is_none() {
            Some("O teste precisa de uma música com referência melódica.")
        } else if self.seeked {
            Some("O teste foi interrompido: deixe a música tocar sem avançar ou voltar.")
        } else if played < LEAK_MIN_PLAYED_MS || covered < LEAK_MIN_NOTES {
            Some("Teste curto demais: deixe tocar pelo menos 8 segundos com 3 notas da melodia.")
        } else if guide_score > LEAK_MAX_GUIDE_SCORE {
            Some(
                "O microfone está captando a voz ou a melodia da música. Use fones de ouvido ou abaixe o volume.",
            )
        } else {
            None
        };
        LeakVerdict {
            passed: reason.is_none(),
            guide_score,
            reason: reason.map(str::to_owned),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scoring_engine::Note;

    const SR: u32 = 48_000;
    const HOP: u64 = 480;
    const HALF: f64 = 1024.0; // window_len(48 kHz) / 2

    fn midi_hz(m: f32) -> f32 {
        440.0 * 2f32.powf((m - 69.0) / 12.0)
    }

    fn frame(sample_index: u64, f0: Option<f32>) -> AnalysisFrame {
        AnalysisFrame {
            sample_index,
            sample_rate: SR,
            f0_hz: f0,
            confidence: if f0.is_some() { 0.95 } else { 0.1 },
            rms_dbfs: if f0.is_some() { -20.0 } else { -80.0 },
            voiced: f0.is_some(),
            clipped: false,
        }
    }

    fn session(notes: Option<&[(u32, u32, f32)]>, competitive: bool, latency: f64) -> Session {
        let reference = notes.map(|ns| {
            let r = MelodyReference {
                format_version: 1,
                notes: ns
                    .iter()
                    .map(|&(s, d, m)| Note {
                        start_ms: s,
                        dur_ms: d,
                        midi: m,
                        lyric: None,
                    })
                    .collect(),
            };
            (r, 0)
        });
        let mut s = Session::new(&PerformanceConfig {
            reference,
            competitive,
            difficulty: Difficulty::Normal,
            latency_offset_ms: latency,
            device_id: Some("mic".into()),
            capture: CaptureConfig::default(),
            leak_check: false,
            latency_probe: None,
            reference_capture: false,
            lyrics: false,
        });
        s.set_sample_rate(SR);
        s
    }

    /// Feeds every hop-spaced frame whose window starts in `[from, to)` samples.
    fn feed(s: &mut Session, from: u64, to: u64, f0: Option<f32>) -> Vec<LiveTick> {
        (from.div_ceil(HOP)..to.div_ceil(HOP))
            .filter_map(|k| s.on_frame(&frame(k * HOP, f0)))
            .collect()
    }

    #[test]
    fn ticks_hold_the_octave_of_the_sung_pitch_and_change_nothing_else() {
        // T-022-41: A3 held, every 7th frame read an octave up (a detector octave error the
        // median keeps, folded to that frame's own octave).
        let notes = [(100u32, 3000u32, 57.0f32)];
        let mut s = session(Some(&notes), true, 0.0);
        let r = MelodyReference {
            format_version: 1,
            notes: vec![Note {
                start_ms: 100,
                dur_ms: 3000,
                midi: 57.0,
                lyric: None,
            }],
        };
        let mut plain = Scorer::new(&r, 0, Difficulty::Normal);
        s.sync(0.0, true, false, 0);
        let (mut jumped, mut ticks) = (0, 0);
        for k in 0..320u64 {
            let m = if k % 7 == 3 { 69.0 } else { 57.0 };
            let f = frame(k * HOP, Some(midi_hz(m)));
            plain.push(VoiceFrame {
                t_ms: (f.sample_index as f64 + HALF) * 1000.0 / f64::from(SR),
                f0_hz: f.f0_hz,
                confidence: f.confidence,
                voiced: f.voiced,
            });
            let Some(tick) = s.on_frame(&f) else { continue };
            let (Some(shown), Some(raw)) = (tick.feedback, s.feedback) else {
                continue;
            };
            ticks += 1;
            jumped += u32::from(raw.sung_midi.is_some_and(|m| m > 63.0));
            assert_eq!(
                LiveFeedback {
                    sung_midi: raw.sung_midi,
                    ..shown
                },
                raw
            );
            assert!(
                shown.sung_midi.is_some_and(|m| (m - 57.0).abs() < 1.0),
                "{shown:?}"
            );
        }
        assert!(
            ticks > 80 && jumped > 5,
            "{ticks} ticks, {jumped} octave jumps upstream"
        );
        assert_eq!(s.summary(320 * HOP).result, Some(plain.finish()));
    }

    #[test]
    fn frame_time_uses_window_centre_anchor_and_latency() {
        let mut s = session(None, false, 100.0);
        feed(&mut s, 0, 48_000, Some(220.0)); // before any sync: discarded
        assert!(s.voice.is_empty());
        s.sync(10.0, true, false, 48_000);
        feed(&mut s, 46_080, 49_000, Some(220.0)); // centres before the anchor are discarded
        // Windows start at 46 080 + k·480; centre = start + 1024 must be ≥ 48 000:
        // 47 040, 47 520, 48 000, 48 480, 48 960.
        assert_eq!(s.voice.len(), 5);
        let t0 = s.voice[0].t_ms;
        let expected = 10_000.0 + (47_040.0 + HALF - 48_000.0) * 1000.0 / SR as f64 - 100.0;
        assert!((t0 - expected).abs() < 1e-9, "{t0} vs {expected}");
    }

    fn lyrics_session(latency: f64) -> Session {
        let mut s = Session::new(&PerformanceConfig {
            reference: Some((
                MelodyReference {
                    format_version: 1,
                    notes: vec![Note {
                        start_ms: 10_000,
                        dur_ms: 1000,
                        midi: 57.0,
                        lyric: None,
                    }],
                },
                0,
            )),
            competitive: true,
            difficulty: Difficulty::Normal,
            latency_offset_ms: latency,
            device_id: None,
            capture: CaptureConfig::default(),
            leak_check: false,
            latency_probe: None,
            reference_capture: false,
            lyrics: true,
        });
        s.set_sample_rate(SR);
        s
    }

    #[test]
    fn lyrics_voice_keeps_the_played_stretches_in_song_time() {
        let mut s = lyrics_session(100.0);
        let second = vec![0.25f32; SR as usize];
        s.on_voice(0, SR, &second); // before play: dropped
        s.sync(10.0, true, false, 48_000);
        s.on_voice(48_000, SR, &second);
        feed(&mut s, 48_000, 96_000, Some(220.0));
        s.sync(11.0, false, false, 96_000);
        s.on_voice(96_000, SR, &second); // paused: dropped
        s.sync(30.0, true, true, 144_000); // seek to 30 s
        s.on_voice(144_000, SR, &second);
        let voice = s
            .summary(192_000)
            .voice
            .expect("lyrics run keeps the voice");
        // Two played seconds at 16 kHz, less the ~1 ms the FIR holds until a next push.
        let n = voice.pcm.len();
        assert!((31_960..=32_000).contains(&n), "{n}");
        // The level passes through away from the filter's start-up and the seam.
        assert!(
            voice.pcm[100..15_900]
                .iter()
                .all(|v| (*v - 0.25).abs() < 1e-3)
        );
        // Buffer ms → song ms through the pause and the seek (latency 100 ms). The
        // stretch after the seek may lead by the ~1 ms held by the filter.
        assert_eq!(voice.song_ms(0), 9_900);
        assert_eq!(voice.song_ms(500), 10_400);
        assert!(
            voice.song_ms(1_500).abs_diff(30_400) <= 2,
            "{}",
            voice.song_ms(1_500)
        );
        assert!(voice.voiced_fraction(9_950, 10_850) > 0.95);
        assert_eq!(voice.voiced_fraction(20_000, 21_000), 0.0);
        // Pitch-only runs keep nothing.
        let mut plain = session(Some(&[(10_000, 1000, 57.0)]), true, 0.0);
        plain.sync(10.0, true, false, 48_000);
        plain.on_voice(48_000, SR, &second);
        assert!(plain.summary(96_000).voice.is_none());
    }

    #[test]
    fn lyrics_voice_stops_at_twenty_minutes() {
        let mut s = lyrics_session(0.0);
        s.sync(0.0, true, false, 0);
        let second = vec![0.0f32; 16_000];
        for k in 0..(MAX_VOICE_MS / 1000 + 3) {
            // A 16 kHz device: one input sample per output sample.
            s.on_voice(k * 16_000, 16_000, &second);
        }
        let voice = s.summary(0).voice.unwrap();
        assert_eq!(voice.pcm.len() as u64, MAX_VOICE_MS * 16);
        // QA #10: the song time where it filled, so later lines stay out of the score.
        assert_eq!(voice.full_until(), Some(MAX_VOICE_MS as u32));
        assert_eq!(LyricsVoice::default().full_until(), None);
    }

    /// QA #8: below the noise gate (floor −60 + margin 10 dBFS) the buffer is silence,
    /// except within the 150 ms hold after a stretch above it.
    #[test]
    fn lyrics_voice_is_silent_below_the_noise_gate() {
        let mut s = lyrics_session(0.0);
        s.sync(0.0, true, false, 0);
        let level = |dbfs: f64, n: usize| vec![10f32.powf(dbfs as f32 / 20.0); n];
        // 16 kHz device: input = output samples. 1 s at −55 dBFS (a quiet guide voice),
        // 0.5 s sung at −20, 1 s at −55 again; odd block sizes.
        let audio = [
            level(-55.0, 16_000),
            level(-20.0, 8_000),
            level(-55.0, 16_000),
        ]
        .concat();
        let mut at = 0;
        for block in audio.chunks(333) {
            s.on_voice(at as u64, 16_000, block);
            at += block.len();
        }
        let pcm = s.summary(at as u64).voice.unwrap().pcm;
        let silent = |r: std::ops::Range<usize>| pcm[r].iter().all(|v| *v == 0.0);
        let passes = |r: std::ops::Range<usize>| pcm[r].iter().all(|v| *v != 0.0);
        assert!(silent(0..15_900), "quiet guide before the singer");
        assert!(passes(16_100..24_000), "the singer");
        assert!(passes(24_100..26_300), "hold: 150 ms = 2 400 samples");
        assert!(silent(26_600..39_900), "quiet guide after the hold");
    }

    #[test]
    fn lyrics_needs_a_normal_run_with_a_reference() {
        let mut cfg = capture_config();
        cfg.lyrics = true;
        assert!(validate(&cfg).is_err(), "reference capture");
        let ok = PerformanceConfig {
            reference: Some((
                MelodyReference {
                    format_version: 1,
                    notes: Vec::new(),
                },
                0,
            )),
            reference_capture: false,
            ..cfg.clone()
        };
        assert!(validate(&ok).is_ok());
        assert!(
            validate(&PerformanceConfig {
                leak_check: true,
                ..ok.clone()
            })
            .is_err()
        );
        assert!(
            validate(&PerformanceConfig {
                reference: None,
                ..ok
            })
            .is_err()
        );
    }

    #[test]
    fn pause_discards_frames_and_stops_the_played_clock() {
        let mut s = session(None, false, 0.0);
        s.sync(0.0, true, false, 0);
        feed(&mut s, 0, 48_000, Some(220.0));
        let before = s.voice.len();
        s.sync(1.0, false, false, 48_000); // pause after 1 s
        feed(&mut s, 48_000, 96_000, Some(220.0));
        assert_eq!(s.voice.len(), before);
        s.sync(1.0, true, false, 96_000); // resume after 1 s paused
        feed(&mut s, 96_000, 144_000, Some(220.0));
        let first_after = s.voice[before].t_ms;
        assert!((first_after - (1000.0 + HALF * 1000.0 / SR as f64)).abs() < 1e-9);
        let sum = s.summary(144_000);
        assert_eq!(sum.played_ms, 2000);
        let ex = sum.exploratory.unwrap();
        assert!(ex.voiced_ratio == 1.0 && ex.pitch_stability > 0.99);
    }

    #[test]
    fn the_anchor_follows_the_median_of_periodic_syncs() {
        let at = |s: &Session| s.anchor.map(|a| (a.video_ms.round(), a.sample));
        let mut s = session(None, false, 0.0);
        s.sync(0.0, true, false, 0); // play event: provisional
        s.sync(1.03, true, false, 48_000); // first periodic sync replaces it
        assert_eq!(at(&s), Some((1030.0, 48_000)));
        for k in 2..6 {
            s.sync(k as f64 + 0.03, true, false, k * 48_000);
        }
        s.sync(6.05, true, false, 6 * 48_000); // one sample 20 ms late: the median ignores it
        assert_eq!(at(&s), Some((1030.0, 48_000)));
        s.sync(7.13, true, false, 7 * 48_000); // 100 ms off: set aside (a driver burst?)
        assert_eq!(at(&s), Some((1030.0, 48_000)));
        s.sync(8.13, true, false, 8 * 48_000); // the next agrees: a jump, re-anchor
        assert_eq!(at(&s), Some((8130.0, 8 * 48_000)));
        // Played time follows the video clock: 8.13 s by the last sync + 1 s tail.
        assert_eq!(s.summary(9 * 48_000).played_ms, 9130);
    }

    #[test]
    fn anchor_report_counts_restarts_and_reanchors() {
        let mut s = session(None, false, 0.0);
        assert_eq!(s.anchor_report(), None, "off without MON_ANCHOR_LOG");
        s.anchor_log = Some(AnchorLog::default());
        s.sync(0.0, true, false, 0); // play event: not a periodic sync
        for k in 1..6 {
            s.sync(k as f64 + 0.03, true, false, k * 48_000); // restart, then 4 × offset 30
        }
        s.sync(6.05, true, false, 6 * 48_000); // outlier: no move
        s.sync(7.13, true, false, 7 * 48_000); // jump: set aside
        s.sync(8.13, true, false, 8 * 48_000); // confirmed: restart
        for k in 9..12 {
            s.sync(k as f64 + 0.136, true, false, k * 48_000); // +6 ms: one reanchor
        }
        let r = s.anchor_report().unwrap();
        assert!(r.contains("syncs=10 "), "{r}");
        assert!(r.contains("restarts=2 reanchors=1 set_aside=1"), "{r}");
        assert!(r.contains("p5=30.0 p95=136.0"), "{r}");
    }

    #[test]
    fn seek_makes_training_and_ignores_jumped_notes() {
        // Notes start after a short lead-in (the first analysis frame is centred
        // ~21 ms after capture starts; v2 counts frames that cannot exist as missing).
        let notes = [(100, 400, 60.0), (1000, 500, 62.0), (5100, 400, 64.0)];
        let mut s = session(Some(&notes), true, 0.0);
        s.sync(0.0, true, false, 0);
        feed(&mut s, 0, 28_800, Some(midi_hz(60.0))); // sing 0–0.6 s
        s.sync(5.0, true, true, 28_800); // seek 0.6 s → 5 s
        feed(&mut s, 28_800, 57_600, Some(midi_hz(64.0))); // sing 5–5.6 s
        let sum = s.summary(57_600);
        let r = sum.result.unwrap();
        assert!(!sum.competitive);
        assert!(
            sum.reason
                .is_some_and(|m| m.contains("avançada ou voltada"))
        );
        assert_eq!((r.notes_total, r.notes_hit), (2, 2));
        assert!(r.score >= 99.0, "{r:?}");
        assert_eq!(sum.played_ms, 1200);
    }

    fn capture_config() -> PerformanceConfig {
        PerformanceConfig {
            reference: None,
            competitive: false,
            difficulty: Difficulty::Normal,
            latency_offset_ms: 0.0,
            device_id: None,
            capture: CaptureConfig::default(),
            leak_check: false,
            latency_probe: None,
            reference_capture: true,
            lyrics: false,
        }
    }

    fn capture_session() -> Session {
        let mut s = Session::new(&capture_config());
        s.set_sample_rate(SR);
        s
    }

    #[test]
    fn reference_capture_turns_the_sung_frames_into_notes() {
        let mut s = capture_session();
        s.sync(0.0, true, false, 0);
        feed(&mut s, 0, 24_000, Some(midi_hz(60.0))); // ~0–0.5 s
        feed(&mut s, 24_000, 26_400, None); // 50 ms breath
        feed(&mut s, 26_400, 48_000, Some(midi_hz(64.0))); // ~0.55–1 s
        let sum = s.summary(48_000);
        let notes = sum.captured_notes.clone().unwrap();
        assert_eq!(
            notes.iter().map(|n| n.midi).collect::<Vec<_>>(),
            vec![60.0, 64.0]
        );
        assert!(
            notes[0].start_ms <= 30 && notes[1].start_ms.abs_diff(550) <= 30,
            "{notes:?}"
        );
        assert!(!sum.competitive && sum.reason.is_none());
        assert!(sum.result.is_none() && sum.exploratory.is_none() && sum.leak.is_none());
        let json = serde_json::to_string(&sum).unwrap();
        assert!(json.contains("\"capturedNotes\":[{\"startMs\":"), "{json}");
    }

    #[test]
    fn reference_capture_seek_back_re_records_from_there() {
        let mut s = capture_session();
        s.sync(0.0, true, false, 0);
        feed(&mut s, 0, 48_000, Some(midi_hz(60.0))); // 0–1 s on C4
        s.sync(0.5, true, true, 48_000); // back to 0.5 s
        feed(&mut s, 48_000, 72_000, Some(midi_hz(67.0))); // 0.5–1 s again, now G4
        let notes = s.summary(72_000).captured_notes.unwrap();
        assert_eq!(
            notes.iter().map(|n| n.midi).collect::<Vec<_>>(),
            vec![60.0, 67.0],
            "{notes:?}"
        );
        assert!(notes[0].start_ms + notes[0].dur_ms <= 500, "{notes:?}");
        // Other runs never capture.
        assert!(
            session(None, false, 0.0)
                .summary(0)
                .captured_notes
                .is_none()
        );
    }

    #[test]
    fn reference_capture_is_exclusive() {
        let base = capture_config();
        assert!(validate(&base).is_ok());
        for bad in [
            PerformanceConfig {
                leak_check: true,
                ..base.clone()
            },
            PerformanceConfig {
                latency_probe: Some(probe_clicks()),
                ..base.clone()
            },
            PerformanceConfig {
                reference: Some((
                    MelodyReference {
                        format_version: 1,
                        notes: vec![Note {
                            start_ms: 0,
                            dur_ms: 500,
                            midi: 60.0,
                            lyric: None,
                        }],
                    },
                    0,
                )),
                ..base.clone()
            },
        ] {
            let e = validate(&bad).unwrap_err();
            assert_eq!(e.code, "invalid_input");
        }
    }

    #[test]
    fn ring_drops_count_as_missing_audio_across_scorer_and_session() {
        // SPEC-006 v4 E2: the callback counts every sample, but the ring drops all
        // but the first 100 ms of each note. The scorer alone leaves the missing
        // frames out (high score); the session must make the run training.
        let notes: Vec<(u32, u32, f32)> = (0..5)
            .map(|i| (500 + i * 1200, 1000, 60.0 + 2.0 * i as f32))
            .collect();
        let mut s = session(Some(&notes), true, 0.0);
        s.sync(0.0, true, false, 0);
        let total: u64 = 7000 * 48; // 7 s of callback samples
        let mut delivered = 0u64;
        for k in 0..total / HOP {
            let t = (k * HOP) as f64 / 48.0 + HALF / 48.0;
            let sung = notes
                .iter()
                .find(|&&(st, _, _)| t >= st as f64 && t < st as f64 + 100.0);
            if let Some(&(_, _, m)) = sung {
                s.on_frame(&frame(k * HOP, Some(midi_hz(m))));
                delivered += HOP;
            }
        }
        s.dropped = total - delivered;
        let sum = s.summary(total);
        let r = sum.result.unwrap();
        assert!(
            r.score >= 80.0,
            "the scorer alone does not see the loss: {r:?}"
        );
        assert!(sum.capture.missing_ratio > 0.8, "{:?}", sum.capture);
        assert!(!sum.competitive);
        assert!(sum.reason.is_some_and(|m| m.contains("falhas")));
    }

    #[test]
    fn missing_mic_audio_over_5_percent_makes_training_with_a_reason() {
        // SPEC-006 v3 N2: 2 s of video; the callback delivers `per_s` samples per second.
        let run = |per_s: u64, competitive: bool| {
            let mut s = session(Some(&[(0, 500, 60.0)]), competitive, 0.0);
            s.sync(0.0, true, false, 0);
            s.sync(1.0, true, false, per_s);
            s.sync(2.0, false, false, 2 * per_s); // pause: closes the played stretch
            s.sync(2.0, true, false, 3 * per_s); // resume: the paused second is not counted
            s.summary(3 * per_s)
        };
        let ok = run(46_000, true); // 4.2 % missing
        assert!(
            (ok.capture.missing_ratio - 1.0 / 24.0).abs() < 1e-4,
            "{ok:?}"
        );
        assert!(ok.competitive && ok.reason.is_none(), "{ok:?}");
        let bad = run(44_000, true); // 8.3 % missing
        assert!(!bad.competitive);
        assert_eq!(
            bad.reason.as_deref(),
            Some(
                "O áudio do microfone teve falhas (8,3% do áudio não chegou). Esta performance conta como treino."
            )
        );
        // A run that was never competitive keeps the start reason (none here).
        let training = run(44_000, false);
        assert!(!training.competitive && training.reason.is_none());
        assert!(
            serde_json::to_string(&bad.capture)
                .unwrap()
                .contains("\"missingRatio\":0.083")
        );
    }

    #[test]
    fn guide_vocal_makes_training_after_the_seek_reason_and_skips_lyrics() {
        // SPEC-020 R8: a competitive lyrics run; the guide vocal becomes audible.
        let mut s = lyrics_session(0.0);
        s.sync(10.0, true, false, 0);
        s.on_voice(0, SR, &vec![0.25f32; SR as usize]);
        feed(&mut s, 0, 48_000, Some(midi_hz(57.0)));
        s.guide();
        s.guide(); // later `true`s change nothing
        s.on_voice(48_000, SR, &vec![0.25f32; SR as usize]);
        let sum = s.summary(96_000);
        assert!(!sum.competitive && sum.voice.is_none(), "{sum:?}");
        assert_eq!(sum.reason.as_deref(), Some(REASON_GUIDE));
        assert_eq!(sum.lyrics_reason.as_deref(), Some(REASON_GUIDE_LYRICS));
        assert_eq!(sum.result.unwrap().notes_hit, 1, "pitch is still scored");
        // The seek reason comes first; a pitch-only run gets no lyrics reason.
        let mut s = session(Some(&[(100, 500, 60.0)]), true, 0.0);
        s.sync(0.0, true, false, 0);
        s.guide();
        s.sync(5.0, true, true, 48_000);
        let sum = s.summary(96_000);
        assert!(
            sum.reason
                .is_some_and(|m| m.contains("avançada ou voltada"))
        );
        assert!(sum.lyrics_reason.is_none());
        // Never competitive from the start: the start reason covers it (none here).
        let mut s = session(Some(&[(100, 500, 60.0)]), false, 0.0);
        s.guide();
        assert!(s.summary(0).reason.is_none());
    }

    #[test]
    fn unseeked_validated_run_stays_competitive() {
        let notes = [(100, 500, 60.0)];
        let mut s = session(Some(&notes), true, 0.0);
        s.sync(0.0, true, false, 0);
        feed(&mut s, 0, 48_000, Some(midi_hz(60.0)));
        let sum = s.summary(48_000);
        assert!(sum.competitive);
        assert!(sum.exploratory.is_none());
        assert_eq!(sum.result.unwrap().notes_hit, 1);
    }

    #[test]
    fn ticks_are_decimated_and_carry_feedback_only_while_playing() {
        let notes = [(0, 5000, 60.0)];
        let mut s = session(Some(&notes), false, 0.0);
        let paused = feed(&mut s, 0, 9 * HOP, Some(midi_hz(60.0)));
        assert_eq!(paused.len(), 3);
        assert!(paused.iter().all(|t| t.feedback.is_none()));
        s.sync(0.0, true, false, 9 * HOP);
        let playing = feed(&mut s, 9 * HOP, 99 * HOP, Some(midi_hz(60.0)));
        assert_eq!(playing.len(), 30);
        assert!(playing.last().unwrap().feedback.is_some());
    }

    #[test]
    fn singing_far_from_notes_flags_a_possible_leak_without_invalidating() {
        let notes = [(5000, 1000, 60.0)];
        let mut s = session(Some(&notes), true, 0.0);
        s.sync(0.0, true, false, 0);
        feed(&mut s, 0, 3 * 48_000, Some(220.0)); // 3 s of "voice" in the intro
        let sum = s.summary(3 * 48_000);
        assert!(sum.capture.leak_suspected);
        assert!(sum.competitive);
    }

    #[test]
    fn no_reference_is_never_competitive_and_bad_times_are_ignored() {
        let mut s = session(None, true, 0.0);
        s.sync(f64::NAN, true, false, 0);
        s.sync(-1.0, true, false, 0);
        assert!(s.anchor.is_none());
        let sum = s.summary(0);
        assert!(!sum.competitive && sum.result.is_none() && sum.exploratory.is_some());
    }

    #[test]
    #[ignore = "needs an audio input device"]
    fn live_run_on_the_default_microphone() {
        let ticks = Arc::new(Mutex::new(0u32));
        let counter = ticks.clone();
        let cfg = PerformanceConfig {
            reference: None,
            competitive: true,
            difficulty: Difficulty::Normal,
            latency_offset_ms: 0.0,
            device_id: None,
            capture: CaptureConfig::default(),
            leak_check: false,
            latency_probe: None,
            reference_capture: false,
            lyrics: false,
        };
        let p = LivePerformance::start(cfg, move |_| {
            *counter.lock().unwrap_or_else(|e| e.into_inner()) += 1
        })
        .expect("default microphone opens");
        std::thread::sleep(std::time::Duration::from_millis(1000)); // stream start-up
        p.sync(0.0, true, false, false);
        std::thread::sleep(std::time::Duration::from_millis(1500));
        p.sync(1.5, true, false, false);
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert!(p.take_error().is_none());
        let sum = p.finish();
        let ticks = *ticks.lock().unwrap();
        eprintln!(
            "played {} ms, {ticks} ticks, {:?}",
            sum.played_ms, sum.capture
        );
        // Video clock up to the last sync (1.5 s) + mic-clock tail (~0.5 s, which can
        // run short when the driver drops samples).
        // The 1.5 s up to the last sync is exact; the tail is a lower-bounded estimate.
        assert!((1500..=2200).contains(&sum.played_ms), "{}", sum.played_ms);
        // ~33 Hz nominal; follows the samples the driver actually delivers, which
        // varied 40–46 k/s here, so only require that ticks flow (≥ 10 Hz).
        assert!(ticks >= 30, "{ticks} ticks in ~3 s");
        assert!(!sum.competitive && sum.exploratory.is_some());
    }

    #[test]
    fn summary_serializes_for_capture_json() {
        let json = serde_json::to_string(&session(None, false, 12.5).summary(0)).unwrap();
        assert!(json.contains("\"playedMs\":0"));
        assert!(json.contains("\"leakSuspected\":false"));
        assert!(json.contains("\"latencyOffsetMs\":12.5"));
    }

    // ---------- Leak check (T-004-06) ----------

    /// Regression song (scoring-engine): 10 × 1000 ms notes, 200 ms rests, from 500 ms.
    fn leak_song() -> Vec<(u32, u32, f32)> {
        [60.0, 62.0, 64.0, 65.0, 67.0, 69.0, 67.0, 65.0, 64.0, 62.0]
            .iter()
            .enumerate()
            .map(|(i, &m)| (500 + i as u32 * 1200, 1000, m))
            .collect()
    }

    fn leak_session(notes: &[(u32, u32, f32)], leak_check: bool) -> Session {
        let mut s = session(Some(notes), true, 0.0);
        s.leak_check = leak_check;
        s.competitive = !leak_check;
        s
    }

    #[derive(Clone, Copy, Debug)]
    enum Source {
        /// Sung vowel /a/ (formants F1 700, F2 1220, F3 2600 Hz) on the melody.
        GuideVocal,
        /// Piano-like melody line: 1/k² harmonics, 300 ms decay per note.
        MelodyInstrument,
        /// Accompaniment without melody: root and fifth one octave below, held.
        ChordsOnly,
    }

    /// Speaker sound reaching the mic at `rms_dbfs` (RMS while sounding; −120 =
    /// none) plus room noise at −60 dBFS RMS. Deterministic.
    fn speakers(notes: &[(u32, u32, f32)], src: Source, rms_dbfs: f64) -> Vec<f32> {
        use std::f64::consts::TAU;
        let end_ms = notes.last().map_or(0, |n| n.0 + n.1) as f64 + 700.0;
        let n = (end_ms / 1000.0 * SR as f64) as usize;
        let hz = |m: f64| 440.0 * 2f64.powf((m - 69.0) / 12.0);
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
        let mut raw = vec![0.0f64; n];
        let silent = rms_dbfs <= -100.0;
        for (i, x) in raw.iter_mut().enumerate().filter(|_| !silent) {
            let t = i as f64 * 1000.0 / SR as f64;
            let Some(&(start, dur, m)) = notes.iter().rev().find(|nt| t >= nt.0 as f64) else {
                continue;
            };
            let (m, since) = (m as f64, t - start as f64);
            let in_note = since < dur as f64;
            let ts = i as f64 / SR as f64;
            *x = match src {
                Source::GuideVocal if in_note => (1..=20)
                    .map(|k| {
                        let f = hz(m) * k as f64;
                        formant(f) / k as f64 * (TAU * f * ts).sin()
                    })
                    .sum(),
                Source::MelodyInstrument if in_note => {
                    (1..=8)
                        .map(|k| (TAU * hz(m) * k as f64 * ts).sin() / (k * k) as f64)
                        .sum::<f64>()
                        * (-since / 300.0).exp()
                }
                Source::ChordsOnly => [m - 12.0, m - 5.0]
                    .iter()
                    .map(|&c| (TAU * hz(c) * ts).sin())
                    .sum(),
                _ => 0.0,
            };
        }
        let sounding: Vec<f64> = raw.iter().copied().filter(|v| *v != 0.0).collect();
        let rms =
            (sounding.iter().map(|v| v * v).sum::<f64>() / sounding.len().max(1) as f64).sqrt();
        let gain = if rms > 0.0 {
            10f64.powf(rms_dbfs / 20.0) / rms
        } else {
            0.0
        };
        let noise_amp = 10f64.powf(-60.0 / 20.0) * 3f64.sqrt(); // uniform: RMS = amp/√3
        let mut seed = 0x5EED_u64;
        raw.iter()
            .map(|v| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let u = 2.0 * ((seed >> 11) as f64 / (1u64 << 53) as f64) - 1.0;
                (v * gain + noise_amp * u) as f32
            })
            .collect()
    }

    /// Runs the audio through the real analysis and a session from video time 0.
    fn run_audio(mut s: Session, audio: &[f32]) -> PerformanceSummary {
        s.sync(0.0, true, false, 0);
        for f in audio_engine::analyze_buffer(audio, SR, &CaptureConfig::default()) {
            s.on_frame(&f);
        }
        s.summary(audio.len() as u64)
    }

    /// Evidence for LEAK_MAX_GUIDE_SCORE (SPEC-004 R9). User silent; only the
    /// speakers reach the mic (gate: default noise floor −60 + 10 dB). For each
    /// case: the leak check verdict and the score the leak alone would earn in a
    /// normal run. Invariant: a passed check never lets the leak earn > 5 points.
    /// ~60 s in a debug build (audio synthesis), so manual:
    /// `cargo test -p master-of-notes leak_threshold_evidence -- --ignored --nocapture`
    #[test]
    #[ignore = "slow evidence sweep; numbers are in SPEC-004 R9"]
    fn leak_threshold_evidence() {
        let notes = leak_song();
        eprintln!("| Fonte | Nível (dBFS RMS) | guide_score | Passou | Score só com o vazamento |");
        eprintln!("|---|---|---|---|---|");
        let mut rows = Vec::new();
        for src in [
            Source::GuideVocal,
            Source::MelodyInstrument,
            Source::ChordsOnly,
        ] {
            for level in [-20.0, -30.0, -40.0, -45.0, -50.0, -55.0, -120.0] {
                let audio = speakers(&notes, src, level);
                let check = run_audio(leak_session(&notes, true), &audio);
                let normal = run_audio(leak_session(&notes, false), &audio);
                let v = check.leak.clone().expect("leak verdict");
                let leak_score = normal.result.map_or(0.0, |r| r.score);
                eprintln!(
                    "| {src:?} | {level} | {:.3} | {} | {leak_score:.1} |",
                    v.guide_score, v.passed
                );
                rows.push((src, level, v, leak_score));
            }
        }
        for (src, level, v, leak_score) in &rows {
            if v.passed {
                assert!(
                    *leak_score <= 5.0,
                    "{src:?} at {level} passed but leaks {leak_score}"
                );
            }
        }
        // Room noise alone (no speaker sound) must pass.
        assert!(rows.iter().filter(|r| r.1 == -120.0).all(|r| r.2.passed));
        // A guide vocal well above the gate must fail.
        assert!(
            rows.iter()
                .any(|r| matches!(r.0, Source::GuideVocal) && r.1 == -20.0 && !r.2.passed)
        );
    }

    /// Silent singer, only the speakers reach the mic, lyrics mode on: the highest
    /// voiced fraction of any lyric line (two notes each) as the real analysis
    /// sees it, and the leak check verdict of the same audio.
    fn leak_lyrics(src: Source, level: f64) -> (f32, bool) {
        let notes = leak_song();
        let audio = speakers(&notes, src, level);
        let mut s = leak_session(&notes, false);
        s.lyrics = Some(VoiceTap {
            voice: LyricsVoice::default(),
            resampler: None,
            anchor: None,
            next: 0,
            gate: None,
            gated: Vec::new(),
        });
        let voice = run_audio(s, &audio).voice.expect("lyrics voice");
        let worst = notes
            .chunks(2)
            .map(|p| voice.voiced_fraction(p[0].0, p[1].0 + p[1].1))
            .fold(0.0f32, f32::max);
        let passed = run_audio(leak_session(&notes, true), &audio)
            .leak
            .is_some_and(|v| v.passed);
        (worst, passed)
    }

    /// Evidence for SPEC-018 R8 "voz ativa ≥ 0,3": the recognizer reads a leaking
    /// guide vocal (docs/testing/speech-model.md), so the voiced-frame gate is what
    /// keeps a silent singer at 0. Invariant: whenever the leak check passes, no
    /// line reaches the gate. Manual (slow audio synthesis):
    /// `cargo test -p master-of-notes lyrics_voiced_gate_evidence -- --ignored --nocapture`
    #[test]
    #[ignore = "slow evidence sweep"]
    fn lyrics_voiced_gate_evidence() {
        eprintln!(
            "| Fonte | Nível (dBFS RMS) | Maior fração vozeada por linha | Teste de vazamento passou |"
        );
        eprintln!("|---|---|---|---|");
        for src in [
            Source::GuideVocal,
            Source::MelodyInstrument,
            Source::ChordsOnly,
        ] {
            for level in [-20.0, -30.0, -40.0, -45.0, -50.0, -55.0, -120.0] {
                let (worst, passed) = leak_lyrics(src, level);
                eprintln!("| {src:?} | {level} | {worst:.3} | {passed} |");
                if passed {
                    assert!(worst < 0.3, "{src:?} at {level}: passed, voiced {worst}");
                }
            }
        }
    }

    /// Fast guard of the sweep above: a guide vocal the analysis sees as voice fails
    /// the leak check (so the run is never competitive), and one quiet enough to
    /// pass gives no line any voiced frame.
    #[test]
    fn leaking_guide_vocal_is_voiced_only_when_the_leak_check_fails() {
        let (loud, loud_passed) = leak_lyrics(Source::GuideVocal, -40.0);
        assert!(loud >= 0.3 && !loud_passed, "{loud} {loud_passed}");
        let (quiet, quiet_passed) = leak_lyrics(Source::GuideVocal, -55.0);
        assert!(quiet < 0.3 && quiet_passed, "{quiet} {quiet_passed}");
    }

    #[test]
    fn leak_check_needs_8s_and_3_notes_and_no_seek() {
        let notes = leak_song();
        let audio = speakers(&notes, Source::GuideVocal, -120.0);
        // Full run with no speaker leak: passes, never competitive.
        let ok = run_audio(leak_session(&notes, true), &audio);
        assert!(ok.leak.as_ref().is_some_and(|v| v.passed), "{:?}", ok.leak);
        assert!(!ok.competitive);
        // 5 s only: too short.
        let short = run_audio(leak_session(&notes, true), &audio[..5 * SR as usize]);
        let v = short.leak.unwrap();
        assert!(!v.passed && v.reason.unwrap().contains("curto"));
        // Seek during the check: invalid.
        let mut s = leak_session(&notes, true);
        s.sync(0.0, true, false, 0);
        s.sync(6.0, true, true, 48_000);
        let v = s.summary(20 * 48_000).leak.unwrap();
        assert!(!v.passed && v.reason.unwrap().contains("interrompido"));
        // No reference: cannot judge.
        let mut no_ref = session(None, false, 0.0);
        no_ref.leak_check = true;
        let v = no_ref.summary(0).leak.unwrap();
        assert!(!v.passed && v.reason.unwrap().contains("referência"));
        // Normal runs have no verdict.
        assert!(
            run_audio(leak_session(&notes, false), &audio)
                .leak
                .is_none()
        );
    }

    #[test]
    fn leak_threshold_separates_a_silent_room_from_a_leak() {
        // Fast guard (ideal frames): the guide melody reaching the mic is caught;
        // a few stray in-tune frames (40 ms per 1000 ms note) are tolerated.
        let notes = leak_song();
        let run = |voiced_ms: u32| {
            let mut s = leak_session(&notes, true);
            s.sync(0.0, true, false, 0);
            for k in 0..(13_000 * 48 / HOP) {
                let centre_ms = (k as f64 * HOP as f64 + HALF) / 48.0;
                let f0 = notes
                    .iter()
                    .find(|n| centre_ms >= n.0 as f64 && centre_ms < (n.0 + voiced_ms) as f64)
                    .map(|n| midi_hz(n.2));
                s.on_frame(&frame(k * HOP, f0));
            }
            s.summary(13_000 * 48).leak.unwrap()
        };
        let leak = run(1000);
        assert!(!leak.passed && leak.guide_score > 0.99, "{leak:?}");
        let stray = run(40);
        assert!(
            stray.passed && stray.guide_score <= LEAK_MAX_GUIDE_SCORE,
            "{stray:?}"
        );
    }

    // ---------- Latency probe (T-004-07) ----------

    fn probe_clicks() -> Vec<f64> {
        (0..8).map(|i| 500.0 + i as f64 * 750.0).collect()
    }

    fn probe_session(clicks: Vec<f64>) -> Session {
        let mut s = session(None, false, 0.0);
        s.probe = Some(clicks);
        s
    }

    /// Mic signal of `len` samples: room noise (−60 dBFS) + clap-like bursts at
    /// the given sample positions.
    fn mic_with_claps(len: usize, claps: &[usize]) -> Vec<f32> {
        let mut seed = 0xC1AF_u64;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (2.0 * ((seed >> 11) as f64 / (1u64 << 53) as f64) - 1.0) as f32
        };
        let room = 10f32.powf(-60.0 / 20.0) * 3f32.sqrt();
        let mut x: Vec<f32> = (0..len).map(|_| room * rnd()).collect();
        for &c in claps {
            for k in 0..1440 {
                if let Some(s) = x.get_mut(c + k) {
                    *s += 0.3 * rnd() * (-(k as f32) / 288.0).exp();
                }
            }
        }
        x
    }

    fn feed_raw(s: &mut Session, x: &[f32]) {
        for (i, block) in x.chunks(480).enumerate() {
            s.on_samples(i as u64 * 480, block);
        }
    }

    #[test]
    fn probe_measures_the_delay_through_the_anchor_and_skips_the_pre_roll() {
        // Playback starts (video 0) when the callback counter is at 24 000; the
        // mic hears each click 87 ms later. A loud bang in the pre-roll is ignored.
        let clicks = probe_clicks();
        let start = 24_000usize;
        let mut claps: Vec<usize> = clicks
            .iter()
            .map(|c| start + ((c + 87.0) * 48.0) as usize)
            .collect();
        claps.push(2_000);
        let x = mic_with_claps(start + 7 * 48_000, &claps);
        let mut s = probe_session(clicks);
        s.sync(0.0, true, false, start as u64);
        feed_raw(&mut s, &x);
        let sum = s.summary(x.len() as u64);
        let v = sum.latency.unwrap();
        assert!(v.passed, "{v:?}");
        assert_eq!((v.result.detected, v.result.expected), (8, 8));
        assert!((v.result.offset_ms - 87.0).abs() <= 1.0, "{v:?}");
        assert!(!sum.competitive && sum.result.is_none() && sum.exploratory.is_none());
        assert_eq!(s.probe_first, start as u64); // pre-roll not kept
    }

    #[test]
    fn probe_maps_each_onset_with_the_anchor_of_its_time() {
        // At 3 s of mic time the video reports 3.1 s (re-anchor): clicks after it
        // are measured against the new anchor (+100 ms).
        let clicks: Vec<f64> = (0..5).map(|i| 3500.0 + i as f64 * 750.0).collect();
        let claps: Vec<usize> = clicks
            .iter()
            .map(|c| ((c + 60.0) * 48.0) as usize)
            .collect();
        let x = mic_with_claps(8 * 48_000, &claps);
        let mut s = probe_session(clicks);
        s.sync(0.0, true, false, 0);
        s.sync(3.1, true, false, 3 * 48_000);
        feed_raw(&mut s, &x);
        let v = s.summary(x.len() as u64).latency.unwrap();
        assert!(v.passed, "{v:?}");
        assert!((v.result.offset_ms - 160.0).abs() <= 1.0, "{v:?}");
    }

    #[test]
    fn probe_fails_without_detections_or_after_a_seek() {
        let x = mic_with_claps(7 * 48_000, &[]);
        let mut s = probe_session(probe_clicks());
        s.sync(0.0, true, false, 0);
        feed_raw(&mut s, &x);
        let v = s.summary(x.len() as u64).latency.unwrap();
        assert!(!v.passed && v.result.detected == 0);
        assert!(v.reason.unwrap().contains("Não detectamos"));

        let mut s = probe_session(probe_clicks());
        s.sync(0.0, true, false, 0);
        s.sync(4.0, true, true, 48_000);
        let v = s.summary(7 * 48_000).latency.unwrap();
        assert!(!v.passed && v.reason.unwrap().contains("interrompida"));

        let mut s = probe_session(probe_clicks());
        s.sync(0.0, true, false, 0);
        let v = s.summary(48_000).latency.unwrap(); // stopped after 1 s: 1 click
        assert!(!v.passed && v.reason.unwrap().contains("curta"));
    }

    #[test]
    fn probe_config_is_validated_and_serializes_flat() {
        let base = PerformanceConfig {
            reference: None,
            competitive: false,
            difficulty: Difficulty::Normal,
            latency_offset_ms: 0.0,
            device_id: None,
            capture: CaptureConfig::default(),
            leak_check: false,
            latency_probe: Some(probe_clicks()),
            reference_capture: false,
            lyrics: false,
        };
        assert!(validate(&base).is_ok());
        let both = PerformanceConfig {
            leak_check: true,
            ..base.clone()
        };
        assert!(validate(&both).is_err());
        let offset = PerformanceConfig {
            latency_offset_ms: 120.0,
            ..base.clone()
        };
        assert!(validate(&offset).is_err());
        let nan = PerformanceConfig {
            latency_probe: Some(vec![f64::NAN]),
            ..base.clone()
        };
        assert!(validate(&nan).is_err());
        assert!(
            validate(&PerformanceConfig {
                latency_probe: None,
                ..base
            })
            .is_ok()
        );

        let v = LatencyVerdict {
            result: LatencyResult {
                offset_ms: 87.0,
                jitter_ms: 1.0,
                detected: 8,
                expected: 8,
            },
            passed: true,
            reason: None,
        };
        let json = serde_json::to_string(&v).unwrap();
        assert!(
            json.contains("\"offsetMs\":87.0") && json.contains("\"passed\":true"),
            "{json}"
        );
        assert!(!json.contains("\"result\""), "{json}");
    }

    #[test]
    #[ignore = "needs an audio input device"]
    fn live_probe_on_the_default_microphone() {
        // No click track is played here: proves the raw capture path end to end
        // (clicks counted as expected, a verdict with a reason, no ticks).
        let cfg = PerformanceConfig {
            reference: None,
            competitive: false,
            difficulty: Difficulty::Normal,
            latency_offset_ms: 0.0,
            device_id: None,
            capture: CaptureConfig::default(),
            leak_check: false,
            latency_probe: Some(vec![300.0, 800.0, 1300.0, 1800.0]),
            reference_capture: false,
            lyrics: false,
        };
        let ticks = Arc::new(Mutex::new(0u32));
        let counter = ticks.clone();
        let p = LivePerformance::start(cfg, move |_| {
            *counter.lock().unwrap_or_else(|e| e.into_inner()) += 1
        })
        .expect("default microphone opens");
        std::thread::sleep(std::time::Duration::from_millis(800));
        p.sync(0.0, true, false, false);
        std::thread::sleep(std::time::Duration::from_millis(2300));
        let sum = p.finish();
        let v = sum.latency.expect("probe verdict");
        eprintln!("played {} ms, {v:?}", sum.played_ms);
        assert_eq!(v.result.expected, 4);
        assert!(v.passed || v.reason.is_some());
        assert_eq!(*ticks.lock().unwrap(), 0);
    }

    // ---------- Performance measurement (T-006-07, docs/testing/performance.md) ----------
    // Manual, `--ignored`: they take minutes and the live ones need a microphone.
    // Process stats come from the OS (Get-Process), the same numbers Task Manager shows.

    #[derive(Debug, Clone, Copy)]
    struct ProcStats {
        cpu_s: f64,
        working_set_mb: f64,
        private_mb: f64,
        threads: u32,
    }

    fn proc_stats() -> ProcStats {
        let script = format!(
            "$p=Get-Process -Id {}; [string]::Format([cultureinfo]::InvariantCulture,'{{0}} {{1}} {{2}} {{3}}',$p.TotalProcessorTime.TotalSeconds,$p.WorkingSet64,$p.PrivateMemorySize64,$p.Threads.Count)",
            std::process::id()
        );
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .output()
            .expect("powershell runs");
        let text = String::from_utf8_lossy(&out.stdout);
        let v: Vec<f64> = text
            .split_whitespace()
            .filter_map(|x| x.parse().ok())
            .collect();
        assert_eq!(v.len(), 4, "unexpected Get-Process output: {text}");
        ProcStats {
            cpu_s: v[0],
            working_set_mb: v[1] / 1_048_576.0,
            private_mb: v[2] / 1_048_576.0,
            threads: v[3] as u32,
        }
    }

    /// T-016-03 (SPEC-016 R7): with PERF_PREPARE_MODEL=<installed .onnx>, the vocal
    /// separation (>99% of prepare_song's cost) runs in a loop on a background thread
    /// until `stop`, with prepare's thread count or PERF_PREPARE_THREADS.
    /// Returns (threads, handle → (chunks done, seconds)).
    #[allow(clippy::type_complexity)]
    fn background_separation(
        stop: &Arc<std::sync::atomic::AtomicBool>,
    ) -> Option<(usize, std::thread::JoinHandle<(u32, f64)>)> {
        use std::time::Instant;
        std::env::var_os("PERF_PREPARE_MODEL").map(|path| {
            let threads = std::env::var("PERF_PREPARE_THREADS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or_else(crate::prepare::intra_threads);
            let stop = stop.clone();
            let handle = std::thread::spawn(move || {
                const MODEL_SR: u32 = 44_100; // the model's rate (the mic test uses SR)
                // 60 s of audio (the separation cost does not depend on the content).
                let mix: Vec<f32> = (0..60 * MODEL_SR as usize)
                    .map(|i| {
                        (0.2 * (std::f64::consts::TAU * 220.0 * i as f64 / MODEL_SR as f64).sin())
                            as f32
                    })
                    .collect();
                let model = song_analysis::known_models()[0];
                let mut sep = song_analysis::Separator::load_with_threads(
                    std::path::Path::new(&path),
                    &model,
                    threads,
                )
                .expect("model loads");
                let (t, mut chunks) = (Instant::now(), 0u32);
                loop {
                    match sep.vocals(&mix, MODEL_SR, &mut |f| chunks += u32::from(f > 0.0), &stop) {
                        Ok(_) => {}
                        Err(song_analysis::AnalysisError::Cancelled) => break,
                        Err(e) => panic!("separation: {e}"),
                    }
                }
                (chunks, t.elapsed().as_secs_f64())
            });
            (threads, handle)
        })
    }

    /// 5-minute reference: 500 notes of 500 ms with 100 ms rests.
    fn five_minute_song() -> Vec<(u32, u32, f32)> {
        (0..500)
            .map(|i| (500 + i * 600, 500, 60.0 + (i % 12) as f32))
            .collect()
    }

    fn song_config(probe: bool) -> PerformanceConfig {
        let notes = five_minute_song();
        PerformanceConfig {
            reference: Some((
                MelodyReference {
                    format_version: 1,
                    notes: notes
                        .iter()
                        .map(|&(s, d, m)| Note {
                            start_ms: s,
                            dur_ms: d,
                            midi: m,
                            lyric: None,
                        })
                        .collect(),
                },
                0,
            )),
            competitive: true,
            difficulty: Difficulty::Normal,
            latency_offset_ms: 0.0,
            device_id: None,
            capture: CaptureConfig::default(),
            leak_check: false,
            latency_probe: probe.then(Vec::new),
            reference_capture: false,
            lyrics: false,
        }
    }

    fn percentile(sorted: &[f64], p: f64) -> f64 {
        if sorted.is_empty() {
            return f64::NAN;
        }
        sorted[((sorted.len() - 1) as f64 * p).round() as usize]
    }

    /// (a) compute cost and (d) finish cost, offline: 5 min of a sung melody
    /// (4-harmonic tone on the reference) through the real analysis and session.
    #[test]
    #[ignore = "measurement (T-006-07), ~10-60 s"]
    fn perf_offline_5_minutes() {
        use std::time::Instant;
        let notes = five_minute_song();
        let secs = 300.5;
        let n = (secs * SR as f64) as usize;
        let mut phase = 0.0f64;
        let audio: Vec<f32> = (0..n)
            .map(|i| {
                let t = i as f64 * 1000.0 / SR as f64;
                match notes
                    .iter()
                    .find(|x| t >= x.0 as f64 && t < (x.0 + x.1) as f64)
                {
                    Some(x) => {
                        let hz = 440.0 * 2f64.powf((x.2 as f64 - 69.0) / 12.0);
                        phase = (phase + std::f64::consts::TAU * hz / SR as f64)
                            % std::f64::consts::TAU;
                        (0.2 * (1..=4)
                            .map(|k| (phase * k as f64).sin() / k as f64)
                            .sum::<f64>()) as f32
                    }
                    None => 0.0,
                }
            })
            .collect();
        let before = proc_stats();
        let t0 = Instant::now();
        let frames = audio_engine::analyze_buffer(&audio, SR, &CaptureConfig::default());
        let t_analysis = t0.elapsed().as_secs_f64();
        let mut s = Session::new(&song_config(false));
        s.set_sample_rate(SR);
        s.sync(0.0, true, false, 0);
        let t1 = Instant::now();
        for f in &frames {
            s.on_frame(f);
        }
        let t_session = t1.elapsed().as_secs_f64();
        let t2 = Instant::now();
        let sum = s.summary(n as u64);
        let t_finish = t2.elapsed().as_secs_f64();
        let after = proc_stats();
        let r = sum.result.unwrap();
        eprintln!(
            "PERF offline {secs} s audio, {} frames: analysis {:.2} s ({:.2}% of a core), session+scorer {:.3} s ({:.3}%), finish {:.3} ms; score {} ({}/{} notes); private MB {:.0} -> {:.0}",
            frames.len(),
            t_analysis,
            100.0 * t_analysis / secs,
            t_session,
            100.0 * t_session / secs,
            1000.0 * t_finish,
            r.score,
            r.notes_hit,
            r.notes_total,
            before.private_mb,
            after.private_mb
        );
        assert_eq!(r.notes_total, 500);
        assert!(r.score >= 95.0, "{r:?}");
    }

    /// (a) live CPU/memory over 5 min and (b) latency from the audio callback
    /// to on_tick, on the default microphone, in real time.
    #[test]
    #[ignore = "measurement (T-006-07), 5 min, needs a microphone"]
    fn perf_live_5_minutes_cpu_memory_and_tick_latency() {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::time::{Duration, Instant};
        let minutes: f64 = std::env::var("PERF_MINUTES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(5.0);
        if std::env::var("PERF_HIGH_PRIORITY").is_ok() {
            // Profiling experiment: is the latency tail OS scheduling under load?
            let script = format!(
                "(Get-Process -Id {}).PriorityClass='High'",
                std::process::id()
            );
            let _ = std::process::Command::new("powershell")
                .args(["-NoProfile", "-Command", &script])
                .status();
        }
        // Song preparation in the background (PERF_PREPARE_MODEL, T-016-03).
        let stop = Arc::new(AtomicBool::new(false));
        let prep = background_separation(&stop);
        // T-018-12: PERF_LYRICS=1 keeps the 16 kHz voice buffer on (lyrics mode).
        let lyrics = std::env::var_os("PERF_LYRICS").is_some();
        let session = Arc::new(Mutex::new(Session::new(&PerformanceConfig {
            lyrics,
            ..song_config(false)
        })));
        let ticks = Arc::new(Mutex::new(Vec::<(Instant, u64)>::with_capacity(40_000)));
        let (s2, t2) = (session.clone(), ticks.clone());
        let before = proc_stats();
        let half = window_len(SR) as u64 / 2;
        let on_frame = move |f: AnalysisFrame| {
            let tick = lock(&s2).on_frame(&f);
            if tick.is_some() {
                // The newest audio this tick depends on: the frame's last sample.
                let end = f.sample_index + 2 * half;
                t2.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push((Instant::now(), end));
            }
        };
        let cap = if lyrics {
            let s3 = session.clone();
            Capture::start_tapped(
                None,
                CaptureConfig::default(),
                move |i, sr, block| lock(&s3).on_voice(i, sr, block),
                on_frame,
            )
        } else {
            Capture::start(None, CaptureConfig::default(), on_frame)
        }
        .expect("default microphone opens");
        lock(&session).set_sample_rate(cap.sample_rate());
        std::thread::sleep(Duration::from_millis(500));
        let start = Instant::now();
        lock(&session).sync(0.0, true, false, cap.captured_samples());
        // Mid-run process stats on another thread: never stall the polling loop.
        let mid_stats = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs_f64(minutes * 30.0));
            proc_stats()
        });
        // Poll the callback counter. Each change is stored with the last poll that
        // still saw the old value and the first that sees the new one: the callback
        // delivered those samples in between. ~1 change per 10 ms driver period.
        let mut arrivals: Vec<(Instant, Instant, u64)> = Vec::with_capacity(40_000);
        let mut next_sync = Duration::from_millis(250);
        let (mut last_poll, mut last_n) = (Instant::now(), cap.captured_samples());
        while start.elapsed().as_secs_f64() < minutes * 60.0 {
            let now = Instant::now();
            let n = cap.captured_samples();
            if n != last_n {
                arrivals.push((last_poll, now, n));
                last_n = n;
            }
            last_poll = now;
            if start.elapsed() >= next_sync {
                // UI-like sync every 250 ms with the "video" time = wall time.
                lock(&session).sync(start.elapsed().as_secs_f64(), true, false, n);
                next_sync += Duration::from_millis(250);
            }
            std::thread::sleep(Duration::from_micros(500));
        }
        let mid = mid_stats.join().ok();
        let end_stats = proc_stats();
        stop.store(true, Ordering::SeqCst);
        if let Some((threads, (chunks, secs))) =
            prep.map(|(n, h)| (n, h.join().expect("background separation ran")))
        {
            eprintln!(
                "PERF separation in background, {threads} ONNX threads: {chunks} chunks of 5.75 s in {secs:.0} s = {:.2}x real time",
                chunks as f64 * 5.747 / secs
            );
        }
        let err = cap.take_error();
        let captured_end = cap.captured_samples();
        eprintln!(
            "PERF ring drops (analysis stalled): {} samples",
            cap.dropped_samples()
        );
        drop(cap);
        let t_fin = Instant::now();
        let sum = lock(&session).summary(captured_end);
        let finish_ms = t_fin.elapsed().as_secs_f64() * 1000.0;
        if let Some(v) = &sum.voice {
            eprintln!(
                "PERF lyrics voice: {} samples at 16 kHz = {:.1} s, {:.1} MB",
                v.pcm.len(),
                v.pcm.len() as f64 / 16_000.0,
                v.pcm.capacity() as f64 * 4.0 / 1e6
            );
        }
        let ticks = ticks.lock().unwrap_or_else(|e| e.into_inner());
        // Callback arrival of sample `end`: midpoint of the poll bracket of the
        // first counter change reaching it. Brackets > 5 ms (polling stalled) are
        // too uncertain and are counted apart, not used.
        let mut lat: Vec<f64> = Vec::with_capacity(ticks.len());
        let mut worst: Vec<(f64, f64)> = Vec::new();
        let (mut j, mut uncertain) = (0, 0u32);
        for &(t_tick, end) in ticks.iter() {
            while j < arrivals.len() && arrivals[j].2 < end {
                j += 1;
            }
            if j == 0 || j >= arrivals.len() {
                continue;
            }
            let (t0, t1, _) = arrivals[j];
            if t1 - t0 > Duration::from_millis(5) {
                uncertain += 1;
                continue;
            }
            let t_cb = t0 + (t1 - t0) / 2;
            if t_tick >= t_cb {
                let ms = (t_tick - t_cb).as_secs_f64() * 1000.0;
                lat.push(ms);
                worst.push((ms, (t_tick - start).as_secs_f64()));
            }
        }
        lat.sort_by(f64::total_cmp);
        worst.sort_by(|a, b| b.0.total_cmp(&a.0));
        eprintln!(
            "PERF worst (ms, s since start): {:?}",
            &worst[..worst.len().min(6)]
        );
        // Driver delivery period: time between consecutive counter changes.
        let mut gaps: Vec<f64> = arrivals
            .windows(2)
            .map(|w| (w[1].1 - w[0].1).as_secs_f64() * 1000.0)
            .collect();
        gaps.sort_by(f64::total_cmp);
        let wall = start.elapsed().as_secs_f64();
        let cpu = end_stats.cpu_s - before.cpu_s;
        eprintln!(
            "PERF live {wall:.0} s: process CPU {cpu:.2} s = {:.2}% of a core (includes the 0.5 ms polling loop); \
             private MB {:.1} -> mid {:.1} -> end {:.1}; WS MB {:.1} -> {:.1}; threads {} -> {}; ticks {} ({:.1}/s); \
             latency callback->on_tick ms p50 {:.1} p95 {:.1} p99 {:.1} max {:.1} (n {}, {uncertain} uncertain dropped); driver period ms p50 {:.2} p99 {:.2}; \
             finish {finish_ms:.2} ms; err {err:?}; played {} ms; missing audio {:.2}%",
            100.0 * cpu / wall,
            before.private_mb,
            mid.map_or(f64::NAN, |m| m.private_mb),
            end_stats.private_mb,
            before.working_set_mb,
            end_stats.working_set_mb,
            before.threads,
            end_stats.threads,
            ticks.len(),
            ticks.len() as f64 / wall,
            percentile(&lat, 0.5),
            percentile(&lat, 0.95),
            percentile(&lat, 0.99),
            lat.last().copied().unwrap_or(f64::NAN),
            lat.len(),
            percentile(&gaps, 0.5),
            percentile(&gaps, 0.99),
            sum.played_ms,
            100.0 * sum.capture.missing_ratio,
        );
        assert!(err.is_none());
        assert!(!lat.is_empty());
    }

    /// (f) T-019-04, SPEC-019 R4: the end-of-song lyrics analysis on 4 min of voice, through
    /// the app's code (`with_recognizer` cache + `analyze_lyrics`, the body of
    /// `live::finish_lyrics`) with the real recognizer; twice, so the second run is from
    /// the cache. PERF_VOICE_F32 = mono 16 kHz f32le voice (`spike --dump`);
    /// MON_SPEECH_MODEL_DIR = installed model folder; PERF_PREPARE_MODEL as in (e).
    #[test]
    #[ignore = "measurement (T-019-04), needs the speech model and a voice file"]
    fn perf_lyrics_end_of_song() {
        use crate::live::{LiveState, LyricsRun, Transcriber, analyze_lyrics, with_recognizer};
        use std::sync::atomic::AtomicBool;
        use std::time::Instant;
        let (Some(voice), Some(dir)) = (
            std::env::var_os("PERF_VOICE_F32"),
            std::env::var_os("MON_SPEECH_MODEL_DIR"),
        ) else {
            eprintln!("skipped: set PERF_VOICE_F32 and MON_SPEECH_MODEL_DIR");
            return;
        };
        let bytes = std::fs::read(&voice).expect("voice file");
        let pcm: Vec<f32> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        let model = speech::known_speech_models()[0];
        let loads = std::cell::Cell::new(0.0f64);
        let load = |id: &str| -> Result<Box<dyn Transcriber>, String> {
            let t = Instant::now();
            let m = speech::known_speech_models()
                .iter()
                .find(|m| m.id == id)
                .ok_or("unknown model")?;
            let r = speech::Recognizer::load(
                std::path::Path::new(&dir),
                m,
                crate::prepare::intra_threads(),
            )
            .map_err(|e| e.to_string())?;
            loads.set(loads.get() + t.elapsed().as_secs_f64());
            Ok(Box::new(r))
        };
        let run = LyricsRun {
            mode: scoring_engine::LyricsMode::Combined,
            lyrics_id: 1,
            revision: 1,
            validated: true,
            lines: Vec::new(),
            language: Some("en".into()),
            model_id: model.id.into(),
        };
        let stop = Arc::new(AtomicBool::new(false));
        let prep = background_separation(&stop);
        if prep.is_some() {
            std::thread::sleep(std::time::Duration::from_secs(5)); // separation at full speed
        }
        let live = LiveState::default();
        for pass in ["first (loads the model)", "second (cached)"] {
            let voice = LyricsVoice {
                pcm: pcm.clone(),
                ..LyricsVoice::default()
            };
            let mut result = ScoreResult::default();
            let (t, l0) = (Instant::now(), loads.get());
            let segments = with_recognizer(&live, &load, &run.model_id, |r| {
                analyze_lyrics(
                    &run,
                    voice,
                    &mut result,
                    r,
                    &mut |_| {},
                    &AtomicBool::new(false),
                )
            })
            .expect("recognizer loads")
            .expect("lyrics analysed");
            let total = t.elapsed().as_secs_f64();
            let load_s = loads.get() - l0;
            eprintln!(
                "PERF lyrics end of song, {pass}: {:.0} s of voice, total {total:.2} s = load {load_s:.2} s + recognize {:.2} s; {} segments; peak WS {:.0} MB; separation in background: {}",
                pcm.len() as f64 / 16_000.0,
                total - load_s,
                segments.len(),
                peak_working_set_mb(),
                prep.is_some()
            );
        }
        // T-018-16b: the end of the song arrives while a queue job recognizes in the
        // background (same cache and lock; the job's stop flag follows `preempt` as in
        // `jobs::recognize_yielding`, polled every 10 ms).
        if std::env::var_os("PERF_PREEMPT").is_some() {
            use std::sync::atomic::Ordering::{Acquire, Release, SeqCst};
            let job_started = AtomicBool::new(false);
            let (job, waited, total) = std::thread::scope(|s| {
                let job = s.spawn(|| {
                    let (stop, done) = (AtomicBool::new(false), AtomicBool::new(false));
                    std::thread::scope(|w| {
                        w.spawn(|| {
                            while !done.load(Acquire) {
                                if live.preempt_flag().load(Acquire) {
                                    stop.store(true, Release);
                                    return;
                                }
                                std::thread::sleep(std::time::Duration::from_millis(10));
                            }
                        });
                        let cached = |_: &str| -> Result<Box<dyn Transcriber>, String> {
                            Err("not cached".into())
                        };
                        let r = with_recognizer(&live, &cached, &run.model_id, |r| {
                            job_started.store(true, SeqCst);
                            r.transcribe(&pcm, None, &mut |_| {}, &stop)
                        });
                        done.store(true, Release);
                        r
                    })
                });
                while !job_started.load(SeqCst) {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                std::thread::sleep(std::time::Duration::from_secs(10)); // job mid-recognition
                let voice = LyricsVoice {
                    pcm: pcm.clone(),
                    ..LyricsVoice::default()
                };
                let mut result = ScoreResult::default();
                let t = Instant::now();
                live.preempt_flag().store(true, Release); // what finish_lyrics raises
                let mut waited = None;
                with_recognizer(&live, &load, &run.model_id, |r| {
                    waited = Some(t.elapsed().as_secs_f64());
                    analyze_lyrics(
                        &run,
                        voice,
                        &mut result,
                        r,
                        &mut |_| {},
                        &AtomicBool::new(false),
                    )
                })
                .expect("recognizer cached")
                .expect("lyrics analysed");
                let total = t.elapsed().as_secs_f64();
                live.preempt_flag().store(false, Release);
                (job.join().expect("job thread"), waited, total)
            });
            eprintln!(
                "PERF lyrics end of song, preempting a background recognition: total {total:.2} s = waiting for the job {:.2} s + recognize {:.2} s; job result: {}",
                waited.unwrap_or(f64::NAN),
                total - waited.unwrap_or(0.0),
                match job {
                    Ok(Err(crate::live::TranscribeError::Cancelled)) =>
                        "cancelled (yielded)".to_string(),
                    other => format!("{other:?}"),
                }
            );
        }
        stop.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some((threads, h)) = prep {
            let (chunks, secs) = h.join().expect("background separation ran");
            eprintln!(
                "PERF separation in background, {threads} ONNX threads: {:.2}x real time",
                chunks as f64 * 5.747 / secs
            );
        }
    }

    fn peak_working_set_mb() -> f64 {
        let script = format!("(Get-Process -Id {}).PeakWorkingSet64", std::process::id());
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .output()
            .expect("powershell runs");
        String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse::<f64>()
            .map_or(f64::NAN, |b| b / 1_048_576.0)
    }

    /// (c) stability: 10 performances in a row in the same process; threads and
    /// memory must return to the same level.
    #[test]
    #[ignore = "measurement (T-006-07), ~10 × 30 s, needs a microphone"]
    fn perf_stability_10_runs() {
        use std::time::{Duration, Instant};
        let secs: u64 = std::env::var("PERF_RUN_SECONDS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(30);
        let baseline = proc_stats();
        let mut rows = Vec::new();
        for run in 1..=10 {
            let p = LivePerformance::start(song_config(false), |_| {}).expect("mic opens");
            let start = Instant::now();
            p.sync(0.0, true, false, false);
            while start.elapsed() < Duration::from_secs(secs) {
                std::thread::sleep(Duration::from_millis(250));
                p.sync(start.elapsed().as_secs_f64(), true, false, false);
            }
            // End of the song (pause), as the UI does before finishing; the
            // stats call below must not count as played time.
            p.sync(start.elapsed().as_secs_f64(), false, false, false);
            let during = proc_stats();
            // finish() step by step (same code path) to attribute its cost.
            let t = Instant::now();
            let now = p.capture.captured_samples();
            let LivePerformance { capture, session } = p;
            drop(capture);
            let teardown_ms = t.elapsed().as_secs_f64() * 1000.0;
            let t = Instant::now();
            let sum = lock(&session).summary(now);
            let summary_ms = t.elapsed().as_secs_f64() * 1000.0;
            let after = proc_stats();
            eprintln!(
                "PERF run {run}: threads during {} after {}; private MB during {:.1} after {:.1}; finish = device teardown {teardown_ms:.1} ms + summary {summary_ms:.2} ms; played {} ms",
                during.threads, after.threads, during.private_mb, after.private_mb, sum.played_ms
            );
            rows.push((during, after));
        }
        let first = rows[0].1;
        let last = rows[9].1;
        eprintln!(
            "PERF stability: baseline threads {} private {:.1} MB; after run 1 {} / {:.1}; after run 10 {} / {:.1}",
            baseline.threads,
            baseline.private_mb,
            first.threads,
            first.private_mb,
            last.threads,
            last.private_mb
        );
        // Our analysis thread and cpal's stream thread are joined on drop. What
        // remains varies with the Windows thread pool used by WASAPI (measured:
        // plateaus of 7 to 10). A per-run leak would add one thread per run.
        assert!(
            rows[1..].iter().all(|r| r.1.threads <= first.threads + 5),
            "threads leaked"
        );
        assert!(last.private_mb - first.private_mb < 5.0, "memory grew");
    }

    // ---------- T-022-11: sync anchor error model ----------

    /// Measured in Chromium (e2e/anchor-timing.e2e.ts, 40 plays, headless at 60 Hz): per play,
    /// (error of `currentTime` at the `play` event in video ms, `play` → first frame on screen in ms).
    const PLAY_MEASURED: [(f64, f64); 40] = [
        (85.4, 91.2),
        (64.4, 70.0),
        (85.1, 90.7),
        (55.3, 60.9),
        (66.1, 71.8),
        (68.0, 73.7),
        (77.2, 82.9),
        (86.9, 92.6),
        (58.6, 81.0),
        (73.4, 79.1),
        (65.4, 71.1),
        (69.9, 75.6),
        (60.0, 65.7),
        (67.5, 73.3),
        (57.3, 63.0),
        (84.1, 89.7),
        (62.9, 68.7),
        (71.6, 77.3),
        (91.1, 96.9),
        (67.0, 72.7),
        (62.8, 68.6),
        (59.8, 65.5),
        (84.8, 90.5),
        (83.9, 89.7),
        (78.8, 84.5),
        (67.8, 73.5),
        (91.1, 96.8),
        (83.1, 72.2),
        (86.7, 92.5),
        (83.7, 89.4),
        (77.4, 83.1),
        (82.9, 88.6),
        (75.0, 80.8),
        (85.7, 91.5),
        (79.6, 85.2),
        (83.3, 89.1),
        (60.6, 66.4),
        (87.2, 92.9),
        (69.0, 74.4),
        (79.8, 85.5),
    ];

    struct XorShift(u64);
    impl XorShift {
        /// Uniform in [0, 1).
        fn u(&mut self) -> f64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }
        fn exp(&mut self, mean: f64) -> f64 {
            -mean * (1.0 - self.u()).ln()
        }
    }

    #[derive(Clone, Copy)]
    struct Rig {
        /// Display frame period (ms): rVFC's mediaTime is the frame shown one frame after `now`.
        frame_ms: f64,
        /// Audio callback block (ms): `captured_samples` only moves once per block.
        block_ms: f64,
        /// ❓ IPC JS → Rust: busy main thread for the first second after `play` (React re-renders).
        heavy_start: bool,
    }

    /// One 180 s run: song-time error of the session's anchor (video ms, + = ahead), every 100 ms
    /// of mic time from the first frame on screen.
    fn anchor_run(seed: u64, rig: Rig) -> Vec<f64> {
        let mut rng = XorShift(0x9E37_79B9_7F4A_7C15 ^ seed.wrapping_mul(0xBF58_476D_1CE4_E5B9));
        let sr = SR as f64 / 1000.0; // samples per ms
        let mut s = session(None, false, 0.0);
        let drift = (rng.u() * 2.0 - 1.0) * 50e-6; // video clock vs mic clock, ±50 ppm
        let (play_err, start) = PLAY_MEASURED[seed as usize % PLAY_MEASURED.len()];
        let (v0, t_play) = (5000.0, 1000.0 + rng.u() * rig.block_ms);
        let t_start = t_play + start;
        let media = |t: f64| v0 + (t - t_start) * (1.0 + drift);
        let ipc = |rng: &mut XorShift, t: f64| {
            let base = 0.3 + rng.exp(0.7);
            let spike = if rng.u() < 0.03 {
                5.0 + rng.u() * 20.0
            } else {
                0.0
            };
            let busy = if rig.heavy_start && t - t_play < 1000.0 {
                2.0 + rng.exp(5.0)
                    + if rng.u() < 0.15 {
                        10.0 + rng.u() * 30.0
                    } else {
                        0.0
                    }
            } else {
                0.0
            };
            base + spike + busy
        };
        let count = |t: f64| ((t / rig.block_ms).floor() * rig.block_ms * sr) as u64;
        // (arrival in mic ms, video ms) in arrival order.
        let mut syncs = vec![(t_play + ipc(&mut rng, t_play), media(t_play) + play_err)];
        let first_lead = if rng.u() < 3.0 / 40.0 { 2.0 } else { 1.0 } * rig.frame_ms;
        let mut tc = t_start - first_lead;
        let mut lead = first_lead;
        let mut last = f64::NEG_INFINITY;
        let end = t_start + 180_000.0;
        while tc < end {
            if tc - last >= 250.0 {
                last = tc;
                let arrival = (tc + ipc(&mut rng, tc)).max(syncs.last().map_or(0.0, |x| x.0));
                syncs.push((arrival, media(tc + lead)));
            }
            lead = rig.frame_ms;
            tc += rig.frame_ms;
        }
        let mut errs = Vec::new();
        let mut k = 0;
        let mut t = t_start;
        while t < end {
            while k < syncs.len() && syncs[k].0 <= t {
                s.sync(syncs[k].1 / 1000.0, true, false, count(syncs[k].0));
                k += 1;
            }
            if let Some(a) = s.anchor {
                errs.push(s.video_ms_at(a, (t * sr) as u64) - media(t));
            }
            t += 100.0;
        }
        errs
    }

    fn pct(v: &mut [f64], p: f64) -> f64 {
        v.sort_by(f64::total_cmp);
        v[((v.len() - 1) as f64 * p).round() as usize]
    }

    /// (bias, p95 |error − bias| over all frames, p5–p95 width of the per-run median error) in ms.
    fn anchor_stats(rig: Rig, runs: u64) -> (f64, f64, f64) {
        let per_run: Vec<Vec<f64>> = (0..runs).map(|seed| anchor_run(seed, rig)).collect();
        let mut all: Vec<f64> = per_run.iter().flatten().copied().collect();
        let bias = pct(&mut all, 0.5);
        let mut dev: Vec<f64> = all.iter().map(|e| (e - bias).abs()).collect();
        let mut levels: Vec<f64> = per_run.iter().map(|r| pct(&mut r.clone(), 0.5)).collect();
        let width = pct(&mut levels, 0.95) - pct(&mut levels, 0.05);
        (bias, pct(&mut dev, 0.95), width)
    }

    #[test]
    #[ignore = "measurement (T-022-11): prints the anchor error model table"]
    fn anchor_error_model() {
        eprintln!(
            "\n| Tela | Bloco do microfone | IPC no início | viés (ms) | p95 do erro − viés (ms) | nível entre execuções, p5–p95 (ms) |\n|---|---|---|---|---|---|"
        );
        for (screen, frame_ms) in [("60 Hz", 1000.0 / 60.0), ("144 Hz", 1000.0 / 144.0)] {
            for block_ms in [10.0, 20.0] {
                for heavy_start in [false, true] {
                    let rig = Rig {
                        frame_ms,
                        block_ms,
                        heavy_start,
                    };
                    let (bias, p95, width) = anchor_stats(rig, 200);
                    eprintln!(
                        "| {screen} | {block_ms} ms | {} | {bias:+.1} | {p95:.1} | {width:.1} |",
                        if heavy_start { "carregado" } else { "leve" }
                    );
                }
            }
        }
    }

    /// Singing at `hz_at(sample)` (harmonic tone, 0.2 peak) over −60 dBFS noise, `rate` samples/s.
    fn sing(len: usize, rate: f64, hz_at: impl Fn(usize) -> Option<f64>) -> Vec<f32> {
        use std::f64::consts::TAU;
        let (mut phase, mut seed) = (0.0f64, 0x51_C0DE_u64);
        let noise_amp = 10f64.powf(-60.0 / 20.0) * 3f64.sqrt(); // uniform: RMS = amp/√3
        (0..len)
            .map(|i| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let u = 2.0 * ((seed >> 11) as f64 / (1u64 << 53) as f64) - 1.0;
                let voice = hz_at(i).map_or(0.0, |hz| {
                    phase = (phase + TAU * hz / rate) % TAU;
                    0.2 * (1..=4)
                        .map(|k| (phase * k as f64).sin() / k as f64)
                        .sum::<f64>()
                });
                (voice + noise_amp * u) as f32
            })
            .collect()
    }

    /// T-022-24: end to end on the microphone path, without hardware. Synthetic singing goes
    /// through the real capture path (`audio_engine::analyze_packets`: gap fill, ring, analysis)
    /// into a `Session` fed like a live run: the mic started 0.7 s before the video and the
    /// driver loses one 10 ms packet in 25 (4%, under `MAX_MISSING_RATIO`; the gap fill keeps the
    /// sample count on the wall clock), 120 ms of latency, a reference offset, syncs every 250 ms
    /// with stale video times (0–15 ms), and a 2 s pause between notes where the singer hums off
    /// key. The score must match the `Scorer` fed directly with ideal frames in song time: a
    /// break between performance.rs (anchor, latency, discards, offset) and the scoring engine
    /// (sync search, key-relative rhythm) shows here even when each passes its own tests.
    #[test]
    fn mic_path_scores_like_the_scorer_in_song_time() {
        // A lost packet at the edge of a late singer's note moves its points either way.
        let runs = mic_path_runs(&MicRig::default(), |k| k % 25 == 24);
        same_score(
            runs.into_iter().map(|r| (r.case, r.summary, r.direct)),
            0.06,
        );
    }

    /// T-022-31: bursts of 10 lost packets (100 ms) every 2.3 s, 4.3% missing, stay competitive,
    /// and what arrived scores like the same frames placed at their true song time: a sync that
    /// lands mid-burst sees the mic count behind by the lost packets and must not move the
    /// anchor. At 6.6% missing the run is training.
    #[test]
    fn bursts_of_lost_packets_keep_the_anchor() {
        let runs = mic_path_runs(&MicRig::default(), |k| k % 230 >= 220);
        same_score(runs.into_iter().map(|r| (r.case, r.summary, r.holed)), 0.04);
        for MicRun { case, summary, .. } in mic_path_runs(&MicRig::default(), |k| k % 150 >= 140) {
            assert!(!summary.competitive, "{case}");
            let reason = summary.reason.unwrap_or_default();
            assert!(
                reason.contains("(6,6% do áudio não chegou)"),
                "{case}: {reason}"
            );
        }
    }

    /// T-022-43: each run is competitive, keeps one anchor per play stretch (2: the start and
    /// the resume after the pause), sets no sync aside and scores within 0.1 of the `Scorer`
    /// fed the frames that arrived at their true song time.
    fn steady(runs: Vec<MicRun>) {
        for r in runs {
            let live = r.summary.result.expect("scored run");
            assert!(r.summary.competitive, "{}", r.case);
            assert_eq!((r.restarts, r.set_aside), (2, 0), "{}", r.case);
            assert_eq!(live.notes_hit, r.holed.notes_hit, "{}", r.case);
            assert!(
                (live.score - r.holed.score).abs() <= 0.101,
                "{}: session {} vs {}",
                r.case,
                live.score,
                r.holed.score
            );
        }
    }

    /// T-022-43: packet sizes drivers use (441, 512 and 1024 samples, 480/512 alternating at
    /// 48 kHz; 441 at 44.1 kHz; 960 at 96 kHz). No resampling on this path: the analysis and
    /// the anchor run at the device rate. Without loss the frames at their true song time are
    /// the direct ones, so this is also Δ ≤ 0.1 against the direct `Scorer`.
    #[test]
    fn packet_sizes_and_device_rates_keep_the_anchor() {
        let d = MicRig {
            singers: IN_TOLERANCE,
            ..MicRig::default()
        };
        for rig in [
            MicRig {
                sizes: &[441],
                ..d.clone()
            },
            MicRig {
                sizes: &[512],
                ..d.clone()
            },
            MicRig {
                sizes: &[1024],
                ..d.clone()
            },
            MicRig {
                sizes: &[480, 512],
                ..d.clone()
            },
            MicRig {
                rate: 44_100,
                sizes: &[441],
                ..d.clone()
            },
            MicRig {
                rate: 96_000,
                sizes: &[960],
                ..d.clone()
            },
        ] {
            let runs = mic_path_runs(&rig, |_| false);
            for r in &runs {
                let live = r.summary.result.as_ref().expect("scored run");
                assert!((live.score - r.direct.score).abs() <= 0.101, "{}", r.case);
            }
            steady(runs);
        }
    }

    /// T-022-43: packets that arrive in groups of 2–4 (timestamps exact): the mic count at a
    /// sync lags by up to 40 ms of audio still in the driver.
    #[test]
    fn grouped_delivery_keeps_the_anchor() {
        steady(mic_path_runs(
            &MicRig {
                grouped: true,
                singers: IN_TOLERANCE,
                ..MicRig::default()
            },
            |_| false,
        ));
    }

    /// T-022-43: a device crystal 0.1% fast or slow against the QPC over a 4 min song: the
    /// median of 8 syncs and the re-anchor above 4 ms follow it without a restart. (Against
    /// the frames at their true time: the device rate error also shifts the measured pitch by
    /// 1.7 cents, which moves a semitone-off singer's score by ~1 against the direct `Scorer`.)
    #[test]
    fn crystal_drift_over_four_minutes_keeps_the_anchor() {
        for clock in [1.001, 0.999] {
            steady(mic_path_runs(
                &MicRig {
                    clock,
                    notes: 218,
                    singers: &[(0.0, 25.0)],
                    ..MicRig::default()
                },
                |_| false,
            ));
        }
    }

    /// T-022-39/43: syncs up to 45 ms stale (offset p95−p5 ≈ 40 ms, the real app under heavy
    /// load) keep one anchor per play stretch at `RESYNC_MS` = 40; at 20 the same run restarts
    /// 8 times and sets 18 syncs aside.
    #[test]
    fn noisy_syncs_keep_the_anchor_at_resync_40() {
        steady(mic_path_runs(
            &MicRig {
                stale_ms: 45.0,
                singers: IN_TOLERANCE,
                ..MicRig::default()
            },
            |_| false,
        ));
    }

    /// T-022-43 C: under load (1024-sample packets in groups of 2–4, syncs up to 45 ms stale,
    /// offset spread ~65 ms) some jumps get confirmed by a second outlier. The window restarts
    /// with both offsets, not just the last: worst Δ −0.3 (−0.7 with the last only), 3 restarts.
    #[test]
    fn a_confirmed_jump_restarts_with_both_offsets() {
        let rig = MicRig {
            stale_ms: 45.0,
            grouped: true,
            sizes: &[1024],
            singers: IN_TOLERANCE,
            ..MicRig::default()
        };
        for r in mic_path_runs(&rig, |_| false) {
            let live = r.summary.result.expect("scored run");
            assert!(r.summary.competitive, "{}", r.case);
            assert!(
                (live.score - r.direct.score).abs() <= 0.301,
                "{}: session {} vs {}",
                r.case,
                live.score,
                r.direct.score
            );
        }
    }

    /// Asserts each T-022-24 run is competitive and scores like the given `Scorer` result: total
    /// within 1 point, the same notes hit, no note moved more than `note_tolerance`.
    fn same_score(
        runs: impl IntoIterator<Item = (String, PerformanceSummary, ScoreResult)>,
        note_tolerance: f32,
    ) {
        for (case, sum, direct) in runs {
            assert!(sum.competitive, "{case}");
            let live = sum.result.expect("scored run");
            let worst_note = live
                .notes
                .iter()
                .zip(&direct.notes)
                .map(|(a, b)| (a.points - b.points).abs())
                .fold(0.0f32, f32::max);
            assert!(
                (live.score - direct.score).abs() <= 1.0,
                "{case}: session {live:?} vs {direct:?}"
            );
            assert_eq!(live.notes_hit, direct.notes_hit, "{case}");
            assert!(
                worst_note <= note_tolerance,
                "{case}: a note moved {worst_note}"
            );
        }
    }

    /// How the microphone delivers audio in a T-022-24 run.
    #[derive(Clone)]
    struct MicRig {
        /// Device rate (Hz): the analysis and the session run at it, as with `Capture`.
        rate: u32,
        /// Packet sizes in samples, cycled.
        sizes: &'static [usize],
        /// Packets arrive in groups of 2–4 (timestamps stay exact).
        grouped: bool,
        /// Device samples per nominal sample (1.001 = crystal 0.1% fast against the QPC).
        clock: f64,
        /// Notes in the song, one every 1.1 s.
        notes: u32,
        /// (cents off the key, ms late) of each singer.
        singers: &'static [(f64, f64)],
        /// Periodic syncs carry a video time up to this stale (ms, uniform).
        stale_ms: f64,
    }

    const ALL_SINGERS: &[(f64, f64)] = &[(0.0, 0.0), (100.0, 0.0), (0.0, 25.0), (0.0, 150.0)];
    /// The singers inside the scorer's sync tolerance. 150 ms late is outside it: there a few
    /// ms of anchor noise (stale syncs, audio in the driver) move the score by up to 0.5.
    const IN_TOLERANCE: &[(f64, f64)] = &[(0.0, 0.0), (100.0, 0.0), (0.0, 25.0)];

    impl Default for MicRig {
        fn default() -> Self {
            MicRig {
                rate: SR,
                sizes: &[480],
                grouped: false,
                clock: 1.0,
                notes: 24,
                singers: ALL_SINGERS,
                stale_ms: 15.0,
            }
        }
    }

    /// One singer's T-022-24 run.
    struct MicRun {
        case: String,
        summary: PerformanceSummary,
        /// The `Scorer` fed ideal frames in song time.
        direct: ScoreResult,
        /// The `Scorer` fed the frames that arrived, at their true song time.
        holed: ScoreResult,
        restarts: u32,
        set_aside: u32,
    }

    /// The T-022-24 runs, one per singer; `lost(k)` = the driver lost packet k.
    fn mic_path_runs(rig: &MicRig, lost: impl Fn(u64) -> bool) -> Vec<MicRun> {
        const OFFSET: i32 = 250;
        const LATENCY_MS: f64 = 120.0;
        const PLAY_AT: f64 = 0.7; // s on the wall clock
        // Video s. Note 9 ends at 11.85 = PAUSE_AT − latency, so what the mic hears after the
        // resume lands in the gap, and frames from before the resume (the analysis is behind)
        // would land on note 9's tail if they were not discarded.
        const PAUSE_AT: f64 = 11.97;
        const PAUSE_S: f64 = 2.0;
        const MELODY: [f32; 8] = [60.0, 62.0, 64.0, 65.0, 67.0, 65.0, 64.0, 62.0];
        let rate = rig.rate;
        let notes: Vec<Note> = (0..rig.notes)
            .map(|i| Note {
                start_ms: 1000 + i * 1100,
                dur_ms: 700,
                midi: MELODY[i as usize % 8],
                lyric: None,
            })
            .collect();
        let reference = MelodyReference {
            format_version: 1,
            notes: notes.clone(),
        };
        let song_end_s = (1000 + rig.notes * 1100) as f64 / 1000.0 + 0.6; // 1 s after the last note
        let video_end_s = song_end_s + OFFSET as f64 / 1000.0;
        // Video position and state at wall-clock time `w` (s).
        let video = |w: f64| {
            let v = w - PLAY_AT;
            if v < 0.0 {
                (0.0, false)
            } else if v < PAUSE_AT {
                (v, true)
            } else if v < PAUSE_AT + PAUSE_S {
                (PAUSE_AT, false)
            } else {
                (v - PAUSE_S, true)
            }
        };
        // The singer's pitch at song time `t_ms`: `cents` off the key, `late_ms` behind.
        let pitch = |t_ms: f64, cents: f64, late_ms: f64| {
            let t = t_ms - late_ms - 1000.0;
            let n = notes.get((t / 1100.0).floor().max(0.0) as usize)?;
            (t >= 0.0 && t - f64::from(n.start_ms - 1000) < f64::from(n.dur_ms))
                .then(|| 440.0 * 2f64.powf((n.midi as f64 + cents / 100.0 - 69.0) / 12.0))
        };
        let cfg = CaptureConfig::default();
        let win = window_len(rate) as u64;
        let half = (win / 2) as f64;
        let lag = 5 * audio_engine::hop_len(rate) as u64; // the analysis thread trails ~5 hops
        let wall_end = PLAY_AT + PAUSE_S + video_end_s;
        let device_hz = rate as f64 * rig.clock; // samples per real second

        // Packets: start sample, size, QPC timestamp (exact), arrival (end of its group).
        let mut packets: Vec<(usize, usize, f64, f64)> = Vec::new();
        let (mut start, mut seed) = (0usize, 0x9E37_79B9_u64);
        let total = (wall_end * device_hz) as usize;
        while start < total {
            let len = rig.sizes[packets.len() % rig.sizes.len()].min(total - start);
            packets.push((start, len, start as f64 / device_hz, 0.0));
            start += len;
        }
        let mut k = 0;
        while k < packets.len() {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let g = if rig.grouped {
                2 + (seed >> 40) as usize % 3
            } else {
                1
            };
            let last = (k + g).min(packets.len()) - 1;
            let arrival = (packets[last].0 + packets[last].1) as f64 / device_hz;
            for p in &mut packets[k..=last] {
                p.3 = arrival;
            }
            k = last + 1;
        }
        let delivered: Vec<_> = packets
            .iter()
            .enumerate()
            .filter(|(k, _)| !lost(*k as u64))
            .map(|(_, p)| *p)
            .collect();

        let mut runs = Vec::new();
        for &(cents, late_ms) in rig.singers {
            // Direct: ideal frames in song time, reference without offset.
            let ideal = sing((song_end_s * rate as f64) as usize, rate as f64, |i| {
                pitch(i as f64 * 1000.0 / rate as f64, cents, late_ms)
            });
            let mut scorer = Scorer::new(&reference, 0, Difficulty::Normal);
            for f in audio_engine::analyze_buffer(&ideal, rate, &cfg) {
                scorer.push(VoiceFrame {
                    t_ms: (f.sample_index as f64 + half) * 1000.0 / rate as f64,
                    f0_hz: f.f0_hz,
                    confidence: f.confidence,
                    voiced: f.voiced,
                });
            }
            let direct = scorer.finish();

            // The room: what reaches the mic at device sample n, sung LATENCY_MS earlier;
            // during the pause the singer hums off key.
            let room = sing(total, device_hz, |n| {
                let w = n as f64 / device_hz - LATENCY_MS / 1000.0;
                match video(w) {
                    (v, true) => pitch(v * 1000.0 - OFFSET as f64, cents, late_ms),
                    (_, false) if w > PLAY_AT => Some(200.0), // below the melody (C4–G4)
                    _ => None,
                }
            });
            let (frames, counts) = audio_engine::analyze_packets(
                delivered
                    .iter()
                    .map(|&(s, len, t, _)| (t, &room[s..s + len])),
                rate,
                &cfg,
            );
            // Real time of capture index `c`: from the packet it falls in (or follows).
            let first: Vec<u64> = counts
                .iter()
                .zip(&delivered)
                .map(|(&(captured, _), p)| captured - p.1 as u64)
                .collect();
            let real_at = |c: f64| {
                let j = first.partition_point(|&f| f as f64 <= c).max(1) - 1;
                delivered[j].2 + (c - first[j] as f64) / device_hz
            };
            let mut holed = Scorer::new(&reference, 0, Difficulty::Normal);
            for f in &frames {
                if let (v, true) =
                    video(real_at(f.sample_index as f64 + half) - LATENCY_MS / 1000.0)
                {
                    holed.push(VoiceFrame {
                        t_ms: v * 1000.0 - OFFSET as f64,
                        f0_hz: f.f0_hz,
                        confidence: f.confidence,
                        voiced: f.voiced,
                    });
                }
            }
            let holed = holed.finish();

            // The syncs every 250 ms: the mic count is what has arrived by then; periodic
            // syncs carry a stale video time (0–15 ms), play/pause events are exact.
            let mut syncs = Vec::new();
            let (mut was_playing, mut seed) = (false, 0xA11CE_u64);
            for k in 0..((wall_end - PLAY_AT) / 0.25) as u32 {
                let w = PLAY_AT + k as f64 * 0.25;
                let j = delivered.partition_point(|p| p.3 <= w);
                let (now, dropped, real) = match j {
                    0 => (0, 0, 0.0),
                    j => (counts[j - 1].0, counts[j - 1].1, {
                        let p = delivered[j - 1];
                        (p.0 + p.1) as f64 / device_hz
                    }),
                };
                let playing = video(w).1;
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                let stale = if playing == was_playing {
                    (seed >> 40) as f64 / (1u64 << 24) as f64 * rig.stale_ms / 1000.0
                } else {
                    0.0
                };
                let pos = video(if playing { w - stale } else { w }).0;
                // How far the sync's video time is ahead of the video at sample `now`.
                let error = (playing && video(real).1).then(|| (pos - video(real).0) * 1000.0);
                syncs.push((pos, playing, now, dropped, error));
                was_playing = playing;
            }
            // The latency calibration runs through the same anchor: it measures LATENCY_MS
            // plus the typical sync error (stale video times, audio still in the driver).
            let mut errors: Vec<f64> = syncs.iter().filter_map(|s| s.4).collect();
            let calibrated_ms = LATENCY_MS + pct(&mut errors, 0.5);

            let mut s = Session::new(&PerformanceConfig {
                reference: Some((reference.clone(), OFFSET)),
                competitive: true,
                difficulty: Difficulty::Normal,
                latency_offset_ms: calibrated_ms,
                device_id: None,
                capture: cfg,
                leak_check: false,
                latency_probe: None,
                reference_capture: false,
                lyrics: false,
            });
            s.set_sample_rate(rate);
            s.anchor_log = Some(AnchorLog::default());
            let mut next = 0;
            for (pos, playing, now, dropped, _) in syncs {
                s.dropped = dropped;
                while next < frames.len() && frames[next].sample_index + win + lag <= now {
                    s.on_frame(&frames[next]);
                    next += 1;
                }
                s.sync(pos.max(0.0), playing, false, now);
            }
            for f in &frames[next..] {
                s.on_frame(f);
            }
            let (end, dropped) = counts[counts.len() - 1];
            s.dropped = dropped;
            let (restarts, set_aside) = s
                .anchor_log
                .as_ref()
                .map_or((0, 0), |l| (l.restarts, l.set_aside));
            let summary = s.summary(end);
            let live = summary.result.as_ref().expect("scored run");
            eprintln!(
                "{cents:>5} c, {late_ms:>3} ms late: session {:.1} ({}/{}, missing {:.1}%), direct {:.1} ({}/{}), holed {:.1}, restarts {restarts}, set aside {set_aside}, calibrated {calibrated_ms:.1} ms",
                live.score,
                live.notes_hit,
                live.notes_total,
                summary.capture.missing_ratio * 100.0,
                direct.score,
                direct.notes_hit,
                direct.notes_total,
                holed.score
            );
            runs.push(MicRun {
                case: format!("{cents} c, {late_ms} ms late"),
                summary,
                direct,
                holed,
                restarts,
                set_aside,
            });
        }
        runs
    }
}
