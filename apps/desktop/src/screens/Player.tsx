// SPEC-003 Player: <video> is the music clock; the reducer owns UI state; scoring lives in Rust.
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useReducer, useRef, useState, type ReactNode } from "react";
import { LyricsLine } from "../components/LyricsLine";
import { NoteLane } from "../components/NoteLane";
import { PitchIndicator, ScoreBadge } from "../components/game";
import { Badge, Button, Dialog, ErrorState, LoadingState, Progress, errorMessage, useToast } from "../components/ui";
import {
  abortPerformance,
  finishPerformance,
  getLyrics,
  getReference,
  getSettings,
  listSongs,
  onAudioError,
  startPerformance,
  syncPerformance,
  updateSettings,
  updateSong,
  videoSrc,
  type AppSettings,
  type LiveTick,
  type LyricLine,
  type MelodyReference,
  type PerformanceStarted,
  type Song,
  type TvCommand,
} from "../lib/ipc";
import { useNav, type RoundContext, type Route } from "../nav";
import { createLeakMonitor, leakCheckState } from "../player/leak";
import { initialPlayerState, playerReducer } from "../player/playerMachine";
import { GUIDE_FAILED, useGuideVocal } from "../player/guide";
import { startVideoSync, warn } from "../player/sync";
import { useAsync } from "../useAsync";

const COUNTDOWN_S = 3;
const SEEK_STEP_S = 5;
const VOLUME_STEP = 0.05;
const GUIDE_ON = 0.5; // G turns the guide vocal on at 50% (SPEC-020 R7)
const PLAY_FAILED = "O vídeo não começou a tocar. Saia e tente de novo.";
const RESUME_FAILED = "O vídeo não voltou a tocar. Clique em Continuar para tentar de novo.";
const CONTROLS_HIDE_MS = 3000;
export const CODEC_HINT =
  "Este vídeo não pode ser reproduzido (formato ou codec não suportado). Converta para MP4 com vídeo H.264 e áudio AAC.";

type Overlay = AppSettings["feedbackOverlay"];
const overlayModes: Overlay[] = ["full", "compact", "hidden"];
const overlayText: Record<Overlay, string> = { full: "completo", compact: "compacto", hidden: "oculto" };

/** Seconds → "m:ss". */
export const clock = (s: number) => {
  const t = Math.max(0, Math.floor(Number.isFinite(s) ? s : 0));
  return `${Math.floor(t / 60)}:${String(t % 60).padStart(2, "0")}`;
};


export function Player({ songId, round }: { songId: string; round?: RoundContext }) {
  const [load, reload] = useAsync(() => Promise.all([listSongs(), getSettings()]), []);
  if (load.status === "loading")
    return (
      <Backstage>
        <LoadingState label="Preparando o palco…" />
      </Backstage>
    );
  if (load.status === "error")
    return (
      <Backstage>
        <ErrorState error={load.error} onRetry={reload} />
      </Backstage>
    );
  const [songs, settings] = load.data;
  const song = songs.find((s) => s.id === songId);
  if (!song)
    return (
      <Backstage>
        <ErrorState title="Música não encontrada" error="Ela pode ter sido removida da pasta da biblioteca." />
      </Backstage>
    );
  return <Stage song={song} settings={settings} round={round} />;
}

/** The player hides the NavBar, so pre-stage states keep an explicit way out. */
function Backstage({ children }: { children: ReactNode }) {
  const { back } = useNav();
  return (
    <div className="mx-auto flex max-w-3xl flex-col gap-6 p-8">
      <Button variant="ghost" className="self-start" onClick={back}>
        ← Voltar (Esc)
      </Button>
      {children}
    </div>
  );
}

const toggleFullscreen = async () => {
  const w = getCurrentWindow();
  await w.setFullscreen(!(await w.isFullscreen()));
};

