// SPEC-021 R8: the main window as the TV's remote control: TV state for every screen (useTv), the fixed remote bar,
// and Ajustes → "Tela da TV".
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { ScoreBadge } from "../components/game";
import { Button, Card, Dialog, errorMessage, focusLost, useToast } from "../components/ui";
import {
  closeTvWindow,
  listSongs,
  onAudioError,
  onTvClosed,
  onTvStatus,
  openTvWindow,
  sendTvCommand,
  tvWindowOpen,
  type Song,
  type TvCommand,
  type TvStatus,
} from "../lib/ipc";
import { clock } from "../screens/Player";
import { warn } from "../player/sync";

export const TV_BUSY = "A TV está cantando agora: espere a música acabar ou encerre pela barra da TV.";
export const TV_CLOSED = "A tela da TV foi fechada; a música foi interrompida.";
/** Q10: a voice job (separation/ffmpeg/recognition) running when the TV starts singing is cancelled (SPEC-021 R8). */
export const TV_STOPPED_JOB = "A TV começou a cantar, então o preparo foi cancelado para a música não travar. Tente de novo entre as músicas."; // MSG-47

export interface Tv {
  open: boolean;
  /** Why mic- or CPU-heavy actions are off right now (the TV is singing, showing a result or about to start), else null. */
  busy: string | null;
  /** The remote bar is up (the TV is not between songs). */
  bar: boolean;
  openTv: () => Promise<void>;
  closeTv: () => Promise<void>;
  send: (c: TvCommand) => void;
}
const closedTv: Tv = { open: false, busy: null, bar: false, openTv: async () => {}, closeTv: async () => {}, send: () => {} };
const TvContext = createContext<Tv>(closedTv);
/** Changes only on open/close and phase changes: screens read this one. */
export const useTv = () => useContext(TvContext);
const TvStatusContext = createContext<TvStatus | null>(null);
/** The TV's ~4 Hz status (Q17a: only the remote bar re-renders with it, not the whole screen). */
export const useTvStatus = () => useContext(TvStatusContext);

const SINGING: TvStatus["phase"][] = ["countdown", "playing", "paused", "analyzing"];
/** Q1: busy unless the TV is between songs with nothing about to start (a result can lead to the next queue item). */
const occupied = (s: TvStatus) => s.phase !== "between" || s.countdownS != null;

export function TvProvider({ children }: { children: ReactNode }) {
  const toast = useToast();
  const [open, setOpen] = useState(false);
  const [status, setStatus] = useState<TvStatus | null>(null);
  const singing = open && status != null && SINGING.includes(status.phase);
  const singingRef = useRef(singing);
  singingRef.current = singing;
  const last = useRef<TvStatus | null>(null);

  useEffect(() => {
    tvWindowOpen().then(setOpen, warn("tv_window_open"));
    const offs = [
      onTvStatus((s) => {
        // Q9 (Law 13): the TV failed to start (codec, mic, busy run…) and went back between songs: say it here too.
        const prev = last.current;
        if (s.phase === "between" && s.reason && (prev?.phase !== "between" || prev.reason !== s.reason)) toast(s.reason, "error");
        last.current = s;
        setOpen(true);
        setStatus(s);
      }),
      onTvClosed(() => {
        if (singingRef.current) toast(TV_CLOSED, "error");
        last.current = null;
        setOpen(false);
        setStatus(null);
      }),
      // R8: a mic failure during the TV's run shows here too (the TV shows it on its screen).
      onAudioError((e) => {
        if (singingRef.current) toast(errorMessage(e), "error");
      }),
    ];
    return () => offs.forEach((o) => void o.then((u) => u(), () => {}));
  }, [toast]);

  const openTv = useCallback(async () => {
    await openTvWindow();
    setOpen(true);
  }, []);
  const closeTv = useCallback(async () => {
    await closeTvWindow();
    setOpen(false);
    setStatus(null);
  }, []);
  const send = useCallback((c: TvCommand) => void sendTvCommand(c).catch(warn("tv://command")), []);

  const busy = open && status != null && occupied(status) ? TV_BUSY : null;
  const bar = busy != null; // also during the countdown to the next queue item ("Sair" cancels it)
  const tv = useMemo<Tv>(() => ({ open, busy, bar, openTv, closeTv, send }), [open, busy, bar, openTv, closeTv, send]);
  return (
    <TvContext.Provider value={tv}>
      <TvStatusContext.Provider value={open ? status : null}>{children}</TvStatusContext.Provider>
    </TvContext.Provider>
  );
}

const phaseText: Record<TvStatus["phase"], string> = {
  between: "Entre músicas",
  countdown: "Começando",
  playing: "Tocando",
  paused: "Pausado",
  analyzing: "Analisando a letra…",
  result: "Resultado",
};

