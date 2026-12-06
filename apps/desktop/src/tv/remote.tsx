// SPEC-021 R8: the main window as the TV's remote control: TV state for every screen (useTv), the fixed remote bar,
// and Ajustes → "Tela da TV".
import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { ScoreBadge } from "../components/game";
import { Button, Card, Dialog, errorMessage, useToast } from "../components/ui";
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

export interface Tv {
  open: boolean;
  status: TvStatus | null;
  /** Why mic- or CPU-heavy actions are off right now (the TV is singing), else null. */
  busy: string | null;
  openTv: () => Promise<void>;
  closeTv: () => Promise<void>;
  send: (c: TvCommand) => void;
}
const closedTv: Tv = { open: false, status: null, busy: null, openTv: async () => {}, closeTv: async () => {}, send: () => {} };
const TvContext = createContext<Tv>(closedTv);
export const useTv = () => useContext(TvContext);

const SINGING: TvStatus["phase"][] = ["countdown", "playing", "paused", "analyzing"];

export function TvProvider({ children }: { children: ReactNode }) {
  const toast = useToast();
  const [open, setOpen] = useState(false);
  const [status, setStatus] = useState<TvStatus | null>(null);
  const singing = open && status != null && SINGING.includes(status.phase);
  const singingRef = useRef(singing);
  singingRef.current = singing;

  useEffect(() => {
    tvWindowOpen().then(setOpen, warn("tv_window_open"));
    const offs = [
      onTvStatus((s) => {
        setOpen(true);
        setStatus(s);
      }),
      onTvClosed(() => {
        if (singingRef.current) toast(TV_CLOSED, "error");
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

  return <TvContext.Provider value={{ open, status, busy: singing ? TV_BUSY : null, openTv, closeTv, send }}>{children}</TvContext.Provider>;
}

const phaseText: Record<TvStatus["phase"], string> = {
  between: "Entre músicas",
  countdown: "Começando",
  playing: "Tocando",
  paused: "Pausado",
  analyzing: "Analisando a letra…",
  result: "Resultado",
};

/** R8: fixed at the bottom while the TV is not between songs; the notebook keeps navigating freely. */
export function RemoteBar() {
  const { open, status, send } = useTv();
  const [songs, setSongs] = useState<Song[]>([]);
  const [pendingGuide, setPendingGuide] = useState<number | null>(null);
  const songId = status?.songId ?? null;
  useEffect(() => {
    if (songId && !songs.some((s) => s.id === songId)) listSongs().then(setSongs, warn("list_songs"));
  }, [songId]);
  if (!open || !status || status.phase === "between") return null;
  const song = songs.find((s) => s.id === songId);
  const live = status.phase === "playing" || status.phase === "paused";
  const changeGuide = (value: number) => {
    // SPEC-020 R7 on the remote: the first raise of a competitive run asks first.
    if (value > 0 && status.competitive && status.guideVolume === 0) setPendingGuide(value);
    else send({ type: "volume", guide: value });
  };
  const title = song?.title ?? "Música";
  return (
    <section aria-label="Controle da TV" className="fixed inset-x-0 bottom-0 z-40 border-t border-line bg-surface/95 px-6 py-3 shadow-card backdrop-blur">
      <div className="mx-auto flex max-w-7xl flex-wrap items-center gap-3">
        <p role="status" className="min-w-48 flex-1">
          <span className="font-semibold">Na TV: {title}</span>{" "}
          <span className="text-muted">
            — {phaseText[status.phase]}
            {live && ` ${clock(status.timeMs / 1000)}${status.durationMs ? ` de ${clock(status.durationMs / 1000)}` : ""}`}
          </span>
          {!status.competitive && status.reason && <span className="block text-sm text-warning">{status.reason}</span>}
        </p>
        {status.score != null && <ScoreBadge score={status.score} competitive={status.competitive} />}
        {live && (
          <>
            <Button variant="primary" onClick={() => send({ type: status.phase === "playing" ? "pause" : "resume" })}>
              {status.phase === "playing" ? "Pausar" : "Continuar"}
            </Button>
            <label className="flex items-center gap-2">
              <span className="text-sm text-muted">Volume</span>
              <input
                type="range"
                min={0}
                max={1}
                step={0.05}
                value={status.videoVolume}
                aria-valuetext={`${Math.round(status.videoVolume * 100)}%`}
                onChange={(e) => send({ type: "volume", video: Number(e.currentTarget.value) })}
                className="h-12 w-28 cursor-pointer"
              />
            </label>
            {song?.guideOffsetMs != null && (
              <label className="flex items-center gap-2">
                <span className="text-sm text-muted">Voz guia</span>
                <input
                  type="range"
                  min={0}
                  max={1}
                  step={0.05}
                  value={status.guideVolume}
                  aria-valuetext={`${Math.round(status.guideVolume * 100)}%`}
                  onChange={(e) => changeGuide(Number(e.currentTarget.value))}
                  className="h-12 w-28 cursor-pointer"
                />
              </label>
            )}
            <Button onClick={() => send({ type: "overlay" })}>Painel</Button>
            <Button onClick={() => send({ type: "end" })}>Encerrar</Button>
            <Button onClick={() => send({ type: "skip" })}>Pular</Button>
          </>
        )}
        {status.phase === "analyzing" && <Button onClick={() => send({ type: "skipLyricsAnalysis" })}>Pular análise da letra</Button>}
        {status.phase !== "analyzing" && (
          <Button variant="ghost" onClick={() => send({ type: "exit" })}>
            Sair
          </Button>
        )}
      </div>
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
