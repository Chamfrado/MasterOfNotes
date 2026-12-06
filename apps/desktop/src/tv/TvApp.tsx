// SPEC-021: the TV window. It owns the run (the reused Player Stage, without controls) and shows the night between songs;
// the main window drives it with tv://command and follows it through tv://status (~4 Hz while singing).
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { ScoreBadge } from "../components/game";
import { ErrorState, LoadingState, ToastProvider, errorMessage } from "../components/ui";
import { NightScoreboard } from "../components/youtube";
import { applyReducedMotion, applyTvMode } from "../display";
import {
  getLanStatus,
  getQueue,
  getSettings,
  listSongs,
  onLanChanged,
  onSettingsChanged,
  onTvCommand,
  sendTvStatus,
  skipQueueItem,
  startQueueItem,
  type AppSettings,
  type LanInfo,
  type PerformanceOutcome,
  type QueueState,
  type Song,
  type TvCommand,
  type TvStatus,
} from "../lib/ipc";
import { NavContext, type Nav, type RoundContext } from "../nav";
import { warn } from "../player/sync";
import { NEXT_S, useQueueChanged } from "../screens/Queue";
import { Stage, type StageReport, type StageRemote } from "../screens/Player";

/** How long the TV shows a song's result before going back to "between songs" (R7). */
export const RESULT_S = 10;

type View =
  | { kind: "between"; countdown: boolean; notice?: string | null }
  | { kind: "singing"; songId: string; round?: RoundContext; key: number }
  | { kind: "result"; songId: string; outcome: PerformanceOutcome; round?: RoundContext };

/** Subscribes to a Tauri event helper (`on…(cb) → Promise<unlisten>`) for the component's life. */
function useEvent<T>(on: (cb: (p: T) => void) => Promise<() => void>, cb: (p: T) => void) {
  const latest = useRef(cb);
  latest.current = cb;
  useEffect(() => {
    let alive = true;
    let off: (() => void) | undefined;
    on((p) => latest.current(p)).then(
      (u) => (alive ? (off = u) : u()),
      (e: unknown) => console.warn("event listen:", errorMessage(e)),
    );
    return () => {
      alive = false;
      off?.();
    };
  }, [on]);
}

export function TvApp() {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [songs, setSongs] = useState<Song[] | null>(null);
  const [failure, setFailure] = useState<unknown>(null);

  // R7: always large text; reduced motion follows the settings, live (settings://changed).
  useEffect(() => {
    applyTvMode(true);
    Promise.all([getSettings(), listSongs()]).then(([s, l]) => {
      applyReducedMotion(s.reducedMotion);
      setSettings(s);
      setSongs(l);
    }, setFailure);
  }, []);
  useEvent(onSettingsChanged, (s: AppSettings) => {
    applyReducedMotion(s.reducedMotion);
    applyTvMode(true);
    setSettings(s);
  });

  if (failure) return <ErrorState title="Não foi possível abrir a tela da TV" error={failure} />;
  if (!settings || !songs) return <LoadingState label="Preparando a TV…" />;
  return (
    <ToastProvider>
      <Tv settings={settings} songs={songs} onSongs={setSongs} />
    </ToastProvider>
  );
}

