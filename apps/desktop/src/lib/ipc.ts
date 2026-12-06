// IPC contract between the React UI and the Rust core.
// OWNER: Agent 0 (coordinator). Changes go through docs/architecture/contracts.md (Law 07).
// Every function maps 1:1 to a #[tauri::command] with the snake_case name.
import { Channel, convertFileSrc, invoke } from "@tauri-apps/api/core";
import { emitTo, listen, type UnlistenFn } from "@tauri-apps/api/event";

/** Error shape returned by every command. `message` is user-facing pt-BR. */
export interface AppError {
  code: string;
  message: string;
}

// ---------- Settings (SPEC-001) ----------
export type Difficulty = "easy" | "normal" | "hard";
export interface AppSettings {
  libraryFolder: string | null;
  recursiveScan: boolean;
  inputDeviceId: string | null;
  noiseFloorDbfs: number | null; // null = not calibrated
  latencyOffsetMs: number; // mic input + video output latency
  difficulty: Difficulty;
  videoVolume: number; // 0..1
  reducedMotion: "system" | "on" | "off";
  feedbackOverlay: "full" | "compact" | "hidden";
  autoCheckUpdates: boolean;
  /** Larger root scale for TVs (A11Y-03). Default false. */
  tvMode: boolean;
  /** The first-run "check for updates?" consent card was answered. Default false. */
  updateConsentAsked: boolean;
  /** Last leak check (SPEC-004 R9 / T-004-06). Competitive play requires a passed check for the current device at <= this volume. Read-only via updateSettings. */
  leakCheck: LeakCheck | null;
  /** Installed third-party separation model (SPEC-012). Read-only via updateSettings. */
  separationModel?: InstalledSeparationModel | null;
  /** yt-dlp + ffmpeg installed by the app (SPEC-015). Read-only via updateSettings. */
  youtubeTools?: InstalledTools | null;
  /** Lyrics scoring (SPEC-018). Default "off". Only takes effect with active lyrics + speech model installed. */
  lyricsScoring?: LyricsMode;
  /** Consent to look lyrics up on LRCLIB (ADR-0007): only title/artist/duration leave the PC. Default false. */
  lyricsOnline?: boolean;
  /** Installed speech recognition model (SPEC-019). Read-only via updateSettings. */
  speechModel?: InstalledSpeechModel | null;
}
export interface LeakCheck {
  deviceId: string | null;
  videoVolume: number;
  passed: boolean;
  atMs: number;
}
export const getSettings = () => invoke<AppSettings>("get_settings");
export const updateSettings = (patch: Partial<AppSettings>) =>
  invoke<AppSettings>("update_settings", { patch });

// ---------- Library (SPEC-002) ----------
export type Playable = "unknown" | "yes" | "no";
export type ReferenceStatus = "none" | "processing" | "experimental" | "validated" | "invalid";
export interface Song {
  id: string;
  path: string;
  fileName: string;
  title: string;
  artist: string | null;
  extension: string;
  sizeBytes: number;
  durationMs: number | null;
  playable: Playable;
  available: boolean;
  referenceStatus: ReferenceStatus;
  /** Normalized YouTube watch URL when the song came from a link (SPEC-015). */
  sourceUrl?: string | null;
  /** Official clip whose voice gave the reference of a karaoke video (SPEC-016 R4). */
  referenceSourceUrl?: string | null;
  /** Video time (ms) where the guide vocal's first sample plays; null/absent = no guide vocal (SPEC-020). */
  guideOffsetMs?: number | null;
}
export interface ScanSummary {
  found: number;
  added: number;
  updated: number;
  removed: number;
  skipped: number; // unsupported extension or unreadable
  durationMs: number;
}
export interface LibraryChange {
  added: string[];
  updated: string[];
  removed: string[];
}
/** Persists the folder, scans it, allows each indexed video (never the folder) in the asset-protocol scope and starts the watcher. */
export const setLibraryFolder = (path: string, recursive: boolean) =>
  invoke<ScanSummary>("set_library_folder", { path, recursive });
export const rescanLibrary = () => invoke<ScanSummary>("rescan_library");
export const listSongs = () => invoke<Song[]>("list_songs");
export const updateSong = (
  id: string,
  patch: { title?: string; artist?: string | null; durationMs?: number; playable?: Playable },
) => invoke<Song>("update_song", { id, patch });
export const onLibraryChanged = (cb: (c: LibraryChange) => void): Promise<UnlistenFn> =>
  listen<LibraryChange>("library://changed", (e) => cb(e.payload));