/** What the TV window reports of its run (SPEC-021 R6); "error" = the run could not go on (message in `reason`). */
export interface StageReport {
  phase: "loading" | "countdown" | "playing" | "paused" | "analyzing" | "error";
  timeMs: number;
  durationMs: number | null;
  score: number | null;
  competitive: boolean;
  reason: string | null;
  videoVolume: number;
  guideVolume: number;
}
/** SPEC-021 R4: the TV window owns the run; the notebook drives it with commands (`seq` changes per command). */
export interface StageRemote {
  command: { seq: number; cmd: TvCommand } | null;
  onReport: (r: StageReport) => void;
}
const REPORT_EVERY_MS = 250; // ~4 Hz (Law 08: never the 33 Hz ticks)
const GUIDE_REASON = "Voz guia ligada: esta vez é treino.";
const SEEK_REASON = "Você pulou um trecho: esta vez é treino.";

export function Stage({ song, settings, round, remote }: { song: Song; settings: AppSettings; round?: RoundContext; remote?: StageRemote }) {
  const { navigate, replace, back } = useNav();
  const toast = useToast();
  const video = useRef<HTMLVideoElement>(null);
  const [state, dispatch] = useReducer(playerReducer, initialPlayerState);
  const [perf, setPerf] = useState<PerformanceStarted | null>(null);
  const [tick, setTick] = useState<LiveTick | null>(null);
  const liveTick = useRef<LiveTick | null>(null); // NoteLane reads it per frame: ticks never re-render the lane (Law 08)
  // SPEC-021 R9: the note lane and the lyrics line, fetched once per song (missing = not drawn).
  const [lane, setLane] = useState<{ ref: MelodyReference | null; lines: LyricLine[] }>({ ref: null, lines: [] });
  useEffect(() => {
    let alive = true;
    Promise.all([getReference(song.id).catch(() => null), getLyrics(song.id).catch(() => [])]).then(([ref, versions]) => {
      if (alive) setLane({ ref, lines: versions.find((l) => l.active)?.lines ?? [] });
    });
    return () => {
      alive = false;
    };
  }, [song.id]);
  const [time, setTime] = useState(0);
  const [volume, setVolume] = useState(settings.videoVolume);
  const [overlay, setOverlay] = useState<Overlay>(settings.feedbackOverlay);
  const [seekedAway, setSeekedAway] = useState(false); // a competitive run turned into practice by a seek
  const [pendingSeek, setPendingSeek] = useState<number | null>(null); // seek waiting for confirmation
  const [confirmExit, setConfirmExit] = useState<{ resume: boolean } | null>(null); // UX-03: leaving mid-song discards it
  const [controls, setControls] = useState(true);
  const active = useRef(false); // a Rust performance is open and must be finished or aborted
  const leakMonitor = useRef(createLeakMonitor());
  const [leak, setLeak] = useState(false);
  // SPEC-020 R7: the guide vocal always starts at 0 and is never saved; once audible the run is training (R8).
  const [guideVolume, setGuideVolume] = useState(0);
  const [guideUsed, setGuideUsed] = useState(false);
  const [pendingGuide, setPendingGuide] = useState<number | null>(null); // raise waiting for the training confirmation
  const guide = useGuideVocal(video, song, guideVolume);
  const guideOn = useRef(false);
  guideOn.current = guide.available && guideVolume > 0; // Q11: a guide that can't play is never "on"
  const practice = seekedAway || guideUsed || (perf != null && !perf.competitive);
  const lyricsOn = perf?.lyricsMode != null && perf.lyricsMode !== "off";
  const [analysis, setAnalysis] = useState<number | null>(null); // SPEC-018 R7: end-of-song lyrics analysis, 0..1
  // Re-QA N7: an abort that reaches Rust before finish_performance took the run drops the whole run.
  // The first progress message proves finish is already analyzing, so only then can it be skipped.
  const [skippable, setSkippable] = useState(false);
  const skipAsked = useRef(false);
  // T-004-06: a validated song still needs a passed leak check to count for the ranking.
  const leakPending = song.referenceStatus === "validated" && leakCheckState(settings) !== "passed";
  const shortcut = (text: string, action: string | null, to: Route) => (
    <div className="flex flex-wrap items-center gap-3 rounded-md border border-warning/40 bg-bg/80 px-4 py-3">
      <p className="text-warning">{text}</p>
      {action && (
        <Button variant="secondary" onClick={() => navigate(to)}>
          {action}
        </Button>
      )}
    </div>
  );
  const leakShortcut = shortcut("Para valer ranking, faça antes o teste de vazamento do microfone.", "Fazer teste", { name: "mic" });
  // UX-02: say before singing that there will be no score (or only training), with the way to fix it.
  const toReference: Route = { name: "reference", songId: song.id };
  const refShortcut = {
    validated: null,
    experimental: shortcut("A referência ainda não foi conferida: esta vez é treino.", "Conferir referência", toReference),
    processing: shortcut("A referência desta música ainda está sendo preparada: esta vez é treino.", null, toReference),
    invalid: shortcut("A referência desta música foi marcada como inválida: você canta, mas não ganha nota.", "Preparar referência", toReference),
    none: shortcut("Esta música ainda não tem referência: você canta, mas não ganha nota.", "Preparar referência", toReference),
  }[song.referenceStatus];

  useEffect(() => {
    dispatch({ type: "LOAD" });
    return () => {
      if (active.current) abortPerformance().catch(warn("abort_performance"));
      // Leaving the stage always restores the windowed app (the TV window stays fullscreen: Rust owns it).
      if (!remote) getCurrentWindow().setFullscreen(false).catch(warn("setFullscreen"));
    };
  }, []);

  // Law 13: the mic failed mid-run. Rust already stopped the stream and dropped the run.
  useEffect(() => {
    const off = onAudioError((e) => {
      if (!active.current) return;
      active.current = false;
      dispatch({ type: "FAIL", message: `A apresentação foi interrompida. ${errorMessage(e)}` }); // MSG-41: vocabulary
      video.current?.pause();
    });
    off.catch(warn("listen audio://error"));
    return () => void off.then((unlisten) => unlisten(), () => {});
  }, []);

  // R5: countdown 3-2-1, then the video starts.
  useEffect(() => {
    if (state.status !== "countdown") return;
    const t = setTimeout(() => dispatch({ type: "TICK" }), 1000);
    return () => clearTimeout(t);
  }, [state]);
  useEffect(() => {
    if (state.status === "playing" && video.current?.paused) {
      video.current.play().catch((e: unknown) => {
        console.warn("video play:", e); // MSG-40: the DOMException is English and technical
        dispatch({ type: "FAIL", message: PLAY_FAILED });
      });
    }
  }, [state.status]);

  // R6: periodic sync from the video's own media clock, never the UI clock.
  useEffect(() => {
    const v = video.current;
    if (state.status !== "playing" || !v || !perf) return;
    return startVideoSync(v, () => guideOn.current);
  }, [state.status, perf]);

  // Controls fade out while singing; pointer or key activity brings them back.
  useEffect(() => {
    if (!controls || state.status !== "playing") return;
    const t = setTimeout(() => setControls(false), CONTROLS_HIDE_MS);
    return () => clearTimeout(t);
  }, [controls, state.status]);

  const sync = (playing: boolean, seeked: boolean) => {
    const v = video.current;
    if (v && active.current) syncPerformance(v.currentTime, playing, seeked, guideOn.current).catch(warn("sync_performance"));
  };

  const start = async () => {
    try {
      const onTick = (t: LiveTick) => {
        liveTick.current = t;
        setTick(t);
        setLeak(leakMonitor.current(t)); // same value = no re-render
      };
      setPerf(await startPerformance({ songId: song.id, roundId: round?.roundId ?? null, participantId: round?.participantId ?? null }, onTick));
      active.current = true;
      dispatch({ type: "START", countdown: COUNTDOWN_S });
    } catch (e) {
      // On the TV nobody can press "Começar" again: fail, so it goes back between songs and the notebook says why (Q9).
      if (remote) dispatch({ type: "FAIL", message: errorMessage(e) });
      else toast(errorMessage(e), "error");
    }
  };

  const finish = async () => {
    dispatch({ type: "ENDED" });
    if (!active.current) return;
    active.current = false;
    try {
      if (lyricsOn) setAnalysis(0);
      const onProgress = (f: number) => {
        setAnalysis(f);
        setSkippable(true);
        // A skip asked from the notebook before the analysis reached Rust waits for this proof (re-QA N7).
        if (skipAsked.current) {
          skipAsked.current = false;
          abortPerformance().catch(warn("abort_performance"));
        }
      };
      replace({ name: "result", songId: song.id, outcome: await finishPerformance(onProgress), round });
    } catch (e) {
      setAnalysis(null);
      dispatch({ type: "FAIL", message: errorMessage(e) });
    }
  };

  // The analysis must reach the Result (and the queue only after it): Esc must not leave meanwhile.
  useEffect(() => {
    if (analysis == null) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") e.preventDefault(); // App's Esc = back skips prevented events
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [analysis == null]);

  /** MSG-40: a resume that fails keeps the run paused (Continuar tries again); an AbortError is a pause() racing it. */
  const resumeFailed = (e: unknown) => {
    if ((e as { name?: unknown } | null)?.name === "AbortError") return;
    console.warn("video play:", e);
    toast(RESUME_FAILED, "error");
  };
  const togglePause = () => {
    const v = video.current;
    if (!v) return;
    if (state.status === "playing") v.pause();
    else if (state.status === "paused") v.play().catch(resumeFailed);
  };

  const live = state.status === "playing" || state.status === "paused";
  /** UX-03: mid-song, leaving discards the run, so ask first (paused meanwhile); before the countdown it just leaves. */
  const requestExit = () => {
    const v = video.current;
    if (!live || !v) return back();
    const resume = !v.paused;
    if (resume) v.pause();
    setConfirmExit({ resume });
  };
  const leaving = useRef(false);
  const leave = () => {
    leaving.current = true; // the dialog's close event must not resume the video on the way out
    back();
  };
  const keepSinging = () => {
    if (leaving.current) return;
    if (confirmExit?.resume) video.current?.play().catch(resumeFailed);
    setConfirmExit(null);
  };
  const requestExitRef = useRef(requestExit);
  requestExitRef.current = requestExit;
  useEffect(() => {
    if (remote || !live) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || document.querySelector("dialog[open]")) return; // an open dialog consumes its own Esc
      e.preventDefault(); // App's Esc = back skips prevented events
      requestExitRef.current();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [live]);
  /** R2: seeking a competitive run turns it into practice, so ask first. */
  const requestSeek = (to: number) => {
    const v = video.current;
    if (!v || !live) return;
    const target = Math.max(0, Math.min(v.duration || 0, to));
    if (practice) v.currentTime = target;
    else setPendingSeek(target);
  };
  const confirmSeek = () => {
    if (pendingSeek != null && video.current) {
      setSeekedAway(true);
      video.current.currentTime = pendingSeek;
    }
    setPendingSeek(null);
  };

  const changeVolume = (value: number) => {
    const next = Math.round(Math.max(0, Math.min(1, value)) * 100) / 100;
    setVolume(next);
    if (video.current) video.current.volume = next;
    updateSettings({ videoVolume: next }).catch(warn("update_settings"));
  };

  const applyGuide = (next: number) => {
    setGuideVolume(next);
    if (next > 0) setGuideUsed(true);
    const v = video.current;
    // Tell Rust now (not at the next 250 ms sync): the first audible moment makes the run training.
    if (next > 0 && v && active.current) syncPerformance(v.currentTime, !v.paused, false, true).catch(warn("sync_performance"));
  };
  /** R7: the first raise of a competitive run asks first. */
  const changeGuide = (value: number) => {
    const next = Math.round(Math.max(0, Math.min(1, value)) * 100) / 100;
    if (next > 0 && !practice) setPendingGuide(next);
    else applyGuide(next);
  };
  const confirmGuide = () => {
    if (pendingGuide != null) applyGuide(pendingGuide);
    setPendingGuide(null);
  };

  const cycleOverlay = () => {
    const next = overlayModes[(overlayModes.indexOf(overlay) + 1) % overlayModes.length];
    setOverlay(next);
    toast(`Painel de feedback: ${overlayText[next]}`);
    updateSettings({ feedbackOverlay: next }).catch(warn("update_settings"));
  };

  const fullscreen = () => toggleFullscreen().catch((e: unknown) => toast(errorMessage(e), "error"));

  // R2 shortcuts. Esc is handled globally (back); unmount aborts the performance.
  useEffect(() => {
    if (remote) return; // the TV has no keyboard: the notebook sends commands
    const onKey = (e: KeyboardEvent) => {
      setControls(true);
      if (pendingSeek != null || pendingGuide != null || confirmExit != null) return; // the confirmation dialog owns the keyboard
      const t = e.target;
      if (t instanceof HTMLInputElement) return; // sliders handle their own arrows
      if (t instanceof HTMLButtonElement && (e.key === " " || e.key === "Enter")) return;
      const v = video.current;
      switch (e.key) {
        case " ":
          togglePause();
          break;
        case "f":
        case "F":
          fullscreen();
          break;
        case "h":
        case "H":
          cycleOverlay();
          break;
        case "g":
        case "G":
          if (!guide.available || !live) return;
          changeGuide(guideVolume > 0 ? 0 : GUIDE_ON);
          break;
        case "ArrowUp":
          changeVolume(volume + VOLUME_STEP);
          break;
        case "ArrowDown":
          changeVolume(volume - VOLUME_STEP);
          break;
        case "ArrowLeft":
          if (v) requestSeek(v.currentTime - SEEK_STEP_S);
          break;
        case "ArrowRight":
          if (v) requestSeek(v.currentTime + SEEK_STEP_S);
          break;
        default:
          return;
      }
      e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const durationS = "durationMs" in state ? state.durationMs / 1000 : 0;
  const showControls = !remote && (controls || state.status !== "playing");

  // ---------- SPEC-021: driven from the notebook when this stage runs in the TV window ----------
  // The TV starts on its own (the notebook already said "Cantar").
  useEffect(() => {
    if (remote && state.status === "ready") void start();
  }, [state.status]);
  useEffect(() => {
    const c = remote?.command?.cmd;
    if (!c) return;
    const v = video.current;
    switch (c.type) {
      case "pause":
        if (state.status === "playing") v?.pause();
        break;
      case "resume":
        if (state.status === "paused") v?.play().catch(resumeFailed);
        break;
      case "end": // score now (under 50% played = training, Rust's rule)
        if (live) {
          v?.pause();
          void finish();
        }
        break;
      case "volume":
        if (c.video != null) changeVolume(c.video);
        if (c.guide != null && guide.available) applyGuide(Math.max(0, Math.min(1, c.guide))); // the notebook already asked
        break;
      case "overlay":
        cycleOverlay();
        break;
      case "skipLyricsAnalysis":
        if (skippable) abortPerformance().catch(warn("abort_performance"));
        else skipAsked.current = true;
        break;
    }
  }, [remote?.command?.seq]);
  const report: StageReport = {
    phase:
      analysis != null
        ? "analyzing"
        : state.status === "error"
          ? "error"
          : state.status === "countdown" || state.status === "playing" || state.status === "paused"
            ? state.status
            : "loading",
    timeMs: Math.round(time * 1000),
    durationMs: "durationMs" in state ? state.durationMs : null,
    score: tick?.feedback?.runningScore ?? null,
    competitive: !practice,
    reason: state.status === "error" ? state.message : practice ? (perf && !perf.competitive ? perf.reason : guideUsed ? GUIDE_REASON : SEEK_REASON) : null,
    videoVolume: volume,
    guideVolume,
  };
  const reportRef = useRef(report);
  reportRef.current = report;
  const onReport = useRef(remote?.onReport);
  onReport.current = remote?.onReport;
  useEffect(() => {
    if (!remote) return;
    const t = setInterval(() => onReport.current?.(reportRef.current), REPORT_EVERY_MS);
    return () => clearInterval(t);
  }, []);
  useEffect(() => onReport.current?.(reportRef.current), [report.phase]); // every phase change at once

  return (
    <div
      onPointerMove={() => setControls(true)}
      className={`relative flex h-dvh items-center justify-center overflow-hidden bg-black ${showControls ? "" : "cursor-none"}`}
    >
      <h1 className="sr-only">Tocando {song.title}</h1>
      <video
        ref={video}
        src={videoSrc(song)}
        preload="auto"
        className="size-full object-contain"
        onLoadedMetadata={(e) => {
          e.currentTarget.volume = volume;
          const durationMs = Math.round(e.currentTarget.duration * 1000);
          dispatch({ type: "LOADED", durationMs });
          updateSong(song.id, { durationMs, playable: "yes" }).catch(warn("update_song"));
        }}
        onError={() => {
          // T-022-14: a file that is gone (e.g. an external drive) is not "incompatible": Rust refuses to mark it and says why.
          updateSong(song.id, { playable: "no" }).then(
            () => dispatch({ type: "FAIL", message: CODEC_HINT }),
            (e: unknown) => {
              if ((e as { code?: unknown } | null)?.code === "song_file_missing") return dispatch({ type: "FAIL", message: errorMessage(e) });
              warn("update_song")(e);
              dispatch({ type: "FAIL", message: CODEC_HINT });
            },
          );
        }}
        onTimeUpdate={(e) => setTime(e.currentTarget.currentTime)}
        onPlay={() => {
          dispatch({ type: "RESUME" });
          sync(true, false);
        }}
        onPause={(e) => {
          if (!e.currentTarget.ended) dispatch({ type: "PAUSE" });
          sync(false, false);
        }}
        // R6/R8: frames are dropped while seeking; seeked re-anchors (Rust marks the run as practice).
        onSeeking={() => sync(false, true)}
        onSeeked={(e) => sync(!e.currentTarget.paused, true)}
        onEnded={finish}
      />

      {/* R7: feedback stays in the top band; the lower-center third is reserved for lyrics. */}
      {perf && overlay !== "hidden" && live && (
        <div className="pointer-events-none absolute inset-x-8 top-6 flex items-start justify-between gap-6">
          {overlay === "full" ? (
            <div className="w-[min(28rem,50%)] rounded-lg bg-bg/70 p-4 backdrop-blur">
              <PitchIndicator feedback={tick?.feedback ?? null} />
            </div>
          ) : (
            <span />
          )}
          <div className="rounded-lg bg-bg/70 px-6 py-3 backdrop-blur">
            <ScoreBadge score={tick?.feedback?.runningScore ?? 0} competitive={!practice} />
          </div>
        </div>
      )}

      {/* SPEC-021 R9: notes between the feedback band and the center (explicit width: a canvas does not stretch between left/right;
          at least 8.5rem down: clear of the score panel on wide screens and with Texto grande, Q8); the lyrics in the lower-center third. */}
      {perf && live && lane.ref && (
        <NoteLane
          video={video}
          notes={lane.ref.notes}
          offsetMs={lane.ref.offsetMs}
          live={liveTick}
          overlay={overlay}
          className="pointer-events-none absolute inset-x-8 top-[max(22%,8.5rem)] h-[22%] w-[calc(100%-4rem)] bg-bg/80! short:top-[6.5rem] short:h-[20%]"
        />
      )}
      {perf && live && (
        // T-022-26: on a short window the lyrics sit at the bottom with the current line only, clear of the lane.
        <LyricsLine
          video={video}
          lines={lane.lines}
          overlay={overlay}
          // T-022-32: there the controls bar (when shown: mouse moved, or paused) would sit on top of it; raising it would
          // cover the lane again, so on a short window it steps aside while the bar is up.
          className={`pointer-events-none absolute inset-x-8 bottom-36 text-center short:bottom-2 short:py-2 short:[&>p]:text-xl! short:[&>p+p]:hidden ${showControls ? "short:invisible" : ""}`}
        />
      )}

      {/* SPEC-004 R9 */}
      <div role="status" className="pointer-events-none absolute top-28 left-1/2 -translate-x-1/2">
        {leak && live && (
          <p className="rounded-md border border-warning/50 bg-bg/85 px-5 py-3 font-semibold text-warning">
            O microfone está captando a música — use fones de ouvido.
          </p>
        )}
      </div>

      {state.status === "countdown" && (
        <p aria-live="assertive" className="absolute font-display text-[12rem] font-bold text-fg drop-shadow-lg">
          <span key={state.remaining} className="inline-block animate-enter">
            {state.remaining}
          </span>
        </p>
      )}

      {live && !remote && (
        <div
          className={`absolute inset-x-0 bottom-0 flex flex-col gap-3 bg-linear-to-t from-bg/90 to-transparent px-8 pt-16 pb-6 transition-opacity duration-(--duration-base) ${showControls ? "opacity-100" : "pointer-events-none opacity-0"}`}
        >
          {/* Unvalidated lyrics: reason === lyricsReason (live.rs), shown once below. */}
          {state.status === "paused" && perf && !perf.competitive && perf.reason && perf.reason !== perf.lyricsReason && (
            <p className="self-start rounded-md bg-bg/80 px-4 py-2 text-warning">{perf.reason}</p>
          )}
          {state.status === "paused" && leakPending && <div className="self-start">{leakShortcut}</div>}
          {perf?.lyricsReason && <p className="self-start rounded-md bg-bg/80 px-4 py-2 text-sm text-muted">{perf.lyricsReason}</p>}
          <div className="flex items-center gap-4 tabular-nums">
            <span className="text-sm">{clock(time)}</span>
            <input
              type="range"
              aria-label="Posição na música"
              aria-valuetext={`${clock(time)} de ${clock(durationS)}`}
              min={0}
              max={durationS}
              step={1}
              value={Math.min(time, durationS)}
              onChange={(e) => requestSeek(Number(e.currentTarget.value))}
              className="h-12 flex-1 cursor-pointer"
            />
            <span className="text-sm text-muted">{clock(durationS)}</span>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <Button variant="primary" onClick={togglePause} autoFocus={state.status === "paused"}>
              {state.status === "playing" ? "Pausar (Espaço)" : "Continuar (Espaço)"}
            </Button>
            <label className="flex items-center gap-3 px-2">
              <span className="text-sm text-muted">Volume</span>
              <input
                type="range"
                min={0}
                max={1}
                step={VOLUME_STEP}
                value={volume}
                aria-valuetext={`${Math.round(volume * 100)}%`}
                onChange={(e) => changeVolume(Number(e.currentTarget.value))}
                className="h-12 w-32 cursor-pointer"
              />
            </label>
            {guide.available && (
              <label className="flex items-center gap-3 px-2">
                <span className="text-sm text-muted">Voz guia (G)</span>
                <input
                  type="range"
                  min={0}
                  max={1}
                  step={VOLUME_STEP}
                  value={guideVolume}
                  aria-valuetext={`${Math.round(guideVolume * 100)}%`}
                  onChange={(e) => changeGuide(Number(e.currentTarget.value))}
                  className="h-12 w-32 cursor-pointer"
                />
              </label>
            )}
            {guide.failed && <span className="text-sm text-warning">{GUIDE_FAILED}</span>}
            {practice && <Badge tone="warning">Treino — fora do ranking</Badge>}
            {lyricsOn && <Badge tone="info">Modo letra</Badge>}
            <span className="flex-1" />
            <Button variant="ghost" onClick={cycleOverlay}>
              Painel: {overlayText[overlay]} (H)
            </Button>
            <Button variant="ghost" onClick={fullscreen}>
              Tela cheia (F)
            </Button>
            <Button variant="ghost" onClick={requestExit}>
              Sair (Esc)
            </Button>
          </div>
        </div>
      )}

      {(state.status === "loading" || state.status === "ready" || state.status === "error") && (
        <div className="absolute inset-0 grid place-items-center bg-bg/80 backdrop-blur-sm">
          <div className="flex max-w-xl flex-col items-center gap-6 text-center">
            <h2 className="font-display text-4xl font-bold">{song.title}</h2>
            {state.status === "loading" && <LoadingState label="Carregando vídeo…" />}
            {state.status === "ready" && remote && <LoadingState label="Começando…" />}
            {state.status === "ready" && !remote && (
              <>
                {refShortcut}
                {leakPending && leakShortcut}
                <Button variant="primary" size="lg" autoFocus onClick={start}>
                  {leakPending || refShortcut ? "Começar como treino" : "Começar"}
                </Button>
                {/* UX-15: the keyboard shortcuts, said once before singing. */}
                <p className="text-sm text-muted">Espaço pausa · ← → pulam 5 s · ↑ ↓ volume · H painel · F tela cheia · Esc sai</p>
              </>
            )}
            {state.status === "error" && (
              <p role="alert" className="text-danger">
                {state.message}
              </p>
            )}
            {!remote && (
              <Button variant="ghost" onClick={back}>
                Sair (Esc)
              </Button>
            )}
          </div>
        </div>
      )}

      {analysis != null && (
        <div className="absolute inset-0 grid place-items-center bg-bg/90 backdrop-blur-sm">
          <div role="status" className="flex w-[min(32rem,90%)] flex-col items-center gap-6 text-center">
            <h2 className="font-display text-4xl font-bold">Analisando a letra…</h2>
            <Progress label="Análise da letra" value={analysis} />
            <p className="text-muted">Conferindo as palavras que você cantou. Isso leva alguns segundos.</p>
            {/* Rust cancels the analysis and stores the run with the pitch score only (lyricsReason says why). */}
            {skippable && !remote && (
              <Button variant="secondary" onClick={() => abortPerformance().catch(warn("abort_performance"))}>
                Pular análise da letra
              </Button>
            )}
          </div>
        </div>
      )}

      <Dialog open={pendingGuide != null} onClose={() => setPendingGuide(null)} title="Ligar a voz guia?">
        <p className="mb-6 text-muted">Com a voz guia, esta vez vira treino e não entra no ranking.</p>
        <div className="flex justify-end gap-3">
          <Button variant="ghost" onClick={() => setPendingGuide(null)}>
            Continuar valendo
          </Button>
          <Button variant="primary" onClick={confirmGuide}>
            Ligar e virar treino
          </Button>
        </div>
      </Dialog>

      <Dialog open={confirmExit != null} onClose={keepSinging} title="Sair sem salvar?">
        <p className="mb-6 text-muted">Se sair agora, esta apresentação é descartada: não fica nota nem histórico.</p>
        <div className="flex justify-end gap-3">
          <Button variant="ghost" onClick={keepSinging}>
            Continuar cantando
          </Button>
          <Button variant="danger" onClick={leave}>
            Sair sem salvar
          </Button>
        </div>
      </Dialog>

      <Dialog open={pendingSeek != null} onClose={() => setPendingSeek(null)} title="Pular trecho?">
        <p className="mb-6 text-muted">
          Avançar ou voltar a música transforma esta apresentação em <strong className="text-fg">treino</strong>: a nota não entra
          no ranking.
        </p>
        <div className="flex justify-end gap-3">
          <Button variant="ghost" onClick={() => setPendingSeek(null)}>
            Continuar valendo
          </Button>
          <Button variant="primary" onClick={confirmSeek}>
            Pular e virar treino
          </Button>
        </div>
      </Dialog>
    </div>
  );
}