function Tv({ settings, songs, onSongs }: { settings: AppSettings; songs: Song[]; onSongs: (s: Song[]) => void }) {
  const [view, setView] = useState<View>({ kind: "between", countdown: false });
  const [command, setCommand] = useState<StageRemote["command"]>(null);
  const seq = useRef(0);
  const viewRef = useRef(view);
  viewRef.current = view;

  const status = useCallback((s: Partial<TvStatus>) => {
    const v = viewRef.current;
    sendTvStatus({
      phase: "between",
      songId: v.kind === "between" ? null : v.songId,
      timeMs: 0,
      durationMs: null,
      score: null,
      competitive: true,
      reason: null,
      videoVolume: settings.videoVolume,
      guideVolume: 0,
      ...s,
    }).catch(warn("tv://status"));
  }, [settings.videoVolume]);

  const play = useCallback(
    async (songId: string, round?: RoundContext) => {
      // A new song may have just been prepared (YouTube): refresh the list when it is unknown.
      if (!songs.some((s) => s.id === songId)) onSongs(await listSongs());
      setView({ kind: "singing", songId, round, key: ++seq.current });
    },
    [songs, onSongs],
  );

  useEvent(onTvCommand, (c: TvCommand) => {
    const v = viewRef.current;
    switch (c.type) {
      case "play":
        if (v.kind !== "singing") void play(c.songId, c.round); // the notebook blocks "Cantar" while the TV sings
        return;
      case "exit": // discard (Stage unmount aborts) and stay between songs; between songs it cancels the countdown
        if (v.kind !== "between" || v.countdown) setView({ kind: "between", countdown: false });
        return;
      case "skip": {
        // Discard, mark the queue item skipped, and count down to the next one.
        const roundId = v.kind === "between" ? null : v.round?.queue ? v.round.roundId : null;
        setView({ kind: "between", countdown: roundId != null });
        if (roundId != null)
          getQueue()
            .then((q) => q.items.find((i) => i.roundId === roundId))
            .then((item) => item && skipQueueItem(item.id))
            .catch(warn("skip_queue_item"));
        return;
      }
      default:
        if (v.kind === "singing") setCommand({ seq: ++seq.current, cmd: c });
    }
  });

  // The Stage reports at ~4 Hz; "loading" (video/run starting) reads as the countdown on the notebook.
  const onReport = useCallback(
    (r: StageReport) => {
      if (r.phase === "error") {
        setView({ kind: "between", countdown: false, notice: r.reason });
        return;
      }
      const { phase, ...rest } = r;
      status({ ...rest, phase: phase === "loading" ? "countdown" : phase });
    },
    [status],
  );
  const remote = useMemo<StageRemote>(() => ({ command, onReport }), [command, onReport]);

  // The Stage finishes with replace("result") and leaves with back(): both stay inside the TV.
  const nav = useMemo<Nav>(
    () => ({
      route: view.kind === "singing" ? { name: "player", songId: view.songId, round: view.round } : { name: "home" },
      navigate: () => {}, // shortcuts to other screens (e.g. the leak test) live on the notebook
      replace: (to) => {
        if (to.name === "result") setView({ kind: "result", songId: to.songId, outcome: to.outcome, round: to.round });
      },
      back: () => setView({ kind: "between", countdown: false }),
    }),
    [view],
  );

  // Between songs, Between reports (with the countdown, every second); the result once, with the outcome.
  const onBetween = useCallback(
    (countdownS: number | null) => {
      const v = viewRef.current;
      status({ phase: "between", reason: v.kind === "between" ? (v.notice ?? null) : null, countdownS });
    },
    [status],
  );
  useEffect(() => {
    if (view.kind === "result")
      status({ phase: "result", outcome: view.outcome, score: view.outcome.result?.score ?? null, competitive: view.outcome.competitive, reason: view.outcome.reason ?? null });
  }, [view, status]);

  // R7: the result stays 10 s, then "between songs" (counting down to the next one after a queue song).
  useEffect(() => {
    if (view.kind !== "result") return;
    const t = setTimeout(() => setView({ kind: "between", countdown: !!view.round?.queue }), RESULT_S * 1000);
    return () => clearTimeout(t);
  }, [view]);

  if (view.kind === "singing") {
    const song = songs.find((s) => s.id === view.songId);
    if (!song) return <ErrorState title="Música não encontrada" error="Ela pode ter sido removida da pasta da biblioteca." />;
    return (
      <NavContext.Provider value={nav}>
        {/* A11Y-405: the TV's singing view is its main landmark (on the notebook the Stage inherits App's <main>). */}
        <main>
          <Stage key={view.key} song={song} settings={settings} round={view.round} remote={remote} />
        </main>
      </NavContext.Provider>
    );
  }
  if (view.kind === "result") return <TvResult outcome={view.outcome} song={songs.find((s) => s.id === view.songId)} queue={!!view.round?.queue} />;
  return <Between countdown={view.countdown} notice={view.notice ?? null} onPlay={play} onStatus={onBetween} />;
}

/** R7 result: the score, display only (no buttons), plus the night scoreboard in queue mode. */
function TvResult({ outcome, song, queue }: { outcome: PerformanceOutcome; song?: Song; queue: boolean }) {
  const [board, setBoard] = useState<QueueState | null>(null);
  useEffect(() => {
    if (queue) getQueue().then(setBoard, warn("get_queue"));
  }, [queue]);
  const r = outcome.result;
  return (
    <main className="flex min-h-dvh flex-col items-center justify-center gap-10 p-12 text-center">
      <h1 className="font-display text-6xl font-bold">{song?.title ?? "Resultado"}</h1>
      {r ? <ScoreBadge score={r.score} size="xl" competitive={outcome.competitive} /> : <p className="text-2xl text-muted">{outcome.reason}</p>}
      {r && !outcome.competitive && outcome.reason && <p className="text-2xl text-warning">{outcome.reason}</p>}
      {r && outcome.lyricsReason && outcome.lyricsReason !== outcome.reason && <p className="text-xl text-muted">{outcome.lyricsReason}</p>}
      {board && (
        <section aria-label="Placar da noite" className="w-full max-w-3xl">
          <h2 className="mb-3 font-display text-3xl font-semibold">Placar da noite</h2>
          <NightScoreboard rows={board.scoreboard} />
        </section>
      )}
    </main>
  );
}