/** URL for <video src>. Works only for files inside the library folder. */
export const videoSrc = (song: Song) => convertFileSrc(song.path);

// ---------- Microphone (SPEC-004) ----------
export interface InputDevice {
  id: string;
  name: string;
  isDefault: boolean;
  sampleRate: number;
  channels: number;
}
export interface MicFrame {
  rmsDbfs: number;
  f0Hz: number | null;
  confidence: number;
  voiced: boolean;
  clipped: boolean;
}
// "noisy" goes away with the T-022-45 Mic screen (contracts §2.1); the backend stops sending it first.
export type CalibrationIssue = "noisy" | "clipping" | "tooQuiet";
export interface NoiseCalibration {
  noiseFloorDbfs: number;
  clippedRatio: number;
  issues: CalibrationIssue[]; // empty = ok
}
export const listInputDevices = () => invoke<InputDevice[]>("list_input_devices");
/** Live meter for the mic setup screen (~30 Hz). Stop before starting a performance. */
export const startMicMonitor = (deviceId: string | null, onFrame: (f: MicFrame) => void) => {
  const ch = new Channel<MicFrame>();
  ch.onmessage = onFrame;
  return invoke<void>("start_mic_monitor", { deviceId, onFrame: ch });
};
export const stopMicMonitor = () => invoke<void>("stop_mic_monitor");
/** Device lost/failed during the monitor or a performance (Law 13). The stream is already stopped. */
export const onAudioError = (cb: (e: AppError) => void): Promise<UnlistenFn> =>
  listen<AppError>("audio://error", (e) => cb(e.payload));
/** Records `seconds` of room noise (user silent). Saves noiseFloorDbfs in settings. */
export const calibrateNoise = (deviceId: string | null, seconds: number) =>
  invoke<NoiseCalibration>("calibrate_noise", { deviceId, seconds });
/** SPEC-022 T-022-45: records `seconds` (3–10) of the user singing and compares it with the saved noise floor; saves nothing. "tooQuiet" = the voice is less than 18 dB above the noise. Errors: invalid_input, audio_device. Not available to the TV window. */
export const checkVoice = (deviceId: string | null, seconds: number) =>
  invoke<CalibrationIssue[]>("check_voice", { deviceId, seconds });

// ---------- Melody reference (SPEC-005) ----------
export interface RefNote {
  startMs: number;
  durMs: number;
  midi: number;
  lyric: string | null;
}
export interface MelodyReference {
  id: number;
  songId: string;
  source: "midi" | "json" | "manual" | "extracted" | "ultrastar";
  status: Exclude<ReferenceStatus, "none">;
  revision: number;
  offsetMs: number;
  notes: RefNote[];
  /** Extracted references only (SPEC-012 R3): voice level in dB measured when generated. */
  voiceLevelDb?: number;
  /** pt-BR, only on importReference results (e.g. UltraStar duet). Show as a toast. */
  notice?: string | null;
}
export interface MidiTrackInfo {
  index: number;
  name: string | null;
  noteCount: number;
}
export const getReference = (songId: string) =>
  invoke<MelodyReference | null>("get_reference", { songId });
export const listMidiTracks = (filePath: string) =>
  invoke<MidiTrackInfo[]>("list_midi_tracks", { filePath });
/** Imports .mid/.midi/.json/.txt (UltraStar). Result status is always "experimental" until validated by the user. */
export const importReference = (songId: string, filePath: string, midiTrack: number | null) =>
  invoke<MelodyReference>("import_reference", { songId, filePath, midiTrack });
export const setReferenceOffset = (referenceId: number, offsetMs: number) =>
  invoke<MelodyReference>("set_reference_offset", { referenceId, offsetMs });
/** SPEC-022 T-022-30: replaces the notes after a manual edit (e.g. a deleted stretch). Same rules as setReferenceOffset:
 * revision + 1, status back to "experimental"; offsetMs/source/voiceLevelDb unchanged; never touches lyrics or the guide vocal.
 * Notes in reference time (before offsetMs), sorted by startMs; validated like the JSON import, at least 3 notes.
 * Errors: not_found, invalid_reference. Not available to the TV window. */
export const setReferenceNotes = (referenceId: number, notes: RefNote[]) =>
  invoke<MelodyReference>("set_reference_notes", { referenceId, notes });
/** User confirmed alignment by ear/eye. Only validated references allow competitive scores. */
export const setReferenceStatus = (referenceId: number, status: "experimental" | "validated" | "invalid") =>
  invoke<MelodyReference>("set_reference_status", { referenceId, status });

