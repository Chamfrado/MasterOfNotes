// SPEC-020: the guide vocal outside the Player: the "Voz guia" slider (reference adjustment), "Preparar voz guia"
// for songs without one, and the song page card with "Apagar voz guia".
import { useEffect, useRef, useState, type RefObject } from "react";
import {
  cancelGenerateReference,
  deleteGuideVocal,
  prepareGuideVocal,
  type GuideVocalProgress,
  type Song,
} from "../lib/ipc";
import { useNav } from "../nav";
import { TV_STOPPED_JOB, useTv } from "../tv/remote";
import { GUIDE_FAILED, useGuideVocal } from "../player/guide";
import { warn } from "../player/sync";
import { withSongAudio } from "../songAudio";
import { Badge, Button, Card, Progress, errorMessage, useToast } from "./ui";

type Stage = "extracting" | GuideVocalProgress["stage"];
const stageText: Record<Stage, string> = {
  extracting: "Extraindo o áudio",
  download: "Baixando o vídeo de novo",
  decode: "Lendo o áudio",
  separate: "Separando a voz",
  encode: "Gravando a voz guia",
};
const codeOf = (e: unknown) => (e as { code?: unknown } | null)?.code;

type PrepareState = { step: "idle" } | { step: "working"; stage: Stage; fraction?: number } | { step: "failed"; reason: string; toolsMissing: boolean };

/**
 * R3: "Preparar voz guia". Library songs upload the video's audio (as "Gerar automaticamente"); YouTube songs pass no
 * token (Rust downloads the source again). Progress per stage; "Cancelar" and leaving the screen cancel.
 * Off while the TV is singing (SPEC-021 R8: it would compete for the CPU); one already running is cancelled (Q10).
 */
export function PrepareGuideVocal({ song, onPrepared }: { song: Song; onPrepared: (s: Song) => void }) {
  const { navigate } = useNav();
  const blocked = useTv().busy;
  const [state, setState] = useState<PrepareState>({ step: "idle" });
  const job = useRef<{ abort: AbortController; started: boolean } | null>(null);

  const stop = () => {
    const j = job.current;
    if (!j) return;
    job.current = null;
    j.abort.abort(); // skips the decode/upload
    if (j.started) cancelGenerateReference().catch(warn("cancel_generate_reference")); // one cancel flag for every AnalysisState job
  };
  useEffect(() => () => stop(), []);
  useEffect(() => {
    if (!blocked || !job.current) return;
    stop();
    setState({ step: "failed", reason: TV_STOPPED_JOB, toolsMissing: false });
  }, [blocked]);

  const begin = async () => {
    const j = { abort: new AbortController(), started: false };
    job.current = j;
    const onProgress = (p: GuideVocalProgress) => {
      if (job.current === j) setState({ step: "working", stage: p.stage, fraction: p.fraction });
    };
    const run = (token: string | null) => {
      j.started = true;
      setState({ step: "working", stage: token ? "separate" : "download", fraction: 0 });
      return prepareGuideVocal(song.id, token, onProgress);
    };
    setState({ step: "working", stage: song.sourceUrl ? "download" : "extracting" });
    try {
      const updated = song.sourceUrl
        ? await run(null)
        : await withSongAudio(song, run, { signal: j.abort.signal, onExtract: () => setState({ step: "working", stage: "extracting" }) });
      if (job.current !== j) return; // cancelled meanwhile
      job.current = null;
      setState({ step: "idle" });
      onPrepared(updated);
    } catch (e) {
      if (job.current !== j) return; // cancelled: already back to idle
      job.current = null;
      setState({ step: "failed", reason: errorMessage(e), toolsMissing: codeOf(e) === "tools_not_installed" });
    }
  };

  const working = state.step === "working";
  return (
    <div className="flex flex-col gap-3">
      <div role="status" className="flex flex-col gap-2">
        {working && (
          <>
            <p className="font-semibold">{stageText[state.stage]}…</p>
            <Progress label="Preparo da voz guia" value={state.fraction} />
          </>
        )}
        {state.step === "failed" && <p className="text-danger">{state.reason}</p>}
      </div>
      {blocked && !working && <p className="text-sm text-warning">{blocked}</p>}
      <div className="flex flex-wrap gap-3">
        {working ? (
          <Button
            variant="ghost"
            onClick={() => {
              stop();
              setState({ step: "idle" });
            }}
          >
            Cancelar
          </Button>
        ) : (
          <Button onClick={begin} disabled={!!blocked}>
            {state.step === "failed" ? "Tentar de novo" : "Preparar voz guia"}
          </Button>
        )}
        {state.step === "failed" && state.toolsMissing && (
          <Button variant="secondary" onClick={() => navigate({ name: "settings", section: "youtube" })}>
            Instalar as ferramentas
          </Button>
        )}
      </div>
    </div>
  );
}

/** R6: "Voz guia" (local, starts at 50%) under a reference video; without a guide vocal, "Preparar voz guia". */
export function GuideVocalControl({ video, song }: { video: RefObject<HTMLVideoElement | null>; song: Song }) {
  const [current, setCurrent] = useState(song);
  const [volume, setVolume] = useState(0.5);
  const guide = useGuideVocal(video, current, volume);
  if (current.guideOffsetMs == null)
    return (
      <div className="flex flex-col gap-2">
        <p className="text-sm text-muted">Ouça a voz original junto com o vídeo para ver onde o cantor entra.</p>
        <PrepareGuideVocal song={current} onPrepared={setCurrent} />
      </div>
    );
  if (guide.failed) return <p className="text-sm text-warning">{GUIDE_FAILED}</p>;
  return (
    <label className="flex items-center gap-3">
      <span className="text-sm text-muted">Voz guia</span>
      <input
        type="range"
        min={0}
        max={1}
        step={0.05}
        value={volume}
        disabled={!guide.available}
        aria-valuetext={`${Math.round(volume * 100)}%`}
        onChange={(e) => setVolume(Number(e.currentTarget.value))}
        className="h-12 w-40 cursor-pointer"
      />
    </label>
  );
}

/** Song page (R4): has one → "Apagar voz guia"; otherwise "Preparar voz guia". */
export function GuideVocalCard({ song, onSong }: { song: Song; onSong: (s: Song) => void }) {
  const toast = useToast();
  const [deleting, setDeleting] = useState(false);
  const has = song.guideOffsetMs != null;
  const remove = async () => {
    setDeleting(true);
    try {
      await deleteGuideVocal(song.id);
      onSong({ ...song, guideOffsetMs: null });
      toast("Voz guia apagada.");
    } catch (e) {
      toast(errorMessage(e), "error");
    } finally {
      setDeleting(false);
    }
  };
  return (
    <Card role="region" aria-label="Voz guia" className="flex flex-col items-start gap-3">
      <div className="flex w-full items-center justify-between gap-3">
        <h2 className="font-display text-2xl font-semibold">Voz guia</h2>
        <Badge tone={has ? "success" : "neutral"}>{has ? "Pronta" : "Sem voz guia"}</Badge>
      </div>
      <p className="text-muted">
        A voz original da música, separada do vídeo e guardada só neste computador. Ao cantar, ligar a voz guia faz a vez valer
        como treino.
      </p>
      {has ? (
        <Button variant="danger" disabled={deleting} onClick={remove}>
          Apagar voz guia
        </Button>
      ) : (
        <PrepareGuideVocal song={song} onPrepared={onSong} />
      )}
    </Card>
  );
}
