// Test-only stateful fake of the session/performance/reference commands (Law 03: never imported by src/).
// The real rules live in Rust (crates/game, src-tauri/sessions.rs) and are tested there; this fake only
// mirrors their observable shape so UI flows can be driven end to end. State survives page reloads
// (localStorage), which stands in for closing and reopening the app.
import type { Page } from "@playwright/test";
import type {
  AlignProposal,
  AppSettings,
  AutoReferenceOutcome,
  AutoReferenceProgress,
  CalibrationIssue,
  GameSession,
  GuideVocalProgress, // SPEC-020 (Agente 3)
  InstalledSeparationModel,
  InstalledTools,
  InstalledSpeechModel,
  KnownSeparationModel,
  KnownSpeechModel,
  KnownTool,
  LanInfo,
  LeaderboardRow,
  LyricLine,
  LyricsMode,
  LyricsResult,
  MelodyReference,
  NightScore,
  Participant,
  PerformanceOutcome,
  QueueItem,
  QueueState,
  RefNote,
  Round,
  Song,
  SongJob,
  SongLyrics,
  Standing,
  StartPerformance,
  ToolsStatus,
  YoutubeResult,
} from "../src/lib/ipc";

/** Invented entry (Law 19) standing in for song_analysis::known_models(). */
export const knownModel: KnownSeparationModel = {
  id: "5e1f".padEnd(64, "0"),
  name: "Separador Exemplo v1",
  fileName: "separador-exemplo-v1.onnx",
  sizeBytes: 66_000_000,
  pageUrl: "https://example.org/separador-exemplo",
  sourceUrl: "https://example.org/separador-exemplo/separador-exemplo-v1.onnx",
  license: "Uso pessoal e não comercial; confira os termos na fonte.",
};
/** Invented stand-ins for tools.rs's pinned list (Law 19: no real URLs or hashes needed by the UI). */
/** Invented entry (Law 19) standing in for speech::known_models() (SPEC-019). */
export const knownSpeechModel: KnownSpeechModel = {
  id: "fala-exemplo-base",
  name: "Fala Exemplo Base",
  sizeBytes: 150_994_944,
  license: "MIT",
  pageUrl: "https://example.org/fala-exemplo",
  languages: ["pt", "en", "es"],
};
export const knownTools: KnownTool[] = [
  { name: "ytDlp", version: "2026.11.01", sizeBytes: 18_874_368, sourceUrl: "https://example.org/yt-dlp/releases", license: "Unlicense (domínio público)" },
  { name: "ffmpeg", version: "7.1", sizeBytes: 83_886_080, sourceUrl: "https://example.org/ffmpeg/builds", license: "GPL; código-fonte na página oficial" },
];
export const installedTools: InstalledTools = { ytDlpVersion: "2026.11.01", ffmpegVersion: "7.1", acceptedMs: Date.UTC(2026, 11, 5, 12) };
/** A queue item as the fake stores it: the job is joined (and playability derived) on read, like queue.rs. */
type FakeItem = Omit<QueueItem, "job" | "playable" | "referenceStatus"> & { jobId: number | null };

declare global {
  interface Window {
    /** Test controls of the fake (SPEC-016 jobs run in Rust; specs move them by hand). */
    __E2E_FAKE__?: { setJob: (id: number, patch: Partial<SongJob>) => void };
  }
}
/** Moves a preparation job (e.g. downloading → ready) and emits `queue://changed`, as jobs.rs does. */
export const setJob = (page: Page, id: number, patch: Partial<SongJob>) =>
  page.evaluate(([id, patch]) => window.__E2E_FAKE__?.setJob(id, patch), [id, patch] as const);

/** SPEC-012 R3. */
export const NO_VOICE_REASON =
  "Não encontramos uma voz clara neste vídeo: pode ser só instrumental ou a voz estar baixa demais. Use Gravar cantando ou importe um MIDI.";
/** One generate_reference result in FakeOptions.generated. */
type Generated = RefNote[] | "noVoice" | { notes: RefNote[]; voiceLevelDb: number };
const generatedNotes: RefNote[] = [60, 62, 64, 65, 67].map((midi, i) => ({ startMs: 1000 + i * 500, durMs: 450, midi, lyric: null }));

interface Db {
  participants: Participant[];
  sessions: GameSession[];
  /** Score given to each finished performance, in order. */
  scores: number[];
  active: {
    roundId: number | null;
    captureSongId?: string;
    lyricsMode?: LyricsMode;
    songId?: string;
    competitive?: boolean;
    reason?: string | null;
    lyricsReason?: string | null;
    /** sync_performance got guide = true (SPEC-020 R8). */
    guided?: boolean;
    /** Window label that started the run (live.rs Running.owner, QA Q1). */
    owner?: string;
  } | null;
  nextId: number;
  /** Every reference ever stored (history, R5); `activeRefs` maps song → its active one. */
  references: MelodyReference[];
  activeRefs: Record<string, number>;
  /** Notes "detected" by each sung reference capture, in order (none left = nothing detected). */
  captures: RefNote[][];
  /** settings.separationModel (SPEC-012 R1). */
  separationModel: InstalledSeparationModel | null;
  generated: Generated[];
  alignments: AlignProposal[];
  /** SPEC-015/016/017. */
  tools: InstalledTools | null;
  jobs: SongJob[];
  queue: { sessionId: number; items: FakeItem[] } | null;
  lan: LanInfo | null;
  lanCodes: number;
  /** SPEC-018/019: every lyrics version + the lyrics settings (update_settings persists only these keys). */
  lyrics: SongLyrics[];
  lyricsScoring: LyricsMode;
  lyricsOnline: boolean;
  speechModel: InstalledSpeechModel | null;
  /** Competitive lyrics-mode runs: the "com letra" rankings (get_leaderboard with lyricsMode ≠ off). */
  lyricsRuns: (LeaderboardRow & { songId: string; mode: LyricsMode })[];
}