// ---------- Live performance (SPEC-006, sync: docs/architecture/overview.md) ----------
export type FeedbackLabel = "excellent" | "veryGood" | "good" | "needsWork" | "notDetected";
export interface LiveFeedback {
  tMs: number;
  targetMidi: number;
  sungMidi: number | null;
  centsError: number | null;
  label: FeedbackLabel;
  runningScore: number;
}
export interface LiveTick {
  mic: MicFrame;
  feedback: LiveFeedback | null; // null outside notes (instrumental) or without reference
}
export interface StartPerformance {
  songId: string;
  roundId: number | null;
  participantId: number | null;
  /** true = leak check run: user stays silent, nothing is persisted, outcome.leak is set and settings.leakCheck is saved. */
  leakCheck?: boolean;
  /** Latency probe (T-004-07): click times in VIDEO time (ms) of the click track the UI plays. Exclusive with leakCheck. */
  latencyProbe?: number[];
  /** Sung reference capture (ADR-0004 A): someone sings the melody; only the detected NOTES are saved (never audio). Exclusive with leakCheck/latencyProbe. */
  referenceCapture?: boolean;
}
export interface PerformanceStarted {
  competitive: boolean; // false when no validated reference
  reason: string | null; // pt-BR, why not competitive
  /** Lyrics mode actually in effect for this run (SPEC-018 R5): "off" when the setting is off or lyrics/model are missing. */
  lyricsMode?: LyricsMode;
  lyricsReason?: string | null; // pt-BR, why lyrics scoring is off for this run although enabled in settings
}
export interface ScoreResult {
  score: number;
  pitch: number;
  rhythm: number;
  sustain: number;
  coverage: number;
  notesTotal: number;
  notesHit: number;
  algorithmVersion: number;
  /** Lyrics scoring (SPEC-018). Absent/null = pitch only. When set, `score` is the FINAL score of the mode and `lyrics.pitchScore` the pitch-only one. */
  lyrics?: LyricsResult | null;
}
/** Without a reference: informative only, never ranked (SPEC-006 item 9). */
export interface ExploratoryMetrics {
  voicedRatio: number; // 0..1
  pitchStability: number; // 0..1
}
export interface PerformanceOutcome {
  performanceId: number | null; // null when nothing was persisted (no reference)
  competitive: boolean;
  /** pt-BR: why a run that started competitive ended as training (seek, microphone audio dropouts > 5%). */
  reason?: string | null;
  result: ScoreResult | null; // null when there was no reference
  exploratory: ExploratoryMetrics | null; // set when result is null
  leak?: { passed: boolean; guideScore: number; reason: string | null } | null; // only on leak check runs
  latency?: LatencyVerdict | null; // only on latency probe runs; if passed, settings.latencyOffsetMs was updated
  capturedReference?: MelodyReference | null; // only on reference capture runs: the new active reference (experimental, source manual); null if too few notes (see reason)
  personalBest: number | null;
  songRecord: number | null;
  /** pt-BR: lyrics scoring was on but the analysis failed/was cancelled; the run was saved as pitch only. */
  lyricsReason?: string | null;
}
export interface LatencyVerdict {
  offsetMs: number;
  jitterMs: number;
  detected: number;
  expected: number;
  passed: boolean;
  reason: string | null; // pt-BR
}
export const startPerformance = (args: StartPerformance, onTick: (t: LiveTick) => void) => {
  const ch = new Channel<LiveTick>();
  ch.onmessage = onTick;
  return invoke<PerformanceStarted>("start_performance", { args, onTick: ch });
};
/** Call on play/pause/seeking/seeked and every ~250ms with video.currentTime (mediaTime).
 * `guide`: the guide vocal is audible (volume > 0). The first `true` makes the run training and skips the lyrics analysis (SPEC-020 R8). */
export const syncPerformance = (videoTimeS: number, playing: boolean, seeked: boolean, guide = false) =>
  invoke<void>("sync_performance", { videoTimeS, playing, seeked, guide });
/** With lyrics scoring on, the end-of-song analysis reports 0..1 progress (SPEC-018 R6); it can take several seconds. */
export const finishPerformance = (onLyricsProgress?: (fraction: number) => void) => {
  const ch = new Channel<number>();
  ch.onmessage = (f) => onLyricsProgress?.(f);
  return invoke<PerformanceOutcome>("finish_performance", { onLyricsProgress: ch });
};
export const abortPerformance = () => invoke<void>("abort_performance");