/** R7 between songs: who's next, the 10 s countdown and auto start (after a queue song), the night, the phone QR. */
function Between({
  countdown,
  notice,
  onPlay,
  onStatus,
}: {
  countdown: boolean;
  notice: string | null;
  onPlay: (songId: string, round: RoundContext) => void;
  /** Seconds until the next item starts by itself, or null (nothing will start): the notebook is busy meanwhile (Q1). */
  onStatus: (countdownS: number | null) => void;
}) {
  const [queue, setQueue] = useState<QueueState | null>(null);
  const [lan, setLan] = useState<LanInfo | null>(null);
  const [count, setCount] = useState<number | null>(countdown ? NEXT_S : null);
  const started = useRef(false);
  const refresh = useCallback(() => void getQueue().then(setQueue, warn("get_queue")), []);
  useEffect(refresh, [refresh]);
  useQueueChanged(refresh);
  useEffect(() => void getLanStatus().then(setLan, warn("get_lan_status")), []);
  useEvent(onLanChanged, setLan);

  useEffect(() => setCount(countdown ? NEXT_S : null), [countdown]); // "Sair" on the notebook cancels it

  const next = queue?.items.filter((i) => i.status === "queued" && i.playable).sort((a, b) => a.position - b.position)[0] ?? null;
  const counting = count != null && count > 0 && next != null;
  // Pending while the queue loads too, and at 0 until the Stage takes over: no free gap for the notebook in between.
  const pending = count != null && (queue == null || next != null) ? count : null;
  useEffect(() => onStatus(pending), [pending, notice, onStatus]);
  useEffect(() => {
    if (!counting) return;
    const t = setInterval(() => setCount((c) => (c == null ? c : Math.max(0, c - 1))), 1000);
    return () => clearInterval(t);
  }, [counting]);
  useEffect(() => {
    if (count !== 0 || !next || started.current) return;
    started.current = true;
    startQueueItem(next.id).then(
      (s) => onPlay(s.songId, { sessionId: s.sessionId, roundId: s.roundId, participantId: s.participantId, queue: true }),
      (e: unknown) => {
        warn("start_queue_item")(e);
        started.current = false;
        setCount(null);
      },
    );
  }, [count, next?.id]);

  return (
    <main className="grid min-h-dvh grid-cols-[2fr_1fr] gap-12 p-12">
      <section className="flex flex-col justify-center gap-8">
        <h1 className="sr-only">Entre músicas</h1>
        {notice && <p className="text-2xl text-warning">{notice}</p>}
        {next ? (
          <>
            <p className="font-display text-6xl font-bold">
              Próximo: {next.singerName} — {next.title}
            </p>
            <p className="text-3xl text-muted">{counting ? `Começa em ${count} s` : "Aguardando o notebook para começar."}</p>
            {/* A11Y-406: the live region says it once; the seconds stay out of it (as Q4 on the notebook bar). */}
            <p role="status" className="sr-only">
              {counting ? "A próxima música começa em instantes." : ""}
            </p>
          </>
        ) : (
          <p className="font-display text-5xl font-bold">Adicione músicas pelo notebook ou pelo celular.</p>
        )}
        {queue && queue.scoreboard.length > 0 && (
          <section aria-label="Placar da noite">
            <h2 className="mb-3 font-display text-3xl font-semibold">Placar da noite</h2>
            <NightScoreboard rows={queue.scoreboard} />
          </section>
        )}
      </section>
      {lan && (
        <aside className="flex flex-col items-center justify-center gap-4 text-center">
          {/* The SVG comes from Rust (qrcode crate) and is shown as an image, never injected as markup. */}
          <img src={`data:image/svg+xml;utf8,${encodeURIComponent(lan.qrSvg)}`} alt="QR code do acesso pelo celular" width={320} height={320} className="rounded-md bg-white p-4" />
          <p className="text-2xl">Ponha sua música pelo celular</p>
          <code className="text-xl break-all text-muted">{lan.url}</code>
        </aside>
      )}
    </main>
  );
}