export interface FakeOptions {
  /** Singers that already exist when the app opens. */
  participants?: Participant[];
  /** The two duel performances have different CompatKeys (e.g. the reference got a new revision in between). */
  incompatibleDuel?: boolean;
  /** Active references when the app opens. */
  references?: MelodyReference[];
  /** Notes each `referenceCapture` run "detects", in order (live.rs keeps ≥ 3 as the new active reference). */
  captures?: RefNote[][];
  /** song_analysis::known_models() stand-in (default [knownModel]). Install matches the picked file by NAME: the fake cannot hash. */
  knownModels?: KnownSeparationModel[];
  /** Model already installed when the app opens. */
  separationModel?: InstalledSeparationModel | null;
  /** What each generate_reference run finds, in order: the notes (voice at −6.2 dB), notes at a given voice level (e.g. weak voice,
   * between −20 and −10 dB), or "noVoice" (R3). None left: 5 notes. */
  generated?: Generated[];
  /** Pause between generate_reference progress messages (default 150 ms; 3 stages × 3 messages). */
  generateStepMs?: number;
  /** auto_align_reference proposals (absolute offsets), in order. None left: current offset + 1200 ms, confidence 0.9. */
  alignments?: AlignProposal[];
  /** UltraStar .txt files the "user" can pick, by file name (the fake does not parse: scoring_engine::import_ultrastar does).
   * A file not listed here is refused like an unreadable one. */
  ultrastar?: Record<string, UltraStarFile>;
  /** yt-dlp + ffmpeg already installed when the app opens. */
  tools?: InstalledTools | null;
  /** search_youtube results; a query with "clipe oficial" (the official-clip step) gets `clips`, as do suggest_original_clips. */
  youtube?: { results: YoutubeResult[]; clips: YoutubeResult[] };
  /** Pause between install_tools progress messages (default 100 ms). */
  toolsStepMs?: number;
  /** SPEC-018: lyrics versions when the app opens. */
  lyrics?: SongLyrics[];
  lyricsScoring?: LyricsMode;
  lyricsOnline?: boolean;
  speechModel?: InstalledSpeechModel | null;
  /** What LRCLIB "has", by exact title (case-insensitive). Others: not found. */
  lrclib?: { title: string; lines: LyricLine[]; confidence: number }[];
  /** The YouTube video's captions (fetch_captions); absent = none. */
  captions?: LyricLine[];
  /** finish_performance in lyrics mode fails with this lyricsReason (R7) instead of returning ScoreResult.lyrics. */
  lyricsFailure?: string;
  /** Pause between lyrics progress messages: analysis, generation, model download (default 150 ms). */
  lyricsStepMs?: number;
  /** The lyrics analysis of finish_performance waits, after its progress, for `releaseLyricsAnalysis(page)`. */
  lyricsHold?: boolean;
  /** What check_voice (T-022-45) finds in the singing: `["tooQuiet"]`, `["clipping"]`; default none. */
  voiceIssues?: CalibrationIssue[];
}
/** What import_ultrastar gives for one file: its P1 notes (and whether it was a duet), or the invalid line. */
type UltraStarFile = { notes: RefNote[]; duet?: boolean } | { line: number; message: string };
/** SPEC-013 R3 (MelodyReference.notice, import result only). */
export const DUET_NOTICE = "Arquivo de dueto: importamos a parte do primeiro cantor.";

type HeldAnalysis = { e2eReleaseLyrics?: () => void };
/** Ends a lyrics analysis held by `lyricsHold` (waits until it is held). */
export async function releaseLyricsAnalysis(page: Page) {
  await page.waitForFunction(() => typeof (window as unknown as HeldAnalysis).e2eReleaseLyrics === "function");
  await page.evaluate(() => (window as unknown as HeldAnalysis).e2eReleaseLyrics?.());
}