// ---------- Participants, sessions, rankings (SPEC-007, SPEC-008) ----------
export type GameMode = "solo" | "party" | "duel" | "challenge";
export interface Participant {
  id: number;
  name: string;
}
export interface Round {
  id: number;
  position: number;
  songId: string;
  participantId: number | null;
  status: "pending" | "completed" | "skipped";
  score: number | null;
}
export interface Standing {
  participantId: number;
  total: number;
  average: number;
  rounds: number;
  eligible: boolean;
  rank: number;
}
export interface GameSession {
  id: number;
  mode: GameMode | "queue"; // "queue" sessions are created by getQueue only (SPEC-016)
  name: string | null;
  status: "active" | "completed" | "abandoned";
  config: { minRounds?: number; targetScore?: number; difficulty: Difficulty; seed: number };
  startedMs: number;
  completedMs: number | null;
  rounds: Round[];
  standings: Standing[];
  /** Duel only, when both rounds are completed (game::duel_outcome). Incompatible = different CompatKey (SPEC-008). */
  duel?: DuelResult | null;
  /** Queue sessions only: night scoreboard (SPEC-016 R6). Round.score there = latest scored run, competitive or not. */
  scoreboard?: NightScore[] | null;
}
export type DuelResult =
  | { kind: "result"; winner: number | null; margin: number } // winner = participantId; null = draw
  | { kind: "incompatible"; message: string };
export interface CreateSession {
  mode: GameMode;
  name: string | null;
  participantIds: number[];
  songIds: string[];
  order: "manual" | "shuffle";
  minRounds?: number;
  targetScore?: number;
}
export interface LeaderboardRow {
  rank: number;
  participantName: string;
  score: number;
  createdMs: number;
  performanceId: number;
}
export const listParticipants = () => invoke<Participant[]>("list_participants");
export const createParticipant = (name: string) => invoke<Participant>("create_participant", { name });
export const createSession = (args: CreateSession) => invoke<GameSession>("create_session", { args });
export const getSession = (id: number) => invoke<GameSession>("get_session", { id });
/** History and "em andamento": every session except a `queue` session with no rounds yet (an empty night). */
export const listSessions = () => invoke<GameSession[]>("list_sessions");
export const setRoundStatus = (roundId: number, status: "pending" | "skipped") =>
  invoke<GameSession>("set_round_status", { roundId, status });
export const completeSession = (id: number) => invoke<GameSession>("complete_session", { id });
/** Ranking for the song's current active reference revision + current algorithm + difficulty + lyrics mode (lyrics modes also: active lyrics revision + LYRICS_ALGORITHM_VERSION). */
export const getLeaderboard = (songId: string, difficulty: Difficulty, lyricsMode: LyricsMode = "off") =>
  invoke<LeaderboardRow[]>("get_leaderboard", { songId, difficulty, lyricsMode });

/** Performance history incl. older algorithm/reference versions (SPEC-007 R6). Newest first. */
export interface PerformanceRow {
  performanceId: number;
  songId: string;
  songTitle: string;
  participantName: string | null; // null = Anônimo
  score: number;
  competitive: boolean;
  algorithmVersion: number;
  referenceRevision: number;
  difficulty: Difficulty;
  lyricsMode?: LyricsMode; // absent = "off"
  createdMs: number;
  /** Same CompatKey as the song's current one (active reference + revision + ALGORITHM_VERSION), for this row's difficulty. false = "versão anterior". */
  isCurrentKey: boolean;
}
export interface ListPerformances {
  songId?: string;
  participantId?: number;
  limit: number; // 1..500
}
export const listPerformances = (args: ListPerformances) =>
  invoke<PerformanceRow[]>("list_performances", { args });

// ---------- Automatic reference & alignment (SPEC-012, ADR-0004 B) ----------
export interface KnownSeparationModel {
  id: string; // sha256
  name: string;
  fileName: string;
  sizeBytes: number;
  pageUrl: string; // project page (credits/terms) the user reads BEFORE downloading
  sourceUrl: string; // direct file download link; the app itself never downloads models
  license: string; // short pt-BR summary
}
export interface InstalledSeparationModel {
  id: string;
  name: string;
  acceptedMs: number;
}
export const listKnownSeparationModels = () =>
  invoke<KnownSeparationModel[]>("list_known_separation_models");
/** Checks SHA-256 against the known list (unknown files are refused), copies into app data, saves settings.separationModel. Requires acceptTerms = true. */
export const installSeparationModel = (filePath: string, acceptTerms: boolean) =>
  invoke<InstalledSeparationModel>("install_separation_model", { filePath, acceptTerms });
export const removeSeparationModel = () => invoke<void>("remove_separation_model");