/** A11Y-401: the bar's real height in --tv-bar (scroll padding and the page's bottom padding), while it is mounted. */
function useBarHeight() {
  const observer = useRef<ResizeObserver | null>(null);
  return useCallback((el: HTMLElement | null) => {
    observer.current?.disconnect();
    const root = document.documentElement.style;
    if (!el) return root.removeProperty("--tv-bar");
    const set = () => root.setProperty("--tv-bar", `${el.offsetHeight}px`);
    set();
    if (typeof ResizeObserver === "undefined") return; // jsdom
    observer.current = new ResizeObserver(set);
    observer.current.observe(el);
  }, []);
}


/** R8: fixed at the bottom while the TV is not between songs; the notebook keeps navigating freely. */
export function RemoteBar() {
  const { open, send } = useTv();
  const status = useTvStatus();
  const [songs, setSongs] = useState<Song[]>([]);
  const [pendingGuide, setPendingGuide] = useState<number | null>(null);
  // UX-03: "Pular"/"Sair" mid-song discard the run: ask first, with the song paused meanwhile.
  const [discard, setDiscard] = useState<{ cmd: "skip" | "exit"; resume: boolean } | null>(null);
  const songId = status?.songId ?? null;
  useEffect(() => {
    if (songId && !songs.some((s) => s.id === songId)) listSongs().then(setSongs, warn("list_songs"));
  }, [songId]);
  const measure = useBarHeight();

  // A11Y-402: the focused button went away with a phase change (Encerrar → result, Sair/Pular → no bar): keep the
  // keyboard on the bar's first remaining button, or on the page when the bar is gone, instead of <body>.
  const bar = useRef<HTMLElement | null>(null);
  const focusWasHere = useRef(false);
  const shown = open && status != null && (status.phase !== "between" || status.countdownS != null);
  useEffect(() => {
    if (!focusWasHere.current || !focusLost()) return;
    const target = shown ? bar.current?.querySelector<HTMLElement>("button, input") : document.querySelector<HTMLElement>("main");
    target?.focus();
    if (!shown) focusWasHere.current = false;
  }, [shown, status?.phase]);
  const attach = useCallback(
    (el: HTMLElement | null) => {
      bar.current = el;
      measure(el);
    },
    [measure],
  );
  const track = {
    ref: attach,
    onFocus: () => (focusWasHere.current = true),
    // A focus that moves elsewhere leaves the bar; a removed button gives no target (relatedTarget null) and stays "here".
    onBlur: (e: React.FocusEvent) => {
      if (e.relatedTarget && !bar.current?.contains(e.relatedTarget as Node)) focusWasHere.current = false;
    },
  };
  if (!open || !status || !shown) return null;
  if (status.phase === "between")
    return (
      <section {...track} aria-label="Controle da TV" className="fixed inset-x-0 bottom-0 z-40 border-t border-line bg-surface/95 px-6 py-3 shadow-card backdrop-blur">
        <div className="mx-auto flex max-w-7xl flex-wrap items-center gap-3">
          <div className="min-w-48 flex-1">
            <p role="status" className="font-semibold">
              Na TV: a próxima música da fila vai começar sozinha
            </p>
            <p className="text-sm text-muted tabular-nums">Em {status.countdownS} s</p>
          </div>
          <Button variant="ghost" onClick={() => send({ type: "exit" })}>
            Sair
          </Button>
        </div>
      </section>
    );
  const song = songs.find((s) => s.id === songId);
  const live = status.phase === "playing" || status.phase === "paused";
  const changeGuide = (value: number) => {
    // SPEC-020 R7 on the remote: the first raise of a competitive run asks first.
    if (value > 0 && status.competitive && status.guideVolume === 0) setPendingGuide(value);
    else send({ type: "volume", guide: value });
  };
  const title = song?.title ?? "Música";
  const askDiscard = (cmd: "skip" | "exit") => {
    if (!live) return send({ type: cmd });
    const resume = status.phase === "playing";
    if (resume) send({ type: "pause" });
    setDiscard({ cmd, resume });
  };
  const keepSinging = () => {
    if (discard?.resume) send({ type: "resume" });
    setDiscard(null);
  };
  return (
    <section {...track} aria-label="Controle da TV" className="fixed inset-x-0 bottom-0 z-40 border-t border-line bg-surface/95 px-6 py-3 shadow-card backdrop-blur">
      <div className="mx-auto flex max-w-7xl flex-wrap items-center gap-3">
        <div className="min-w-48 flex-1">
          {/* Q4 (Law 16): the live region announces song, phase and training reason only, never the clock. */}
          <p role="status">
            <span className="font-semibold">Na TV: {title}</span> <span className="text-muted">— {phaseText[status.phase]}</span>
            {!status.competitive && status.reason && <span className="block text-sm text-warning">{status.reason}</span>}
          </p>
          {live && (
            <p className="text-sm text-muted tabular-nums">
              {clock(status.timeMs / 1000)}
              {status.durationMs ? ` de ${clock(status.durationMs / 1000)}` : ""}
            </p>
          )}
        </div>
        {status.score != null && <ScoreBadge score={status.score} competitive={status.competitive} />}
        {live && (
          <>
            <Button variant="primary" onClick={() => send({ type: status.phase === "playing" ? "pause" : "resume" })}>
              {status.phase === "playing" ? "Pausar" : "Continuar"}
            </Button>
            <RemoteSlider label="Volume" value={status.videoVolume} onChange={(v) => send({ type: "volume", video: v })} />
            {song?.guideOffsetMs != null && <RemoteSlider label="Voz guia" value={status.guideVolume} onChange={changeGuide} />}
            <Button onClick={() => send({ type: "overlay" })}>Painel</Button>
            <Button onClick={() => send({ type: "end" })}>Terminar e ver a nota</Button>
            <Button onClick={() => askDiscard("skip")}>Pular (sem nota)</Button>
          </>
        )}
        {status.phase === "analyzing" && <Button onClick={() => send({ type: "skipLyricsAnalysis" })}>Pular análise da letra</Button>}
        {status.phase !== "analyzing" && (
          <Button variant="ghost" onClick={() => askDiscard("exit")}>
            {live ? "Sair (sem nota)" : "Sair"}
          </Button>
        )}
      </div>
      <Dialog open={discard != null} onClose={keepSinging} title={discard?.cmd === "skip" ? "Pular sem salvar?" : "Sair sem salvar?"}>
        <p className="mb-6 text-muted">
          {discard?.cmd === "skip"
            ? "Esta apresentação é descartada (não fica nota nem histórico) e a fila passa para a próxima música."
            : "Esta apresentação é descartada: não fica nota nem histórico."}
        </p>
        <div className="flex justify-end gap-3">
          <Button variant="ghost" onClick={keepSinging}>
            Continuar cantando
          </Button>
          <Button
            variant="danger"
            onClick={() => {
              if (discard) send({ type: discard.cmd });
              setDiscard(null);
            }}
          >
            {discard?.cmd === "skip" ? "Pular sem salvar" : "Sair sem salvar"}
          </Button>
        </div>
      </Dialog>
      <Dialog open={pendingGuide != null} onClose={() => setPendingGuide(null)} title="Ligar a voz guia?">
        <p className="mb-6 text-muted">Com a voz guia, esta vez vira treino e não entra no ranking.</p>
        <div className="flex justify-end gap-3">
          <Button variant="ghost" onClick={() => setPendingGuide(null)}>
            Continuar valendo
          </Button>
          <Button
            variant="primary"
            onClick={() => {
              if (pendingGuide != null) send({ type: "volume", guide: pendingGuide });
              setPendingGuide(null);
            }}
          >
            Ligar e virar treino
          </Button>
        </div>
      </Dialog>
    </section>
  );
}