export async function installFakeBackend(page: Page, scores: number[], options: FakeOptions = {}) {
  const opts = { knownModels: [knownModel], generateStepMs: 150, toolsStepMs: 100, lyricsStepMs: 150, youtube: { results: [], clips: [] }, ...options };
  await page.addInitScript(({ scores, opts, NO_VOICE_REASON, generatedNotes, DUET_NOTICE, knownTools, knownSpeechModel }) => {
    const KEY = "e2e-fake-db";
    const load = (): Db =>
      JSON.parse(localStorage.getItem(KEY) ?? "null") ?? {
        participants: opts.participants ?? [],
        sessions: [],
        scores,
        active: null,
        nextId: 100,
        references: opts.references ?? [],
        activeRefs: Object.fromEntries((opts.references ?? []).map((r) => [r.songId, r.id])),
        captures: opts.captures ?? [],
        separationModel: opts.separationModel ?? null,
        generated: opts.generated ?? [],
        alignments: opts.alignments ?? [],
        tools: opts.tools ?? null,
        jobs: [],
        queue: null,
        lan: null,
        lanCodes: 0,
        lyrics: opts.lyrics ?? [],
        lyricsScoring: opts.lyricsScoring ?? "off",
        lyricsOnline: opts.lyricsOnline ?? false,
        speechModel: opts.speechModel ?? null,
        lyricsRuns: [],
      };
    const fail = (message: string, code = "TEST") => {
      throw { code, message };
    };
    /** Runs `fn` on the persisted db and saves it. */
    const tx = <T,>(fn: (db: Db) => T): T => {
      const db = load();
      const out = fn(db);
      localStorage.setItem(KEY, JSON.stringify(db));
      return out;
    };
    // Same verdict as game::duel_outcome (tenths; draw <=> margin 0), filled by get_session like sessions.rs.
    const withDuel = (s: GameSession): GameSession => {
      if (s.mode !== "duel") return s;
      const done = s.rounds.filter((r) => r.status === "completed" && r.score != null);
      if (done.length < 2) return { ...s, duel: null };
      if (opts.incompatibleDuel)
        return { ...s, duel: { kind: "incompatible", message: "as performances não são comparáveis (referência, revisão, algoritmo ou dificuldade diferentes)" } };
      const [a, b] = done.map((r) => Math.round((r.score ?? 0) * 10));
      const winner = a === b ? null : a > b ? done[0].participantId : done[1].participantId;
      return { ...s, duel: { kind: "result", winner, margin: Math.abs(a - b) / 10 } };
    };
    /** reference.rs store(): the new reference is the active one; the previous stays in the history (R5). */
    const storeRef = (db: Db, songId: string, source: MelodyReference["source"], notes: RefNote[], voiceLevelDb?: number): MelodyReference => {
      const r: MelodyReference = { id: db.nextId++, songId, source, status: "experimental", revision: 1, offsetMs: 0, notes, voiceLevelDb };
      db.references.push(r);
      db.activeRefs[songId] = r.id;
      return r;
    };
    /** The static spec's reply (setReply works), for commands the fake only extends. */
    const fromSpec = <T,>(cmd: string): T | undefined => {
      const r = window.__E2E_SPEC__?.[cmd];
      if (r && "err" in r) throw r.err;
      return r?.ok as T | undefined;
    };
    // In memory only, like the Rust side: the uploaded audio (1 item) and the running generate job.
    let audio: { token: string; songId: string } | null = null;
    let uploads = 0;
    let job: { cancelled: boolean } | null = null;
    const needAudio = (token: unknown, songId: string) => {
      if (!audio || audio.token !== token || audio.songId !== songId) fail("O áudio desta música não está carregado. Tente de novo.", "audio_token_invalid");
    };
    const runCallback = (id: number, data: unknown) =>
      (window as unknown as { __TAURI_INTERNALS__: { runCallback: (id: number, data: unknown) => void } }).__TAURI_INTERNALS__.runCallback(id, data);
    const session = (db: Db, id: unknown) => db.sessions.find((s) => s.id === id) ?? fail("Partida não encontrada.");

    // Same shape as game::party_standings + the glue that lists 0-round participants (contracts.md §2.3).
    const standings = (s: GameSession): Standing[] => {
      const ids = [...new Set(s.rounds.map((r) => r.participantId).filter((id): id is number => id != null))];
      const rows = ids.map((id) => {
        const done = s.rounds.filter((r) => r.participantId === id && r.status === "completed" && r.score != null);
        const total = done.reduce((t, r) => t + (r.score ?? 0), 0);
        const rounds = done.length;
        return { participantId: id, total, rounds, average: rounds ? total / rounds : 0, eligible: rounds >= (s.config.minRounds ?? 1), rank: 0 };
      });
      rows.sort((a, b) => Number(b.eligible) - Number(a.eligible) || b.average - a.average || b.total - a.total || a.participantId - b.participantId);
      rows.forEach((r, i) => (r.rank = i + 1));
      return rows;
    };

    // ---------- SPEC-015/016/017 helpers ----------
    /** A Rust-side app.emit: every page (window) of the context hears it (tauri-mock.ts). */
    const emit = (event: string, payload: unknown = null) => window.__E2E_EMIT__?.(event, payload);
    /** Label of this page's window: the owner of the runs it starts (live.rs QA Q1). */
    const me = () =>
      (window as unknown as { __TAURI_INTERNALS__?: { metadata?: { currentWebview?: { label?: string } } } }).__TAURI_INTERNALS__?.metadata?.currentWebview?.label ?? "main";
    /** live.rs mine(): another window's run → no_performance, nothing changes. */
    const otherOwner = (db: Db) => !!db.active && (db.active.owner ?? "main") !== me();
    const notMine = () => fail("Nenhuma apresentação em andamento.", "no_performance");
    /** tx + `queue://changed` after the reply, like jobs.rs/queue.rs emitting on every change. */
    const changed = <T,>(fn: (db: Db) => T): T => {
      const out = tx(fn);
      setTimeout(() => emit("queue://changed"));
      return out;
    };
    const toolsStatus = (db: Db): ToolsStatus => ({ known: knownTools, installed: db.tools });
    const needTools = () => {
      if (!load().tools) fail("Instale as ferramentas do YouTube em Ajustes → YouTube.", "tools_not_installed");
    };
    const songs = () => fromSpec<Song[]>("list_songs") ?? [];
    // SPEC-020 guide vocal (Agente 3): per-song overrides of the spec's guideOffsetMs (null = deleted).
    const GUIDES = "e2e-fake-guides";
    const guides = (): Record<string, number | null> => JSON.parse(localStorage.getItem(GUIDES) ?? "{}");
    const guideOf = (x: Song) => (x.id in guides() ? guides()[x.id] : (x.guideOffsetMs ?? null));
    const setGuide = (songId: string, offsetMs: number | null) => localStorage.setItem(GUIDES, JSON.stringify({ ...guides(), [songId]: offsetMs }));
    const findJob = (db: Db, id: unknown) => db.jobs.find((j) => j.id === id) ?? fail("Preparo não encontrado.", "not_found");
    /** jobs.rs create_job: one job per video; an existing one is returned (SPEC-016 R1). */
    const upsertJob = (db: Db, url: string, originalUrl: string | null, title?: string): SongJob => {
      if (!/^(https?:\/\/)?([a-z]+\.)?(youtube\.com|youtu\.be)\//i.test(url)) fail("Esse link não é de um vídeo do YouTube.", "invalid_input");
      if (!db.tools) fail("Instale as ferramentas do YouTube em Ajustes → YouTube.", "tools_not_installed");
      const existing = db.jobs.find((j) => j.sourceUrl === url);
      if (existing) return existing;
      // jobs.rs: the title passed in (search result), else the URL, until the download gives the real one.
      const j: SongJob = { id: db.nextId++, sourceUrl: url, originalUrl, title: title ?? url, status: "waiting", stage: null, fraction: 0, songId: null, message: null };
      db.jobs.push(j);
      setTimeout(() => emit("queue://changed"));
      return j;
    };
    // ---------- SPEC-018 helpers (lyrics.rs stand-ins) ----------
    let analyzing = false; // finish_performance is running the lyrics analysis
    let cancelled = false; // abort_performance arrived meanwhile
    const LYRICS_CANCELLED = "A análise da letra foi cancelada: a apresentação foi gravada só com a nota de afinação."; // live.rs
    const GUIDE = "Voz guia ligada: esta vez é treino."; // performance.rs REASON_GUIDE
    const GUIDE_LYRICS = "Com a voz guia ligada, a letra não é analisada."; // performance.rs REASON_GUIDE_LYRICS
    const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
    /** Channel<T>: sends each value in order, with a pause, like a long Rust job reporting progress. Once per channel (index restarts at 0). */
    const progress = async <T,>(channel: unknown, values: T[], stop = () => false) => {
      let index = 0;
      for (const message of values) {
        if (stop()) return;
        runCallback((channel as { id: number }).id, { index: index++, message });
        await sleep(opts.lyricsStepMs);
      }
    };
    const lyricsById = (db: Db, id: unknown) => db.lyrics.find((l) => l.id === id) ?? fail("Letra não encontrada.", "not_found");
    const activeLyrics = (db: Db, songId: string) => db.lyrics.find((l) => l.songId === songId && l.active) ?? null;
    /** A new version: active (auto only when there is no other source), lyrics://changed after the reply. */
    const addLyrics = (db: Db, songId: string, source: SongLyrics["source"], lines: LyricLine[], extra: Partial<SongLyrics> = {}): SongLyrics => {
      const others = db.lyrics.filter((l) => l.songId === songId);
      const active = source !== "auto" || others.length === 0;
      if (active) others.forEach((l) => (l.active = false));
      const l: SongLyrics = { id: db.nextId++, songId, source, language: "pt", lines, status: "experimental", revision: 1, active, offsetConfidence: null, sourceRef: null, createdMs: Date.UTC(2026, 11, 5, 12) + db.nextId, ...extra };
      db.lyrics.push(l);
      setTimeout(() => emit("lyrics://changed", songId));
      return l;
    };
    const lyricsChanged = (l: SongLyrics) => {
      setTimeout(() => emit("lyrics://changed", l.songId));
      return l;
    };
    /** Invented recognition (the real one is speech + scoring_engine::lyrics): every odd line misses its last word. */
    const lyricsResult = (l: SongLyrics, mode: Exclude<LyricsMode, "off">, pitchScore: number): LyricsResult => {
      const lines = l.lines.map((line, i) => {
        const words = line.text.split(/\s+/).filter(Boolean);
        const missed = i % 2 && words.length ? [words[words.length - 1].toLowerCase()] : [];
        return { startMs: line.startMs, endMs: line.endMs, expected: line.text, recognized: words.slice(0, words.length - missed.length).join(" ").toLowerCase(), wordsTotal: words.length, wordsHit: words.length - missed.length, missed, extraWords: 0, voiced: true };
      });
      const wordsTotal = lines.reduce((t, x) => t + x.wordsTotal, 0);
      const wordsHit = lines.reduce((t, x) => t + x.wordsHit, 0);
      return { mode, ratio: wordsTotal ? wordsHit / wordsTotal : 0, wordsTotal, wordsHit, pitchScore, lines, lyricsId: l.id, lyricsRevision: l.revision, lyricsAlgorithmVersion: 1, speechModelId: knownSpeechModel.id };
    };
    const lyricsSettings = (db: Db) => ({ lyricsScoring: db.lyricsScoring, lyricsOnline: db.lyricsOnline, speechModel: db.speechModel });

    const queueOf = (db: Db) => (db.queue ??= { sessionId: db.nextId++, items: [] });
    const item = (db: Db, id: unknown) => queueOf(db).items.find((i) => i.id === id) ?? fail("Item não encontrado.", "not_found");
    /** queue.rs queue_state: job joined, playability derived, scoreboard = best per person (SPEC-016 R6). */
    const queueState = (db: Db): QueueState => {
      const q = queueOf(db);
      const items: QueueItem[] = [...q.items]
        .sort((a, b) => a.position - b.position)
        .map(({ jobId, ...i }) => {
          const j = db.jobs.find((x) => x.id === jobId) ?? null;
          const songId = i.songId ?? j?.songId ?? null;
          const playable = songId != null && (!j || ["ready", "needsOriginal", "noReference"].includes(j.status));
          return { ...i, songId, job: j, playable, referenceStatus: songs().find((s) => s.id === songId)?.referenceStatus ?? "none" };
        });
      const best = new Map<number, NightScore>();
      for (const i of q.items)
        if (i.score != null && i.participantId != null) {
          const cur = best.get(i.participantId);
          const name = db.participants.find((p) => p.id === i.participantId)?.name ?? i.singerName;
          best.set(i.participantId, { rank: 0, participantId: i.participantId, name, best: Math.max(cur?.best ?? 0, i.score), runs: (cur?.runs ?? 0) + 1 });
        }
      const scoreboard = [...best.values()].sort((a, b) => b.best - a.best);
      scoreboard.forEach((r, n) => (r.rank = n + 1));
      return { sessionId: q.sessionId, items, scoreboard };
    };
    const lanInfo = (n: number): LanInfo => {
      const url = `http://192.168.0.10:41420/?t=${n.toString(16).padStart(32, "0")}`;
      return {
        url,
        port: 41420,
        qrSvg: '<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4" viewBox="0 0 4 4"><rect width="4" height="4" fill="#fff"/><rect width="2" height="2" fill="#000"/></svg>',
      };
    };

    const handlers: NonNullable<Window["__E2E_HANDLERS__"]> = {
      list_participants: () => load().participants,
      create_participant: ({ name }) =>
        tx((db) => {
          const n = String(name).trim();
          if (!n) fail("Digite um nome.");
          if (db.participants.some((p) => p.name.toLowerCase() === n.toLowerCase())) fail(`Já existe um cantor chamado "${n}".`);
          const p = { id: db.nextId++, name: n };
          db.participants.push(p);
          return p;
        }),
      list_sessions: () => load().sessions.map(withDuel),
      get_session: ({ id }) => withDuel(session(load(), id)),
      create_session: ({ args }) =>
        tx((db) => {
          const a = args as { mode: GameSession["mode"]; name: string | null; participantIds: number[]; songIds: string[]; minRounds?: number; targetScore?: number };
          // Manual order, as plan_rounds: max(P, S) rounds, round i = (p[i % P], s[i % S]).
          const n = Math.max(a.participantIds.length, a.songIds.length);
          const rounds: Round[] = Array.from({ length: n }, (_, i) => ({
            id: db.nextId++,
            position: i + 1,
            songId: a.songIds[i % a.songIds.length],
            participantId: a.participantIds.length ? a.participantIds[i % a.participantIds.length] : null,
            status: "pending",
            score: null,
          }));
          const perSinger = a.participantIds.map((id) => rounds.filter((r) => r.participantId === id).length);
          const s: GameSession = {
            id: db.nextId++,
            mode: a.mode,
            name: a.name,
            status: "active",
            config: {
              minRounds: a.mode === "party" ? (a.minRounds ?? Math.min(...perSinger)) : undefined,
              targetScore: a.mode === "challenge" ? a.targetScore : undefined,
              difficulty: "normal",
              seed: 42,
            },
            startedMs: Date.UTC(2026, 10, 19, 20, 0),
            completedMs: null,
            rounds,
            standings: [],
          };
          s.standings = standings(s);
          db.sessions.push(s);
          return withDuel(s);
        }),
      set_round_status: ({ roundId, status }) =>
        tx((db) => {
          const s = db.sessions.find((x) => x.rounds.some((r) => r.id === roundId)) ?? fail("Rodada não encontrada.");
          const r = s.rounds.find((x) => x.id === roundId);
          if (r) r.status = status as Round["status"];
          return withDuel(s);
        }),
      complete_session: ({ id }) =>
        tx((db) => {
          const s = session(db, id);
          s.status = "completed";
          s.completedMs = Date.UTC(2026, 10, 19, 21, 0);
          return withDuel(s);
        }),
      // References (reference.rs): only the active one is visible; new ones deactivate the previous (R5).
      get_reference: ({ songId }) => {
        const db = load();
        return db.references.find((r) => r.id === db.activeRefs[String(songId)]) ?? null;
      },
      set_reference_status: ({ referenceId, status }) =>
        tx((db) => {
          const r = db.references.find((x) => x.id === referenceId) ?? fail("Referência não encontrada.", "not_found");
          r.status = status as MelodyReference["status"];
          return r;
        }),
      set_reference_offset: ({ referenceId, offsetMs }) =>
        tx((db) => {
          const r = db.references.find((x) => x.id === referenceId) ?? fail("Referência não encontrada.", "not_found");
          const o = Number(offsetMs);
          if (!(Math.abs(o) <= 10_000)) fail("O ajuste deve estar entre -10 e +10 segundos.", "invalid_input");
          if (o !== r.offsetMs) Object.assign(r, { offsetMs: o, revision: r.revision + 1, status: "experimental" }); // R4
          return r;
        }),
      // SPEC-022 T-022-30: a manual edit of the notes, as reference.rs set_notes: active reference only, ≥ 3 notes, in order
      // without overlap (refused, not sorted), the import's duration/MIDI checks; same notes → no-op, else revision + 1, experimental.
      set_reference_notes: ({ referenceId, notes }) =>
        tx((db) => {
          const r = db.references.find((x) => x.id === referenceId) ?? fail("Referência não encontrada.", "not_found");
          if (db.activeRefs[r.songId] !== r.id) fail("Esta referência foi substituída por uma importação mais nova e não pode ser alterada.", "invalid_input");
          const list = (notes as RefNote[] | undefined) ?? [];
          if (list.length < 3) fail("A referência precisa de pelo menos 3 notas.", "invalid_reference");
          const i = list.findIndex((n, k) => k > 0 && list[k - 1].startMs + list[k - 1].durMs > n.startMs);
          if (i > 0) fail(`As notas precisam estar em ordem e sem se sobrepor (notas nº ${i} e ${i + 1}).`, "invalid_reference");
          list.forEach((n, k) => {
            const bad = !(n.durMs > 0) ? "a duração deve ser maior que zero" : !(n.midi >= 24 && n.midi <= 108) ? `altura MIDI ${n.midi} fora da faixa 24–108` : null;
            if (bad) fail(`A referência editada não é válida: nota nº ${k + 1}: ${bad}.`, "invalid_reference");
          });
          const key = (ns: RefNote[]) => JSON.stringify(ns.map((n) => [n.startMs, n.durMs, n.midi, n.lyric ?? null]));
          if (key(list) !== key(r.notes)) Object.assign(r, { notes: [...list], revision: r.revision + 1, status: "experimental" });
          return r;
        }),

      // ---------- SPEC-012: separation model, song audio, automatic reference and alignment ----------
      // SPEC-022 T-022-45 (contracts §4): a 3–10 s check of the singing against the saved noise floor; saves nothing.
      check_voice: ({ seconds }) => {
        const s = Number(seconds);
        if (!(s >= 3 && s <= 10)) fail("A verificação da voz deve durar entre 3 e 10 segundos.", "invalid_input");
        return opts.voiceIssues ?? [];
      },
      get_settings: () => ({ ...fromSpec<AppSettings>("get_settings"), separationModel: load().separationModel, youtubeTools: load().tools, ...lyricsSettings(load()) }),
      update_settings: ({ patch }) =>
        tx((db) => {
          const p = patch as Partial<AppSettings>;
          if (p.lyricsScoring !== undefined) db.lyricsScoring = p.lyricsScoring;
          if (p.lyricsOnline !== undefined) db.lyricsOnline = p.lyricsOnline;
          return { ...fromSpec<AppSettings>("update_settings"), separationModel: db.separationModel, youtubeTools: db.tools, ...lyricsSettings(db) };
        }),
      list_known_separation_models: () => opts.knownModels,
      install_separation_model: ({ filePath, acceptTerms }) =>
        tx((db) => {
          if (acceptTerms !== true) fail('Marque "Li e aceito os termos da fonte" para instalar o modelo.', "terms_not_accepted");
          const name = String(filePath).split(/[\\/]/).pop() ?? "";
          const m =
            opts.knownModels.find((k) => k.fileName === name) ??
            fail(`"${name}" não é um modelo conhecido: só os modelos da lista são aceitos.`, "model_unknown");
          db.separationModel = { id: m.id, name: m.name, acceptedMs: Date.UTC(2026, 10, 20, 12, 0) };
          return db.separationModel;
        }),
      remove_separation_model: () => tx((db) => void (db.separationModel = null)),
      // Raw IPC: the body is the f32 LE mono 44.1 kHz audio; the song comes in the "song-id" header.
      upload_song_audio: (body, options) => {
        const songId = options?.headers?.["song-id"] ?? fail("Falta o cabeçalho song-id.", "audio_invalid");
        const bytes: unknown = body;
        if (!(bytes instanceof Uint8Array) || bytes.byteLength === 0 || bytes.byteLength % 4 !== 0)
          fail("Áudio inválido: esperado f32 mono 44,1 kHz.", "audio_invalid");
        audio = { token: `audio-${++uploads}`, songId };
        return audio.token;
      },
      generate_reference: async ({ songId, audioToken, onProgress }): Promise<AutoReferenceOutcome> => {
        if (!load().separationModel) fail("Instale um modelo de separação em Ajustes → Referência automática.", "model_not_installed");
        needAudio(audioToken, String(songId));
        if (job) fail("Já existe uma referência sendo gerada. Aguarde ou cancele.", "busy");
        const me = (job = { cancelled: false });
        const started = Date.now();
        const next = load().generated[0] ?? generatedNotes;
        const plan = Array.isArray(next) || next === "noVoice" ? { notes: next, voiceLevelDb: -6.2 } : next;
        let index = 0;
        const stage = async (s: AutoReferenceProgress["stage"]) => {
          for (const fraction of [0, 0.5, 1]) {
            if (me.cancelled) fail("Geração cancelada.", "cancelled");
            runCallback((onProgress as { id: number }).id, { index: index++, message: { stage: s, fraction } });
            await new Promise((resolve) => setTimeout(resolve, opts.generateStepMs));
          }
          if (me.cancelled) fail("Geração cancelada.", "cancelled");
        };
        try {
          await stage("separating");
          if (plan.notes === "noVoice")
            return tx((db) => {
              db.generated.shift();
              return { reference: null, reason: NO_VOICE_REASON, voiceLevelDb: -41.5, elapsedMs: Date.now() - started };
            });
          await stage("transcribing");
          await stage("saving");
          return tx((db) => {
            db.generated.shift();
            return { reference: storeRef(db, String(songId), "extracted", plan.notes as RefNote[], plan.voiceLevelDb), reason: null, voiceLevelDb: plan.voiceLevelDb, elapsedMs: Date.now() - started };
          });
        } finally {
          if (job === me) job = null;
        }
      },
      // The slot is free when cancel returns (a new "Começar" right after it must not get `busy`); the old job
      // still rejects with `cancelled` at its next step. ❓ Rust (T-012-03) must behave the same.
      cancel_generate_reference: () => {
        if (job) job.cancelled = true;
        job = null;
        return null;
      },
      // Proposes only; the UI saves with set_reference_offset if the user accepts (R5).
      auto_align_reference: ({ referenceId, audioToken }) =>
        tx((db) => {
          const r = db.references.find((x) => x.id === referenceId) ?? fail("Referência não encontrada.", "not_found");
          needAudio(audioToken, r.songId);
          return db.alignments.shift() ?? { offsetMs: r.offsetMs + 1200, confidence: 0.9 };
        }),

      // SPEC-013: .txt = UltraStar (source "ultrastar", duet → notice); MIDI/JSON keep the static spec reply.
      import_reference: ({ songId, filePath }) => {
        const name = String(filePath).split(/[\\/]/).pop() ?? "";
        if (!/\.txt$/i.test(name)) return fromSpec<MelodyReference>("import_reference") ?? fail("Comando não mockado no teste: import_reference", "E2E_UNMOCKED");
        const file = opts.ultrastar?.[name] ?? fail(`Não foi possível ler o arquivo: ${name}.`, "not_found");
        if ("line" in file) return fail(`Este arquivo não pôde ser usado como referência (arquivo UltraStar, linha ${file.line}: ${file.message}). Tente outro arquivo ou use Gerar automaticamente.` /* ref_err + RefError Display */, "invalid_reference");
        return tx((db): MelodyReference => ({
          ...storeRef(db, String(songId), "ultrastar", file.notes),
          ...(file.duet ? { notice: DUET_NOTICE } : {}), // omitted (skip) when there is no notice, like the Rust JSON
        }));
      },

      start_performance: ({ args }) =>
        tx((db) => {
          const a = args as StartPerformance;
          // live.rs claim(): another window's run keeps the microphone; the same window's is replaced.
          if (otherOwner(db)) fail("A outra tela está usando o microfone.", "busy");
          // Same rules as live.rs start_performance (T-005-07): a capture runs alone and is never competitive.
          if (a.referenceCapture) {
            if (a.leakCheck || a.latencyProbe || a.roundId != null || a.participantId != null)
              fail("A gravação da referência roda sozinha: sem teste de vazamento, medição da latência, rodada ou participante.", "invalid_input");
            db.active = { roundId: null, captureSongId: a.songId, owner: me() };
            return { competitive: false, reason: "Gravação da referência: cante a melodia da música." };
          }
          db.active = { roundId: a.roundId, owner: me() };
          // SPEC-018 R6: the mode only applies with active lyrics AND the speech model; otherwise lyricsReason.
          if (db.lyricsScoring === "off") return { competitive: true, reason: null, lyricsMode: "off", lyricsReason: null };
          // Coordinator rule (2026-12-05): lyrics mode also needs a passed leak check (same rule as player/leak.ts leakCheckState).
          const st = fromSpec<AppSettings>("get_settings");
          const leak = st?.leakCheck;
          const leakPassed = !!leak?.passed && leak.deviceId === st?.inputDeviceId && (st?.videoVolume ?? 1) <= leak.videoVolume + 0.05 + 1e-9;
          // Same order and texts as live.rs resolve_lyrics: leak check → active lyrics → speech model.
          const lyricsReason = !leakPassed
            ? "Faça o teste de vazamento na tela Microfone para pontuar pela letra."
            : !activeLyrics(db, a.songId)
              ? "Esta música não tem letra ativa: a nota desta apresentação é só de afinação."
              : !db.speechModel
                ? "O modelo de reconhecimento de fala não está instalado: a nota desta apresentação é só de afinação."
                : null;
          const lyricsMode: LyricsMode = lyricsReason ? "off" : db.lyricsScoring;
          // live.rs R9: a lyrics run with lyrics not validated yet still scores the lyrics, but is training.
          const unvalidated = !lyricsReason && activeLyrics(db, a.songId)?.status !== "validated";
          const reason = unvalidated ? "A letra desta música ainda não foi validada: a apresentação é só treino." : null;
          const started = { competitive: !unvalidated, reason, lyricsMode, lyricsReason: lyricsReason ?? reason };
          db.active = { roundId: a.roundId, songId: a.songId, ...started, owner: me() };
          return started;
        }),
      // SPEC-020 R8: the first guide = true makes the run training and skips the lyrics analysis.
      sync_performance: ({ guide }) => {
        if (otherOwner(load())) notMine();
        if (guide === true) tx((db) => void (db.active && (db.active.guided = true)));
        return null;
      },
      // live.rs: during the analysis the run is already taken; abort only cancels the analysis (pitch-only run).
      // `analyzing` is per page, so only the window that finishes can cancel its analysis (QA Q1).
      abort_performance: () => {
        if (analyzing) cancelled = true;
        else if (otherOwner(load())) notMine();
        else tx((db) => void (db.active = null));
      },
      finish_performance: async ({ onLyricsProgress }) => {
        if (otherOwner(load())) notMine();
        const guided = !!load().active?.guided;
        const mode = guided ? "off" : load().active?.lyricsMode;
        cancelled = false;
        analyzing = true;
        if (mode && mode !== "off") {
          await progress(onLyricsProgress, [0, 0.5, 1], () => cancelled); // R7: analysis at the end
          if (opts.lyricsHold) await new Promise<void>((resolve) => ((window as unknown as HeldAnalysis).e2eReleaseLyrics = resolve));
        }
        analyzing = false;
        return tx((db): PerformanceOutcome => {
          const songId = db.active?.captureSongId;
          if (songId) {
            // live.rs finish: < 3 notes stores nothing; otherwise reference::store_captured.
            db.active = null;
            const notes = db.captures.shift() ?? [];
            const none = { performanceId: null, competitive: false, result: null, exploratory: null, personalBest: null, songRecord: null };
            if (notes.length < 3)
              return { ...none, capturedReference: null, reason: "Poucas notas detectadas: cante a melodia mais perto do microfone e tente de novo." };
            return { ...none, capturedReference: storeRef(db, songId, "manual", notes) };
          }
          const pitchScore = db.scores.shift() ?? 50;
          const roundId = db.active?.roundId;
          const lyricsOf = db.active?.songId ? activeLyrics(db, db.active.songId) : null;
          const started = db.active;
          const competitive = (started?.competitive ?? true) && !guided;
          db.active = null;
          const lyrics = mode && mode !== "off" && lyricsOf && !opts.lyricsFailure && !cancelled ? lyricsResult(lyricsOf, mode, pitchScore) : null;
          const final = !lyrics ? pitchScore : lyrics.mode === "combined" ? 0.7 * pitchScore + 30 * lyrics.ratio : pitchScore * lyrics.ratio; // ❓ gate approximated per run
          const score = Math.round(final * 10) / 10;
          const s = db.sessions.find((x) => x.rounds.some((r) => r.id === roundId));
          const r = s?.rounds.find((x) => x.id === roundId);
          if (s && r) {
            r.status = "completed";
            r.score = score;
            s.standings = standings(s);
          }
          // SPEC-016 R5: a queue round settles its item (done, with the score) and the queue changes.
          const q = db.queue?.items.find((i) => i.roundId != null && i.roundId === roundId);
          if (q) {
            q.status = "done";
            q.score = score;
          }
          setTimeout(() => emit("queue://changed")); // live.rs (SPEC-021): after every finish, once stored
          const performanceId = db.nextId++;
          if (lyrics && competitive && started?.songId) {
            const participantName = db.participants.find((p) => s?.rounds.some((x) => x.id === roundId && x.participantId === p.id))?.name ?? "Anônimo";
            db.lyricsRuns.push({ songId: started.songId, mode: lyrics.mode, rank: 0, participantName, score, createdMs: Date.UTC(2026, 11, 5, 21), performanceId });
          }
          return {
            performanceId,
            competitive,
            reason: started?.reason ?? (guided ? GUIDE : null), // the start reason comes first (live.rs persist)
            result: { score, pitch: pitchScore / 100, rhythm: pitchScore / 100, sustain: pitchScore / 100, coverage: 1, notesTotal: 10, notesHit: 10, algorithmVersion: 1, lyrics },
            exploratory: null,
            personalBest: null,
            songRecord: null,
            lyricsReason: guided && started?.lyricsMode && started.lyricsMode !== "off" ? GUIDE_LYRICS : mode && mode !== "off" && cancelled ? LYRICS_CANCELLED : mode && mode !== "off" && opts.lyricsFailure ? opts.lyricsFailure : (started?.lyricsReason ?? null),
          };
        });
      },

      // ---------- SPEC-015: YouTube tools and songs from links ----------
      get_tools_status: () => toolsStatus(load()),
      install_tools: async ({ acceptTerms, onProgress }) => {
        if (acceptTerms !== true) fail("Marque o aceite para instalar as ferramentas do YouTube.", "terms_not_accepted");
        let index = 0;
        for (const t of knownTools)
          for (const fraction of [0, 0.5, 1]) {
            runCallback((onProgress as { id: number }).id, { index: index++, message: { tool: t.name, fraction } });
            await new Promise((resolve) => setTimeout(resolve, opts.toolsStepMs));
          }
        return tx((db) => {
          db.tools = { ytDlpVersion: knownTools[0].version, ffmpegVersion: knownTools[1].version, acceptedMs: Date.UTC(2026, 11, 5, 12) };
          return toolsStatus(db);
        });
      },
      update_yt_dlp: () =>
        tx((db) => {
          if (!db.tools) fail("Instale as ferramentas do YouTube em Ajustes.", "tools_not_installed");
          db.tools = { ...(db.tools as InstalledTools), ytDlpVersion: "2026.12.01" };
          return toolsStatus(db);
        }),
      remove_tools: () => tx((db) => void (db.tools = null)),
      search_youtube: ({ query }) => {
        needTools();
        return /clipe oficial/i.test(String(query)) ? opts.youtube.clips : opts.youtube.results;
      },

      // ---------- SPEC-016: preparation jobs ----------
      add_youtube_song: ({ url, originalUrl, title }) =>
        tx((db) => upsertJob(db, String(url), (originalUrl as string | null) ?? null, (title as string | null) ?? undefined)),
      list_song_jobs: () => load().jobs,
      suggest_original_clips: () => {
        needTools();
        return opts.youtube.clips;
      },
      choose_original_clip: ({ jobId, url }) =>
        changed((db) => Object.assign(findJob(db, jobId), { originalUrl: String(url), status: "waiting", stage: null, fraction: 0, message: null })),
      retry_song_job: ({ jobId }) => changed((db) => Object.assign(findJob(db, jobId), { status: "waiting", stage: null, fraction: 0, message: null })),

      // ---------- SPEC-016: karaoke queue ----------
      // Read-only, like queue.rs: a write here (whole db, from another page's stale localStorage) lost queue items.
      get_queue: () => queueState(load()),
      add_to_queue: ({ args }) =>
        changed((db) => {
          const a = args as { singer: string; songId?: string; url?: string; title?: string; originalUrl?: string | null };
          const singer = String(a.singer ?? "").trim();
          if (!singer || singer.length > 40) fail("O nome de quem canta deve ter de 1 a 40 caracteres.", "invalid_input");
          const q = queueOf(db);
          if (q.items.filter((i) => i.status === "queued").length >= 100) fail("A fila já tem 100 músicas.", "queue_full");
          const j = a.url ? upsertJob(db, a.url, a.originalUrl ?? null, a.title) : null;
          const title = j?.title ?? songs().find((s) => s.id === a.songId)?.title ?? fail("Música não encontrada.", "not_found");
          const position = Math.max(0, ...q.items.map((i) => i.position)) + 1;
          q.items.push({ id: db.nextId++, position, singerName: singer, participantId: null, songId: a.songId ?? null, jobId: j?.id ?? null, title, status: "queued", roundId: null, score: null });
          return queueState(db);
        }),
      remove_queue_item: ({ id }) =>
        changed((db) => {
          const q = queueOf(db);
          q.items = q.items.filter((i) => i.id !== id);
          return queueState(db);
        }),
      move_queue_item: ({ id, toPosition }) =>
        changed((db) => {
          const all = [...queueOf(db).items].sort((a, b) => a.position - b.position);
          const from = all.findIndex((i) => i.id === id);
          const to = all.findIndex((i) => i.position === toPosition);
          if (from < 0 || to < 0) fail("Item não encontrado.", "not_found");
          all.splice(to, 0, ...all.splice(from, 1));
          all.forEach((i, n) => (i.position = n + 1));
          return queueState(db);
        }),
      skip_queue_item: ({ id }) =>
        changed((db) => {
          item(db, id).status = "skipped";
          return queueState(db);
        }),
      start_queue_item: ({ id }) =>
        changed((db) => {
          const q = queueOf(db);
          const it = item(db, id);
          const view = queueState(db).items.find((i) => i.id === id);
          if (!view?.playable || !view.songId) fail("Esta música ainda está sendo preparada.", "not_ready");
          const name = it.singerName;
          const p = db.participants.find((x) => x.name.toLowerCase() === name.toLowerCase()) ?? { id: db.nextId++, name };
          if (!db.participants.includes(p)) db.participants.push(p);
          Object.assign(it, { status: "playing", participantId: p.id, roundId: db.nextId++ });
          return { sessionId: q.sessionId, roundId: it.roundId as number, songId: view?.songId as string, participantId: p.id };
        }),
      end_queue: () =>
        changed((db) => {
          const state = queueState(db);
          db.sessions.push({
            id: state.sessionId,
            mode: "queue",
            name: null,
            status: "completed",
            config: { difficulty: "normal", seed: 0 },
            startedMs: Date.UTC(2026, 11, 5, 20),
            completedMs: Date.UTC(2026, 11, 5, 23),
            rounds: [],
            standings: [],
            scoreboard: state.scoreboard,
          });
          db.queue = null;
        }),

      // ---------- SPEC-018/019: lyrics and speech model ----------
      // R9: "com letra" rankings come from the runs above; "só afinação" keeps the static spec reply.
      get_leaderboard: ({ songId, lyricsMode }) => {
        if (!lyricsMode || lyricsMode === "off") return fromSpec<LeaderboardRow[]>("get_leaderboard") ?? [];
        return load()
          .lyricsRuns.filter((r) => r.songId === songId && r.mode === lyricsMode)
          .sort((a, b) => b.score - a.score)
          .map(({ songId: _s, mode: _m, ...r }, i) => ({ ...r, rank: i + 1 }));
      },
      get_lyrics: ({ songId }) =>
        load()
          .lyrics.filter((l) => l.songId === songId)
          .sort((a, b) => Number(b.active) - Number(a.active) || b.createdMs - a.createdMs),
      find_lyrics: ({ songId, title }) =>
        tx((db) => {
          if (!db.lyricsOnline) fail('Ligue "Buscar letras na internet" em Ajustes.', "lyrics_online_off");
          const hit = opts.lrclib?.find((x) => x.title.toLowerCase() === String(title).trim().toLowerCase());
          return hit ? addLyrics(db, String(songId), "lrclib", hit.lines, { offsetConfidence: hit.confidence, sourceRef: `lrclib #${db.nextId}` }) : null;
        }),
      fetch_captions: ({ songId }) =>
        tx((db) => {
          if (!songs().find((x) => x.id === songId)?.sourceUrl) fail("Só músicas do YouTube têm legendas.", "invalid_input");
          return opts.captions ? addLyrics(db, String(songId), "captions", opts.captions, { offsetConfidence: 1 }) : null;
        }),
      save_lyrics: ({ songId, text, language }) =>
        tx((db) => {
          const texts = String(text).split("\n").map((t) => t.trim()).filter(Boolean);
          if (!texts.length) fail("A letra está vazia.", "invalid_input");
          const timed = activeLyrics(db, String(songId))?.lines ?? [];
          // lyrics.rs aligns word by word; the fake keeps the line timing by index, else 3 s per line.
          const lines = texts.map((t, i) => ({ startMs: timed[i]?.startMs ?? 1000 + i * 3000, endMs: timed[i]?.endMs ?? 3900 + i * 3000, text: t }));
          return addLyrics(db, String(songId), "manual", lines, { language: (language as string | null) ?? null });
        }),
      shift_lyrics: ({ lyricsId, deltaMs }) =>
        tx((db) => {
          const l = lyricsById(db, lyricsId);
          const d = Number(deltaMs);
          l.lines = l.lines.map((x) => ({ ...x, startMs: Math.max(0, x.startMs + d), endMs: Math.max(0, x.endMs + d) }));
          Object.assign(l, { revision: l.revision + 1, status: "experimental" });
          return lyricsChanged(l);
        }),
      set_active_lyrics: ({ lyricsId }) =>
        tx((db) => {
          const l = lyricsById(db, lyricsId);
          db.lyrics.filter((x) => x.songId === l.songId).forEach((x) => (x.active = x === l));
          return lyricsChanged(l);
        }),
      validate_lyrics: ({ lyricsId }) => tx((db) => lyricsChanged(Object.assign(lyricsById(db, lyricsId), { status: "validated" as const }))),
      generate_lyrics: async ({ songId, audioToken, onProgress }) => {
        if (!load().speechModel) fail("Instale o modelo de fala em Ajustes → Pontuação da letra.", "model_not_installed");
        needAudio(audioToken, String(songId));
        // One sequence: a Channel's message index never restarts.
        await progress(onProgress, (["separating", "recognizing", "saving"] as const).flatMap((stage) => [0, 0.5, 1].map((fraction) => ({ stage, fraction }))));
        // A prepared YouTube file is instrumental only: the recognizer hears no voice (the UI hides the action for them).
        if (songs().find((x) => x.id === songId)?.sourceUrl) return null;
        return tx((db) =>
          addLyrics(db, String(songId), "auto", [
            { startMs: 1000, endMs: 2400, text: "Canto a luz do amanhecer" },
            { startMs: 2600, endMs: 4000, text: "Sigo o rio até o mar" },
          ]),
        );
      },
      get_speech_model_status: () => ({ known: [knownSpeechModel], installed: load().speechModel }),
      install_speech_model: async ({ acceptTerms, onProgress }) => {
        if (acceptTerms !== true) fail("Aceite a licença do modelo para instalar.", "terms_not_accepted");
        await progress(onProgress, [0, 0.5, 1]);
        return tx((db) => (db.speechModel = { id: knownSpeechModel.id, name: knownSpeechModel.name, acceptedMs: Date.UTC(2026, 11, 5, 12) }));
      },
      remove_speech_model: () => tx((db) => void (db.speechModel = null)),

      // ---------- SPEC-020 guide vocal (Agente 3) ----------
      // guide.rs stand-in. A song starts with the spec's guideOffsetMs; prepare/delete overrides live under their own key.
      // prepare_guide_vocal: busy like the AnalysisState slot (cancel_generate_reference frees it: the same `job`);
      // tools_not_installed without ffmpeg; video_unavailable for a sourceUrl containing "indisponivel"; no_voice when the
      // next `generated` plan is "noVoice" (as generate_reference).
      list_songs: () => songs().map((x) => ({ ...x, guideOffsetMs: guideOf(x) })),
      get_guide_vocal: ({ songId }) => {
        const x = songs().find((y) => y.id === songId);
        if (!x || guideOf(x) == null) fail("Esta música não tem voz guia.", "not_found");
        // 30 s of silence as a WAV (8 kHz, 8-bit mono): decodable, so the <audio> plays (QA Q11 hides a guide that can't).
        const n = 8000 * 30;
        const wav = new ArrayBuffer(44 + n);
        const v = new DataView(wav);
        const ascii = (at: number, text: string) => [...text].forEach((c, i) => v.setUint8(at + i, c.charCodeAt(0)));
        ascii(0, "RIFF");
        v.setUint32(4, 36 + n, true);
        ascii(8, "WAVEfmt ");
        v.setUint32(16, 16, true); // fmt chunk size
        v.setUint16(20, 1, true); // PCM
        v.setUint16(22, 1, true); // mono
        v.setUint32(24, 8000, true); // sample rate
        v.setUint32(28, 8000, true); // byte rate
        v.setUint16(32, 1, true); // block align
        v.setUint16(34, 8, true); // bits per sample
        ascii(36, "data");
        v.setUint32(40, n, true);
        new Uint8Array(wav, 44).fill(128); // 8-bit PCM silence
        return wav;
      },
      prepare_guide_vocal: async ({ songId, audioToken, onProgress }) => {
        const x = songs().find((y) => y.id === songId) ?? fail("Música não encontrada.", "not_found");
        if (!load().tools) fail("Instale as ferramentas do YouTube (o ffmpeg grava a voz guia).", "tools_not_installed");
        if (x.sourceUrl) {
          if (audioToken != null) fail("Músicas do YouTube não usam o áudio da WebView.", "audio_token_invalid");
          if (/indisponivel/.test(x.sourceUrl)) fail("O vídeo de origem não está mais disponível no YouTube.", "video_unavailable");
        } else needAudio(audioToken, String(songId));
        if (job) fail("Já existe uma geração em andamento. Aguarde ou cancele.", "busy");
        const me = (job = { cancelled: false });
        try {
          const stages = (x.sourceUrl ? ["download", "decode", "separate", "encode"] : ["separate", "encode"]) as GuideVocalProgress["stage"][];
          await progress(onProgress, stages.flatMap((stage) => [0, 0.5, 1].map((fraction) => ({ stage, fraction }))), () => me.cancelled);
          if (me.cancelled) fail("Preparo cancelado.", "cancelled");
          if (load().generated[0] === "noVoice") {
            tx((db) => void db.generated.shift());
            fail("Não encontramos voz nesta música. Nada foi guardado.", "no_voice");
          }
          setGuide(String(songId), 0);
          return { ...x, guideOffsetMs: 0 };
        } finally {
          if (job === me) job = null;
        }
      },
      delete_guide_vocal: ({ songId }) => void setGuide(String(songId), null),
      get_guide_vocal_usage: () => {
        const count = songs().filter((x) => guideOf(x) != null).length;
        return { count, bytes: count * 3_145_728 };
      },
      delete_all_guide_vocals: () => songs().forEach((x) => setGuide(x.id, null)),
      // SPEC-021 (Agente 3): no TV window unless the test's spec says otherwise.
      tv_window_open: () => fromSpec<boolean>("tv_window_open") ?? false,

      // ---------- SPEC-017: phone access ----------
      get_lan_status: () => load().lan,
      start_lan_server: () => tx((db) => (db.lan = lanInfo(++db.lanCodes))),
      stop_lan_server: () => tx((db) => void (db.lan = null)),
      regenerate_lan_code: () =>
        tx((db) => {
          if (!db.lan) fail("O acesso pelo celular está desligado.", "lan_off");
          return (db.lan = lanInfo(++db.lanCodes));
        }),
    };
    window.__E2E_HANDLERS__ = handlers;
    window.__E2E_FAKE__ = {
      setJob: (id, patch) => void changed((db) => Object.assign(findJob(db, id), patch)),
    };
  }, { scores, opts, NO_VOICE_REASON, generatedNotes, DUET_NOTICE, knownTools, knownSpeechModel });
}