/** Mono 44.1 kHz audio of the song's video, decoded in the WebView. Returns a token valid until the next upload. Never written to disk. */
export const uploadSongAudio = (songId: string, mono44k: Float32Array) =>
  invoke<string>("upload_song_audio", new Uint8Array(mono44k.buffer, mono44k.byteOffset, mono44k.byteLength), {
    headers: { "song-id": songId },
  });

export type AutoReferenceStage = "separating" | "transcribing" | "saving";
export interface AutoReferenceProgress {
  stage: AutoReferenceStage;
  fraction: number; // 0..1 within the stage
}
export interface AutoReferenceOutcome {
  reference: MelodyReference | null; // new active reference (extracted, experimental); null = nothing saved
  reason: string | null; // pt-BR (e.g. no voice in the video)
  voiceLevelDb: number;
  elapsedMs: number;
}
export const generateReference = (songId: string, audioToken: string, onProgress: (p: AutoReferenceProgress) => void) => {
  const ch = new Channel<AutoReferenceProgress>();
  ch.onmessage = onProgress;
  return invoke<AutoReferenceOutcome>("generate_reference", { songId, audioToken, onProgress: ch });
};
/** Cancels the running analysis job: generateReference, generateLyrics or prepareGuideVocal (one shared slot). */
export const cancelGenerateReference = () => invoke<void>("cancel_generate_reference");

export interface AlignProposal {
  offsetMs: number; // proposed NEW offset for the reference (already includes the current one)
  confidence: number; // 0..1
}
/** Proposes an offset; nothing is saved (the UI calls setReferenceOffset if the user accepts). */
export const autoAlignReference = (referenceId: number, audioToken: string) =>
  invoke<AlignProposal>("auto_align_reference", { referenceId, audioToken });

// Updates (SPEC-009) use @tauri-apps/plugin-updater directly; no custom commands.

// ---------- YouTube tools and songs from links (SPEC-015, ADR-0005) ----------
export type ToolName = "ytDlp" | "ffmpeg";
export interface KnownTool {
  name: ToolName;
  version: string;
  sizeBytes: number;
  sourceUrl: string; // official download page shown before the user accepts
  license: string; // short pt-BR summary
}
export interface InstalledTools {
  ytDlpVersion: string;
  ffmpegVersion: string;
  acceptedMs: number;
  /** SHA-256 of the yt-dlp binary in use: the pinned one, or the one `yt-dlp -U` installed (Law 09 traceability). */
  ytDlpSha256?: string | null;
}
export interface ToolsStatus {
  known: KnownTool[];
  installed: InstalledTools | null;
}
export interface ToolsProgress {
  tool: ToolName;
  fraction: number; // 0..1 of that tool's download
}
export const getToolsStatus = () => invoke<ToolsStatus>("get_tools_status");
/** Downloads yt-dlp and ffmpeg from the official sources, checks the pinned SHA-256, saves settings.youtubeTools. Requires acceptTerms = true. */
export const installTools = (acceptTerms: boolean, onProgress: (p: ToolsProgress) => void) => {
  const ch = new Channel<ToolsProgress>();
  ch.onmessage = onProgress;
  return invoke<ToolsStatus>("install_tools", { acceptTerms, onProgress: ch });
};
/** Runs yt-dlp's own verified self-update (YouTube changes often break older versions). */
export const updateYtDlp = () => invoke<ToolsStatus>("update_yt_dlp");
export const removeTools = () => invoke<void>("remove_tools");

export interface YoutubeResult {
  videoId: string;
  url: string; // normalized watch URL
  title: string;
  channel: string | null;
  durationS: number | null;
  /** Title says karaoke/playback/instrumental: the UI asks for the official clip right away (SPEC-016 R4). */
  looksKaraoke: boolean;
}
export const searchYoutube = (query: string) => invoke<YoutubeResult[]>("search_youtube", { query });

// ---------- Preparation jobs (SPEC-016) ----------
export type JobStatus = "waiting" | "downloading" | "needsOriginal" | "preparing" | "ready" | "noReference" | "failed";
export type JobStage = "download" | "decode" | "separate" | "transcribe" | "lyrics" | "align" | "remux";
export interface SongJob {
  id: number;
  sourceUrl: string;
  originalUrl: string | null;
  title: string;
  status: JobStatus;
  stage: JobStage | null;
  fraction: number; // 0..1 within the stage
  songId: string | null; // set once the file is in the library
  message: string | null; // pt-BR: why there is no reference / why it failed
}
/** Saves a YouTube link in the library (no queue): creates the job, or returns the existing one for that video.
 *  `title` (from a search result) is shown until the download brings the real metadata; display only, never a file name or argument. */