/**
 * Q5: a slider over the TV's (≤ 250 ms late) status keeps the dragged value locally until the status catches up
 * (or focus leaves, e.g. the guide confirmation dialog), so it neither flickers nor steps from a stale value.
 */
function RemoteSlider({ label, value, onChange }: { label: string; value: number; onChange: (v: number) => void }) {
  const [drag, setDrag] = useState<number | null>(null);
  useEffect(() => {
    if (drag != null && Math.abs(drag - value) < 1e-6) setDrag(null);
  }, [value]);
  const shown = drag ?? value;
  return (
    <label className="flex items-center gap-2">
      <span className="text-sm text-muted">{label}</span>
      <input
        type="range"
        min={0}
        max={1}
        step={0.05}
        value={shown}
        aria-valuetext={`${Math.round(shown * 100)}%`}
        onChange={(e) => {
          const v = Number(e.currentTarget.value);
          setDrag(v);
          onChange(v);
        }}
        onBlur={() => setDrag(null)}
        className="h-12 w-28 cursor-pointer"
      />
    </label>
  );
}

/** R1: Ajustes → "Tela da TV" (open/close; one monitor = Rust's single_monitor message). */
export function TvSettings() {
  const { open, openTv, closeTv } = useTv();
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const run = async (fn: () => Promise<void>) => {
    setBusy(true);
    setError(null);
    try {
      await fn();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Card role="region" aria-label="Tela da TV" className="flex flex-col gap-4">
      <h2 className="font-display text-2xl font-semibold">Tela da TV</h2>
      <p className="text-muted">
        Com a TV ligada como tela estendida, o jogo (vídeo, notas, letra, fila e placar) vai para ela, e este computador vira o
        controle: dá para navegar, pôr músicas na fila e controlar a música pela barra de baixo.
      </p>
      <div role="status">{error && <p className="text-danger">{error}</p>}</div>
      <div className="flex flex-wrap gap-3">
        {open ? (
          <Button disabled={busy} onClick={() => run(closeTv)}>
            Fechar a tela da TV
          </Button>
        ) : (
          <Button variant="primary" disabled={busy} onClick={() => run(openTv)}>
            Abrir na TV
          </Button>
        )}
      </div>
    </Card>
  );
}