export const addYoutubeSong = (url: string, originalUrl: string | null, title: string | null = null) =>
  invoke<SongJob>("add_youtube_song", { url, originalUrl, title });
export const listSongJobs = () => invoke<SongJob[]>("list_song_jobs");
/** Candidates for the official clip of a karaoke video, searched by the job's title. */
export const suggestOriginalClips = (jobId: number) => invoke<YoutubeResult[]>("suggest_original_clips", { jobId });
/** Picks (or replaces) the official clip of a karaoke job; the job is prepared again. */
export const chooseOriginalClip = (jobId: number, url: string) => invoke<SongJob>("choose_original_clip", { jobId, url });
export const retrySongJob = (jobId: number) => invoke<SongJob>("retry_song_job", { jobId });
/** Jobs or queue changed (payload-less: refetch). */
export const onQueueChanged = (cb: () => void): Promise<UnlistenFn> => listen("queue://changed", () => cb());

// ---------- Karaoke queue and night scoreboard (SPEC-016) ----------
export type QueueItemStatus = "queued" | "playing" | "done" | "skipped";
export interface QueueItem {
  id: number;
  position: number;
  singerName: string;
  participantId: number | null;
  songId: string | null;
  title: string;
  status: QueueItemStatus;
  job: SongJob | null; // YouTube item still being prepared (or failed)
  /** The song file exists and can be played now (with or without a reference). */
  playable: boolean;
  referenceStatus: ReferenceStatus;
  roundId: number | null;
  score: number | null; // latest scored run of this item (any reference status)
}
export interface NightScore {
  rank: number;
  participantId: number;
  name: string;
  best: number;
  runs: number;
}
export interface QueueState {
  sessionId: number;
  items: QueueItem[];
  /** Best scored run per person in this session, competitive or not (SPEC-016 R6). */
  scoreboard: NightScore[];
}
export interface AddToQueue {
  singer: string;
  songId?: string; // a library song
  url?: string; // a YouTube link (creates or reuses the job)
  title?: string; // shown until the download gives the real one (e.g. the search result's title)
  originalUrl?: string | null; // official clip, for a karaoke video
}
export interface QueueStart {
  sessionId: number;
  roundId: number;
  songId: string;
  participantId: number;
}
/** The active queue session (created on first use). */
export const getQueue = () => invoke<QueueState>("get_queue");
export const addToQueue = (args: AddToQueue) => invoke<QueueState>("add_to_queue", { args });
export const removeQueueItem = (id: number) => invoke<QueueState>("remove_queue_item", { id });
export const moveQueueItem = (id: number, toPosition: number) => invoke<QueueState>("move_queue_item", { id, toPosition });
export const skipQueueItem = (id: number) => invoke<QueueState>("skip_queue_item", { id });
/** Creates the round + participant; the UI then opens the Player with them (startPerformance). */
export const startQueueItem = (id: number) => invoke<QueueStart>("start_queue_item", { id });
/** Completes the session (scoreboard kept in history) and starts an empty one on the next getQueue. */
export const endQueue = () => invoke<void>("end_queue");

// ---------- Phone access over the local network (SPEC-017, ADR-0006) ----------
export interface LanInfo {
  url: string; // http://<lan-ip>:<port>/?t=<token>
  qrSvg: string; // SVG markup of the QR for `url`
  port: number;
}
/** Off by default; the token changes on every start and on regenerate (phones must scan again). */
export const getLanStatus = () => invoke<LanInfo | null>("get_lan_status");
export const startLanServer = () => invoke<LanInfo>("start_lan_server");
export const stopLanServer = () => invoke<void>("stop_lan_server");
export const regenerateLanCode = () => invoke<LanInfo>("regenerate_lan_code");

// ---------- Lyrics scoring (SPEC-018, SPEC-019, ADR-0007) ----------
/** "gate": each note's points × the share of right words in its line. "combined": 0.7 × pitch score + 0.3 × lyrics %. */
export type LyricsMode = "off" | "gate" | "combined";
export type LyricsSource = "lrclib" | "auto" | "ultrastar" | "captions" | "manual";
/** Song time (offset already applied). */
export interface LyricLine {
  startMs: number;
  endMs: number;
  text: string;
}
export interface SongLyrics {
  id: number;
  songId: string;
  source: LyricsSource;
  language: string | null; // "pt", "en", ...
  lines: LyricLine[];
  status: "experimental" | "validated";
  revision: number;
  active: boolean;
  offsetConfidence: number | null; // lrclib/captions: 0..1 fit of the timing to the video
  sourceRef: string | null; // display only
  createdMs: number;
}
/** All lyrics versions of the song, active first, then newest. */
export const getLyrics = (songId: string) => invoke<SongLyrics[]>("get_lyrics", { songId });
/** LRCLIB lookup by title/artist (editable) + the song's duration; synced lyrics fitted to the video become the active version (experimental). Requires settings.lyricsOnline. null = not found. */
export const findLyrics = (songId: string, title: string, artist: string | null) =>
  invoke<SongLyrics | null>("find_lyrics", { songId, title, artist });
/** YouTube songs only: the video's subtitles (pt/en, manual or automatic) via yt-dlp. null = none. */
export const fetchCaptions = (songId: string) => invoke<SongLyrics | null>("fetch_captions", { songId });
/** Pasted/edited text, one lyric line per text line. Timing transferred from the current timed lyrics, else spread over the reference phrases. Becomes active. */
export const saveLyrics = (songId: string, text: string, language: string | null) =>
  invoke<SongLyrics>("save_lyrics", { songId, text, language });
/** Shifts every line by deltaMs (new revision). */
export const shiftLyrics = (lyricsId: number, deltaMs: number) => invoke<SongLyrics>("shift_lyrics", { lyricsId, deltaMs });
export const setActiveLyrics = (lyricsId: number) => invoke<SongLyrics>("set_active_lyrics", { lyricsId });
/** Marks the lyrics as checked by the user: lyrics-mode runs only rank with validated lyrics. */
export const validateLyrics = (lyricsId: number) => invoke<SongLyrics>("validate_lyrics", { lyricsId });
export type AutoLyricsStage = "separating" | "recognizing" | "saving";
export interface AutoLyricsProgress {
  stage: AutoLyricsStage;
  fraction: number;
}
/** Lyrics recognized from the song's own voice (separation + speech model), from an uploadSongAudio token. Becomes active only if no other source exists. */
export const generateLyrics = (songId: string, audioToken: string, onProgress: (p: AutoLyricsProgress) => void) => {
  const ch = new Channel<AutoLyricsProgress>();
  ch.onmessage = onProgress;
  return invoke<SongLyrics | null>("generate_lyrics", { songId, audioToken, onProgress: ch });
};

export interface LyricsLineResult {
  startMs: number;
  endMs: number;
  expected: string;
  recognized: string;
  wordsTotal: number;
  wordsHit: number;
  missed: string[]; // expected words not sung (normalized)
  /** Recognized words that matched nothing in this line; net of the line's misses, those beyond half its words cancel hits (QA v0.3.0 #3, re-QA N2). Absent = 0. */
  extraWords?: number;
  voiced: boolean; // the singer was singing during the line (else the line scores 0)
}
export interface LyricsResult {
  mode: Exclude<LyricsMode, "off">;
  ratio: number; // 0..1 words hit / words total
  wordsTotal: number;
  wordsHit: number;
  pitchScore: number; // the pitch-only score of the same run
  lines: LyricsLineResult[];
  lyricsId: number;
  lyricsRevision: number;
  lyricsAlgorithmVersion: number;
  speechModelId: string;
}

// Speech recognition model (SPEC-019): downloaded by the app with consent, SHA-256 pinned.
export interface KnownSpeechModel {
  id: string;
  name: string;
  sizeBytes: number;
  license: string; // pt-BR summary
  pageUrl: string;
  languages: string[];
}
export interface InstalledSpeechModel {
  id: string;
  name: string;
  acceptedMs: number;
}
export interface SpeechModelStatus {
  known: KnownSpeechModel[];
  installed: InstalledSpeechModel | null;
}
export const getSpeechModelStatus = () => invoke<SpeechModelStatus>("get_speech_model_status");
export const installSpeechModel = (acceptTerms: boolean, onProgress: (fraction: number) => void) => {
  const ch = new Channel<number>();
  ch.onmessage = onProgress;
  return invoke<InstalledSpeechModel>("install_speech_model", { acceptTerms, onProgress: ch });
};
export const removeSpeechModel = () => invoke<void>("remove_speech_model");
/** A song's lyrics changed (job, lookup, edit). Payload: songId. */
export const onLyricsChanged = (cb: (songId: string) => void): Promise<UnlistenFn> =>
  listen<string>("lyrics://changed", (e) => cb(e.payload));

// ---------- Guide vocal (SPEC-020, ADR-0008) ----------
// The separated song voice, kept as app_data/guides/<songId>.m4a (never microphone audio).
// Errors: not_found (no guide / unknown song), busy (another generation running or a lyrics run singing),
// tools_not_installed (ffmpeg missing: offer the YouTube tools install), video_unavailable (YouTube video gone),
// clip_mismatch (karaoke + clip: the clip does not align with the karaoke; nothing saved),
// no_voice (nothing to keep), audio_token_invalid, cancelled, analysis_failed.
export interface GuideVocalProgress {
  stage: "download" | "decode" | "separate" | "encode";
  fraction: number; // 0..1 within the stage
}
/** AAC (.m4a) bytes, to play from a Blob URL in a hidden <audio> synced to the video. */
export const getGuideVocal = (songId: string) => invoke<ArrayBuffer>("get_guide_vocal", { songId });
/** Library songs: `audioToken` from uploadSongAudio. YouTube songs: null (the app downloads the source again). Returns the updated song.
 * Same job slot as generateReference/generateLyrics: cancel with cancelGenerateReference (rejects with `cancelled`). */
export const prepareGuideVocal = (songId: string, audioToken: string | null, onProgress: (p: GuideVocalProgress) => void) => {
  const ch = new Channel<GuideVocalProgress>();
  ch.onmessage = onProgress;
  return invoke<Song>("prepare_guide_vocal", { songId, audioToken, onProgress: ch });
};
export const deleteGuideVocal = (songId: string) => invoke<void>("delete_guide_vocal", { songId });
export interface GuideVocalUsage {
  count: number;
  bytes: number;
}
export const getGuideVocalUsage = () => invoke<GuideVocalUsage>("get_guide_vocal_usage");
export const deleteAllGuideVocals = () => invoke<void>("delete_all_guide_vocals");

// ---------- TV screen: second window (SPEC-021, ADR-0008) ----------
// The "tv" window owns the run (video, sync, ticks); the main window is a remote control.
/** Fullscreen on the first non-primary monitor, without stealing focus. Errors: single_monitor. Already open: brings it to front. */
export const openTvWindow = () => invoke<void>("open_tv_window");
export const closeTvWindow = () => invoke<void>("close_tv_window");
export const tvWindowOpen = () => invoke<boolean>("tv_window_open");
export interface TvRound {
  sessionId: number;
  roundId: number;
  participantId: number | null;
  queue?: boolean;
}
/** main → tv. */
export type TvCommand =
  | { type: "play"; songId: string; round?: TvRound }
  | { type: "pause" }
  | { type: "resume" }
  /** Finish and score now (under 50% played = training, the usual rule). */
  | { type: "end" }
  /** Discard without saving and go to the next queue item. */
  | { type: "skip" }
  /** Discard without saving and go back to "between songs". */
  | { type: "exit" }
  | { type: "volume"; video?: number; guide?: number }
  | { type: "overlay" }
  | { type: "skipLyricsAnalysis" };
export type TvPhase = "between" | "countdown" | "playing" | "paused" | "analyzing" | "result";
/** tv → main, ~4 Hz while singing and on every phase change. */
export interface TvStatus {
  phase: TvPhase;
  songId: string | null;
  timeMs: number;
  durationMs: number | null;
  score: number | null; // running score
  competitive: boolean;
  reason: string | null; // pt-BR, why training
  videoVolume: number;
  guideVolume: number;
  outcome?: PerformanceOutcome; // once, when the run is finished
  /** between: seconds until the next queue item starts by itself (SPEC-021 R7); null/absent = nothing will start. */
  countdownS?: number | null;
}
export const sendTvCommand = (c: TvCommand) => emitTo("tv", "tv://command", c);
export const onTvCommand = (cb: (c: TvCommand) => void): Promise<UnlistenFn> =>
  listen<TvCommand>("tv://command", (e) => cb(e.payload));
export const sendTvStatus = (s: TvStatus) => emitTo("main", "tv://status", s);
export const onTvStatus = (cb: (s: TvStatus) => void): Promise<UnlistenFn> =>
  listen<TvStatus>("tv://status", (e) => cb(e.payload));
/** The TV window closed (any reason); a run in progress was aborted and nothing was saved. */
export const onTvClosed = (cb: () => void): Promise<UnlistenFn> => listen("tv://closed", () => cb());
/** The phone server started, stopped or got a new code (SPEC-017). Payload: the current info or null (off). */
export const onLanChanged = (cb: (info: LanInfo | null) => void): Promise<UnlistenFn> =>
  listen<LanInfo | null>("lan://changed", (e) => cb(e.payload));
/** Settings were updated (any window). Payload: the new settings. */
export const onSettingsChanged = (cb: (s: AppSettings) => void): Promise<UnlistenFn> =>
  listen<AppSettings>("settings://changed", (e) => cb(e.payload));
