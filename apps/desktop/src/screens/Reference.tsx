// SPEC-005 T-005-04: import (.mid/.midi/.json), pick the MIDI track, align the offset over the video, validate.
// T-005-07 (R8, ADR-0004 A): or sing the melody over the video; Rust keeps only the detected notes.
// T-012-04 (SPEC-012): or generate it from the video's own voice (third-party model), and auto-align the offset.
import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useRef, useState } from "react";
import { MicMeter, formatMB } from "../components/game";
import { Badge, Button, Card, Dialog, ErrorState, LoadingState, Progress, Slider, PICKER_FAILED, errorMessage, pluginFailed, useToast } from "../components/ui";
import {
  abortPerformance,
  autoAlignReference,
  cancelGenerateReference,
  finishPerformance,
  generateReference,
  getReference,
  getSettings,
  importReference,
  listKnownSeparationModels,
  listMidiTracks,
  listSongs,
  setReferenceNotes,
  setReferenceOffset,
  setReferenceStatus,
  startPerformance,
  syncPerformance,
  videoSrc,
  type AlignProposal,
  type AutoReferenceStage,
  type MelodyReference,
  type MicFrame,
  type MidiTrackInfo,
  type RefNote,
  type Song,
} from "../lib/ipc";
import { useNav } from "../nav";
import { useAsync } from "../useAsync";
import { ROLL_AFTER_MS, ROLL_BEFORE_MS, rollLayout, rollX } from "../player/roll";
import { MIN_REFERENCE_NOTES, deleteStretch, notesInStretch, type Stretch } from "../player/stretch";
import { clock } from "./Player";
import { startVideoSync, warn } from "../player/sync";
import { GuideVocalControl } from "../components/guide";
import { TV_STOPPED_JOB, useTv } from "../tv/remote";
import { withSongAudio } from "../songAudio";
import { formatDuration, referenceLabel } from "./Library";

const OFFSET_LIMIT_MS = 10_000; // R4
const COUNTDOWN_S = 3;
const sourceLabel: Record<MelodyReference["source"], string> = {
  midi: "MIDI",
  json: "JSON",
  manual: "Cantada",
  extracted: "Extraída",
  ultrastar: "UltraStar",
};

export function Reference({ songId }: { songId: string }) {
  const [load, reload] = useAsync(() => Promise.all([listSongs(), getReference(songId), getSettings()]), [songId]);
  return (
    <div className="flex flex-col gap-8">
      {load.status === "loading" && <LoadingState label="Carregando referência…" />}
      {load.status === "error" && <ErrorState title="Não foi possível carregar a referência" error={load.error} onRetry={reload} />}
      {load.status === "ready" &&
        (() => {
          const song = load.data[0].find((s) => s.id === songId);
          return song ? (
            <Editor song={song} initial={load.data[1]} hasModel={load.data[2].separationModel != null} />
          ) : (
            <ErrorState title="Música não encontrada" error="Ela pode ter sido removida da pasta da biblioteca." />
          );
        })()}
    </div>
  );
}

const pct = (x: number) => `${Math.round(x * 100)}%`;
const signedMs = (v: number) => `${v > 0 ? "+" : ""}${v} ms`;
/** Below this the audio has no usable melody (prepared YouTube instrumental, karaoke): no proposal is offered (T-018-15). */
const LOW_CONFIDENCE = 0.5;
const ALIGN_UNSAFE =
  "Não foi possível alinhar com segurança: o áudio desta música não tem a melodia (instrumental ou karaokê). Ajuste pelo vídeo.";
const WEAK_VOICE_DB = -10; // SPEC-012 R3 display threshold: saved, but the voice was weak (QA M2: recall ~28% near the cut)

type AlignState = { step: "extracting" | "aligning" } | { step: "proposal"; proposal: AlignProposal; before: number };

function Editor({ song: initialSong, initial, hasModel }: { song: Song; initial: MelodyReference | null; hasModel: boolean }) {
  const toast = useToast();
  const { navigate } = useNav();
  // T-022-06: saving the notes' delay can move a clip guide vocal too (Rust): reload the song for its new guideOffsetMs.
  const [song, setSong] = useState(initialSong);
  const reloadSong = () =>
    listSongs().then((l) => setSong((s) => l.find((x) => x.id === s.id) ?? s), warn("list_songs"));
  const [ref, setRef] = useState(initial);
  const [offset, setOffset] = useState(initial?.offsetMs ?? 0);
  // T-022-30: notes with stretches deleted, not saved yet (null = none); `undo` holds the earlier lists.
  const [edited, setEdited] = useState<RefNote[] | null>(null);
  const [undo, setUndo] = useState<RefNote[][]>([]);
  const [busy, setBusy] = useState(false);
  const [tracks, setTracks] = useState<{ path: string; list: MidiTrackInfo[] } | null>(null);
  const [panel, setPanel] = useState<"sing" | "generate" | null>(null);
  const [align, setAlign] = useState<AlignState | null>(null);
  const [alignHintRef, setAlignHintRef] = useState<number | null>(null); // id of an imported UltraStar not auto-aligned yet
  const [alignUnsafe, setAlignUnsafe] = useState(false); // last auto-align had too little confidence: nothing proposed
  // A prepared YouTube file is instrumental only and its extracted notes already follow the video: no auto-align.
  // ponytail: hidden until v0.4.0 aligns against the stored guide vocal; the manual offset stays.
  const canAutoAlign = !song.sourceUrl;
  const capturing = panel != null;
  const dirty = ref != null && offset !== ref.offsetMs;
  const tooFew = edited != null && edited.length < MIN_REFERENCE_NOTES;

  const run = async (fn: () => Promise<MelodyReference>, done: string) => {
    setBusy(true);
    try {
      const r = await fn();
      setRef(r);
      setOffset(r.offsetMs);
      setEdited(null); // saved (or replaced): nothing pending
      setUndo([]);
      setAlign(null); // a pending proposal no longer applies to the changed reference
      setAlignUnsafe(false);
      toast(done, "success");
    } catch (e) {
      toast(errorMessage(e), "error");
    } finally {
      setBusy(false);
    }
  };

  const done = (r: MelodyReference, message: string) => {
    setRef(r);
    setOffset(r.offsetMs);
    setEdited(null);
    setUndo([]);
    setAlign(null);
    setPanel(null);
    toast(message, "success");
  };

  // UX-06: without the model, the panel explains it in place (with "Instalar o modelo") instead of leaving the screen.
  const generate = () => setPanel("generate");

  const saveOffset = (value: number, message: string) =>
    run(async () => {
      const r = await setReferenceOffset(ref!.id, value);
      void reloadSong();
      return r;
    }, message);
  /** UX-05: one click saves a pending delay and validates. */
  const validate = (r: MelodyReference) =>
    run(
      async () => {
        let saved = false;
        try {
          if (edited) {
            await setReferenceNotes(r.id, edited); // T-022-30: the deleted stretches go first
            saved = true;
          }
          if (dirty) {
            await setReferenceOffset(r.id, offset);
            saved = true;
            void reloadSong();
          }
          return await setReferenceStatus(r.id, "validated");
        } catch (e) {
          // Failed midway (T-022-32 review): what was saved is in the database; show that, not the state before.
          if (saved) {
            const fresh = await getReference(r.songId).catch(() => null);
            if (fresh) {
              setRef(fresh);
              setOffset(fresh.offsetMs);
              setEdited(null);
              setUndo([]);
            }
          }
          throw e;
        }
      },
      `${dirty && edited ? "Atraso e notas salvos" : dirty ? "Atraso salvo" : edited ? "Notas salvas" : "Referência validada"}${dirty || edited ? " e referência validada" : ""}: as apresentações valem ranking.`,
    );

  /** T-022-30: delete the notes of a stretch (video time, with the delay shown); undoable until saved. */
  const removeStretch = (stretch: Stretch) => {
    if (!ref) return;
    const current = edited ?? ref.notes;
    setUndo((u) => [...u, current]);
    setEdited(deleteStretch(current, offset, stretch));
  };
  const undoStretch = () => {
    const previous = undo[undo.length - 1];
    setUndo((u) => u.slice(0, -1));
    setEdited(undo.length <= 1 ? null : previous);
  };

  /** R5: propose an offset; the preview uses it unsaved, the user applies or discards. */
  const autoAlign = async (r: MelodyReference) => {
    const before = offset;
    setAlignHintRef(null); // suggestion taken
    setAlignUnsafe(false);
    setAlign({ step: "aligning" });
    try {
      const proposal = await withSongAudio(
        song,
        (token) => {
          setAlign({ step: "aligning" });
          return autoAlignReference(r.id, token);
        },
        { onExtract: () => setAlign({ step: "extracting" }) },
      );
      // Checked first: the backend answers 0 here too, and "já confere" would be a lie.
      if (proposal.confidence < LOW_CONFIDENCE) {
        setAlign(null);
        setAlignUnsafe(true);
        return;
      }
      if (proposal.offsetMs === r.offsetMs) {
        setAlign(null);
        toast(`O alinhamento atual já confere (confiança ${pct(proposal.confidence)}).`, "success");
        return;
      }
      setOffset(proposal.offsetMs);
      setAlign({ step: "proposal", proposal, before });
    } catch (e) {
      setAlign(null);
      toast(errorMessage(e), "error");
    }
  };

  const doImport = (path: string, track: number | null) =>
    run(async () => {
      const r = await importReference(song.id, path, track);
      if (r.notice) toast(r.notice); // e.g. UltraStar duet: only P1 was imported (SPEC-013 R3)
      setAlignHintRef(r.source === "ultrastar" ? r.id : null);
      return r;
    }, "Referência importada. Confira o alinhamento e valide.");

  const pickFile = async () => {
    let path: string | null;
    try {
      path = await open({
        multiple: false,
        directory: false,
        title: "Escolha a referência melódica",
        filters: [{ name: "MIDI, JSON ou UltraStar (.txt)", extensions: ["mid", "midi", "json", "txt"] }],
      });
    } catch (e) {
      pluginFailed(PICKER_FAILED, toast)(e);
      return;
    }
    if (!path) return;
    if (!/\.midi?$/i.test(path)) return doImport(path, null);
    try {
      const list = (await listMidiTracks(path)).filter((t) => t.noteCount > 0);
      if (list.length === 1) await doImport(path, list[0].index);
      else setTracks({ path, list }); // R1: the user picks the vocal track
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  };

  return (
    <>
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <p className="text-muted">Referência melódica</p>
          <h1 className="font-display text-5xl font-bold">{song.title}</h1>
        </div>
        <div className="flex flex-wrap gap-3">
          {/* UX-04: with no reference yet, the choices live in the card below (first in the Tab order). */}
          {ref && (
            <>
              <Button onClick={() => navigate({ name: "player", songId: song.id })} disabled={capturing}>
                Cantar
              </Button>
              <Button onClick={() => setPanel("sing")} disabled={busy || capturing}>
                {ref.source === "manual" ? "Gravar de novo" : "Gravar cantando"}
              </Button>
              <Button onClick={generate} disabled={busy || capturing}>
                Gerar automaticamente
              </Button>
              <Button variant="secondary" onClick={pickFile} disabled={busy || capturing}>
                Importar outra
              </Button>
            </>
          )}
        </div>
      </header>

      {/* Always mounted so the warning is announced when it appears; stored with the reference, gone once validated or replaced. */}
      <div role="status">
        {!capturing && ref != null && ref.status !== "validated" && (ref.voiceLevelDb ?? 0) < WEAK_VOICE_DB && (
          <p className="text-warning">
            A voz deste vídeo está fraca: a referência pode ter ficado incompleta. Revise as notas com atenção antes de validar.
          </p>
        )}
        {/* SPEC-013 R6: UltraStar timing follows the original audio (#MP3), not the karaoke video. */}
        {!capturing && ref != null && ref.id === alignHintRef && (
          <p className="text-warning">
            Arquivos UltraStar costumam seguir o tempo da gravação original, não o deste vídeo.{" "}
            {canAutoAlign ? "Use Alinhar automaticamente antes de validar." : "Ajuste o atraso das notas pelo vídeo antes de validar."}
          </p>
        )}
      </div>

      {panel === "sing" ? (
        <SingCapture
          song={song}
          replacing={ref != null}
          onCancel={() => setPanel(null)}
          onDone={(r) => done(r, "Notas gravadas. Confira o alinhamento e valide.")}
        />
      ) : panel === "generate" && !hasModel ? (
        <Card className="flex max-w-2xl flex-col gap-4">
          <h2 className="font-display text-2xl font-semibold">Gerar automaticamente</h2>
          <NeedModel />
          <Button variant="ghost" className="self-start" onClick={() => setPanel(null)}>
            Cancelar
          </Button>
        </Card>
      ) : panel === "generate" ? (
        <AutoGenerate
          song={song}
          replacing={ref != null}
          onCancel={(wasWorking) => {
            setPanel(null);
            if (wasWorking) toast("Geração cancelada.");
          }}
          onDone={(r, elapsedMs) => {
            done(r, `Referência gerada em ${formatDuration(elapsedMs)}. Pode ter erros: confira sobre o vídeo e valide.`);
          }}
        />
      ) : !ref ? (
        <Card className="flex max-w-2xl flex-col gap-5">
          <h2 className="font-display text-2xl font-semibold">Sem referência</h2>
          <p className="text-muted">A referência é a melodia que a sua voz segue para ganhar nota. Escolha um jeito de prepará-la:</p>
          {/* UX-04: the way that works for everyone first; files are the rare case. */}
          <ul className="flex flex-col gap-4">
            <li className="flex flex-col items-start gap-2 rounded-md bg-surface-2 px-4 py-3">
              <div className="flex flex-wrap items-center gap-3">
                {hasModel && (
                  <Button variant="primary" onClick={generate} disabled={busy}>
                    Gerar automaticamente
                  </Button>
                )}
                {!hasModel && <h3 className="font-semibold">Gerar automaticamente</h3>}
                <Badge tone="accent">Recomendado</Badge>
              </div>
              <p className="text-sm text-muted">O app ouve a voz do vídeo e escreve as notas. Leva alguns minutos.</p>
              {!hasModel && <NeedModel />}
            </li>
            <li className="flex flex-col items-start gap-2 rounded-md bg-surface-2 px-4 py-3">
              <Button onClick={() => setPanel("sing")} disabled={busy}>
                Gravar cantando
              </Button>
              <p className="text-sm text-muted">Você canta a melodia uma vez, junto com o vídeo.</p>
            </li>
            <li className="flex flex-col items-start gap-2 rounded-md bg-surface-2 px-4 py-3">
              <Button onClick={pickFile} disabled={busy}>
                Importar arquivo
              </Button>
              <p className="text-sm text-muted">Se você já tem a melodia: MIDI (trilha da voz), UltraStar (.txt) ou JSON.</p>
            </li>
          </ul>
          <Button variant="ghost" className="self-start" onClick={() => navigate({ name: "player", songId: song.id })}>
            Cantar sem nota (treino)
          </Button>
        </Card>
      ) : (
        <div className="grid gap-6 xl:grid-cols-[2fr_1fr]">
          <AlignPreview song={song} notes={edited ?? ref.notes} offsetMs={offset} onDeleteStretch={busy ? undefined : removeStretch} />
          <Card className="flex flex-col gap-5">
            <div className="flex flex-wrap gap-2">
              <Badge tone={referenceLabel[ref.status].tone}>{referenceLabel[ref.status].text}</Badge>
              <Badge>{sourceLabel[ref.source]}</Badge>
              <Badge>{ref.notes.length} notas</Badge>
            </div>
            <Slider
              label="Atraso das notas"
              min={-OFFSET_LIMIT_MS}
              max={OFFSET_LIMIT_MS}
              step={10}
              value={offset}
              onChange={setOffset}
              format={signedMs}
            />
            <div role="group" aria-label="Ajuste fino do atraso" className="flex flex-wrap gap-2">
              {[-100, -10, 10, 100].map((d) => (
                <Button
                  key={d}
                  variant="ghost"
                  onClick={() => setOffset((o) => Math.max(-OFFSET_LIMIT_MS, Math.min(OFFSET_LIMIT_MS, o + d)))}
                >
                  {d > 0 ? `+${d}` : d} ms
                </Button>
              ))}
            </div>
            <p className="text-sm text-muted">Positivo atrasa as notas; negativo adianta. Salvar volta a referência para “a conferir”.</p>
            <div role="status" className="flex flex-col gap-3">
              {align?.step === "extracting" && <Progress label="Extraindo áudio do vídeo" />}
              {alignUnsafe && <p className="text-warning">{ALIGN_UNSAFE}</p>}
              {align && align.step !== "proposal" && (
                <p className="text-muted">{align.step === "extracting" ? "Extraindo áudio do vídeo…" : "Calculando o alinhamento…"}</p>
              )}
              {align?.step === "proposal" && (
                <div className="flex flex-col gap-3 rounded-md bg-surface-2 px-4 py-3">
                  <p>
                    Proposta: <strong>{signedMs(align.proposal.offsetMs)}</strong> (confiança {pct(align.proposal.confidence)}). A
                    prévia já usa esse valor.
                  </p>
                  <div className="flex flex-wrap gap-3">
                    <Button
                      variant="primary"
                      disabled={busy}
                      onClick={() => saveOffset(align.proposal.offsetMs, "Atraso aplicado. Confira e valide de novo.")}
                    >
                      Aplicar
                    </Button>
                    <Button
                      variant="ghost"
                      onClick={() => {
                        setOffset(align.before);
                        setAlign(null);
                      }}
                    >
                      Descartar
                    </Button>
                  </div>
                </div>
              )}
            </div>
            <div className="flex flex-wrap gap-3">
              <Button
                variant="primary"
                disabled={!dirty || busy}
                onClick={() => saveOffset(offset, "Atraso salvo. Confira e valide de novo.")}
              >
                Salvar atraso
              </Button>
              {dirty && align?.step !== "proposal" && (
                <Button variant="ghost" onClick={() => setOffset(ref.offsetMs)}>
                  Desfazer
                </Button>
              )}
              {canAutoAlign ? (
                <Button disabled={busy || align != null} onClick={() => autoAlign(ref)}>
                  Alinhar automaticamente
                </Button>
              ) : (
                // UX-10: say why the button is not here.
                <p className="text-sm text-muted">Músicas do YouTube já vêm alinhadas ao vídeo. Para um ajuste fino, use o atraso das notas.</p>
              )}
            </div>
            {/* T-022-30: deleted stretches wait here until saved (or undone). */}
            <div role="status" className="flex flex-col gap-3">
              {edited && (
                <div className="flex flex-col gap-3 rounded-md bg-surface-2 px-4 py-3">
                  <p>
                    {ref.notes.length - edited.length === 1 ? "1 nota apagada" : `${ref.notes.length - edited.length} notas apagadas`}, ainda não
                    salvas. Sobram {edited.length}.
                  </p>
                  {tooFew && (
                    <p className="text-sm text-warning">
                      A referência precisa de pelo menos {MIN_REFERENCE_NOTES} notas: desfaça para poder salvar.
                    </p>
                  )}
                  <div className="flex flex-wrap gap-3">
                    <Button variant="primary" disabled={busy || tooFew} onClick={() => run(() => setReferenceNotes(ref.id, edited), "Notas salvas. Confira e valide de novo.")}>
                      Salvar notas
                    </Button>
                    <Button variant="ghost" disabled={busy} onClick={undoStretch}>
                      Desfazer
                    </Button>
                  </div>
                </div>
              )}
            </div>
            <hr className="border-line" />
            <p className="text-muted">Quando as notas acompanharem a voz do vídeo, valide para liberar o ranking.</p>
            <div className="flex flex-wrap gap-3">
              <Button variant="primary" disabled={busy || tooFew || (ref.status === "validated" && !dirty && !edited)} onClick={() => validate(ref)}>
                Validar alinhamento
              </Button>
              <Button
                variant="danger"
                disabled={busy || ref.status === "invalid"}
                onClick={() => run(() => setReferenceStatus(ref.id, "invalid"), "Referência marcada como inválida.")}
              >
                Marcar inválida
              </Button>
            </div>
            <p className="text-sm text-muted">Marcar inválida: a música volta a não ter nota até você preparar outra referência.</p>
          </Card>
        </div>
      )}

      <Dialog open={tracks != null} onClose={() => setTracks(null)} title="Qual trilha é a voz?">
        <ul className="flex flex-col gap-2">
          {tracks?.list.map((t) => (
            <li key={t.index}>
              <Button
                className="w-full justify-between"
                onClick={() => {
                  const path = tracks.path;
                  setTracks(null);
                  void doImport(path, t.index);
                }}
              >
                <span>{t.name ?? `Trilha ${t.index + 1}`}</span>
                <span className="text-muted">{t.noteCount} notas</span>
              </Button>
            </li>
          ))}
        </ul>
        <div className="mt-6 flex justify-end">
          <Button variant="ghost" onClick={() => setTracks(null)}>
            Cancelar
          </Button>
        </div>
      </Dialog>
    </>
  );
}

type GenerateStep =
  | { step: "intro" }
  | { step: "extracting" }
  | { step: "running"; stage: AutoReferenceStage; fraction: number }
  | { step: "failed"; reason: string; needsModel?: boolean };

/** The last cancelled generation until Rust really ends it (generateReference rejects with `cancelled`). Module scope: survives leaving the screen. */
let stopping: Promise<void> | null = null;

const STAGES = ["extracting", "separating", "transcribing", "saving"] as const;
const stageText: Record<(typeof STAGES)[number], string> = {
  extracting: "Extraindo áudio",
  separating: "Separando a voz",
  transcribing: "Transcrevendo",
  saving: "Salvando",
};

/** SPEC-012 R2-R4: decode the video's audio, then the Rust job (progress per stage, cancel). Leaving the screen cancels. */
/** UX-06: what "Gerar automaticamente" needs, said where the user is, with the way to install it. */
function NeedModel() {
  const { navigate } = useNav();
  const [known] = useAsync(listKnownSeparationModels, []);
  const size = known.status === "ready" && known.data[0] ? `${formatMB(known.data[0].sizeBytes)}, ` : "";
  return (
    <div className="flex flex-col items-start gap-3">
      <p>Para gerar, o app precisa de um modelo de separação de voz ({size}uma vez só).</p>
      <Button variant="primary" onClick={() => navigate({ name: "settings", section: "autoReference" })}>
        Instalar o modelo
      </Button>
    </div>
  );
}

function AutoGenerate({
  song,
  replacing,
  onDone,
  onCancel,
}: {
  song: Song;
  replacing: boolean;
  onDone: (r: MelodyReference, elapsedMs: number) => void;
  onCancel: (wasWorking: boolean) => void;
}) {
  const { navigate } = useNav();
  const [state, setState] = useState<GenerateStep>({ step: "intro" });
  const [waiting, setWaiting] = useState(stopping != null);
  const job = useRef<{ abort: AbortController; generating: boolean; done: Promise<unknown> } | null>(null);
  const cancelButton = useRef<HTMLButtonElement>(null);
  const tvBusy = useTv().busy; // SPEC-021 R8: separation competes with the TV's run for the CPU

  // A cancelled job may still be winding down in Rust: starting now would get `busy`.
  useEffect(() => {
    let alive = true;
    stopping?.then(() => alive && setWaiting(false));
    return () => {
      alive = false;
    };
  }, []);

  /** Returns whether a job was running. */
  const stop = () => {
    const j = job.current;
    if (!j) return false;
    job.current = null;
    j.abort.abort(); // stops the fetch / skips the upload
    if (j.generating) cancelGenerateReference().catch(warn("cancel_generate_reference"));
    const settled = j.done.then(
      () => {},
      () => {},
    );
    stopping = settled;
    void settled.then(() => {
      if (stopping === settled) stopping = null;
    });
    return true;
  };
  useEffect(() => () => void stop(), []);
  useEffect(() => {
    if (tvBusy && stop()) setState({ step: "failed", reason: TV_STOPPED_JOB }); // Q10
  }, [tvBusy]);

  const begin = async () => {
    const j: { abort: AbortController; generating: boolean; done: Promise<unknown> } = {
      abort: new AbortController(),
      generating: false,
      done: Promise.resolve(),
    };
    job.current = j;
    setState({ step: "extracting" });
    try {
      const out = await (j.done = withSongAudio(
        song,
        (token) => {
          j.generating = true;
          setState({ step: "running", stage: "separating", fraction: 0 });
          return generateReference(song.id, token, (p) => {
            if (job.current === j) setState({ step: "running", ...p });
          });
        },
        { signal: j.abort.signal, onExtract: () => setState({ step: "extracting" }) },
      ));
      if (job.current !== j) return; // cancelled meanwhile
      job.current = null;
      if (out.reference) onDone(out.reference, out.elapsedMs);
      else setState({ step: "failed", reason: out.reason ?? "Nenhuma nota foi encontrada. Nada foi salvo. Use Gravar cantando ou importe um arquivo (MIDI ou UltraStar)." });
    } catch (e) {
      if (job.current !== j) return; // cancelled: the panel is already closed
      job.current = null;
      setState({ step: "failed", reason: errorMessage(e), needsModel: (e as { code?: unknown } | null)?.code === "model_not_installed" });
    }
  };

  const stage = state.step === "extracting" ? "extracting" : state.step === "running" ? state.stage : null;
  const working = stage != null;
  useEffect(() => {
    if (working) cancelButton.current?.focus(); // "Começar" unmounts; keep the keyboard on the panel
  }, [working]);
  return (
    <Card className="flex max-w-2xl flex-col gap-5">
      <h2 className="font-display text-2xl font-semibold">Gerar automaticamente</h2>
      <p>
        O app separa a voz do vídeo com o modelo instalado e escreve as notas. Pode levar alguns minutos. O resultado pode ter
        erros: confira sobre o vídeo e valide antes de valer ranking.
      </p>
      {replacing && <p className="text-sm text-warning">A referência atual vai para o histórico; a nova nasce “a conferir”.</p>}
      {/* Leaving the screen cancels the job (no global job, accepted for 0.1.3): say it before and during. */}
      <p className="text-sm text-warning">Fique nesta tela até terminar: se sair, a geração será cancelada.</p>
      <div role="status" className="flex flex-col gap-2">
        {stage && (
          <>
            <p className="font-semibold">
              Etapa {STAGES.indexOf(stage) + 1} de {STAGES.length}: {stageText[stage]}
              {state.step === "running" && ` (${pct(state.fraction)})`}
            </p>
            <Progress label={stageText[stage]} value={state.step === "running" ? state.fraction : undefined} />
          </>
        )}
        {waiting && !working && <p className="text-muted">Encerrando a geração anterior…</p>}
        {tvBusy && !working && <p className="text-sm text-warning">{tvBusy}</p>}
        {state.step === "failed" && <p className="text-danger">{state.reason}</p>}
        {state.step === "failed" && state.needsModel && (
          <Button className="self-start" onClick={() => navigate({ name: "settings", section: "autoReference" })}>
            Abrir Ajustes
          </Button>
        )}
      </div>
      <div className="flex flex-wrap gap-3">
        {!working && (
          <Button variant="primary" autoFocus disabled={waiting || !!tvBusy} onClick={begin}>
            {state.step === "failed" ? "Tentar de novo" : "Começar"}
          </Button>
        )}
        <Button ref={cancelButton} variant="ghost" onClick={() => onCancel(stop())}>
          Cancelar
        </Button>
      </div>
    </Card>
  );
}

type CaptureStep =
  | { step: "intro" }
  | { step: "countdown"; n: number }
  | { step: "recording" }
  | { step: "saving" }
  | { step: "failed"; reason: string };

/** R8: countdown, the video plays from the start while someone sings; Rust saves only the notes as the new active reference. */
function SingCapture({
  song,
  replacing,
  onDone,
  onCancel,
}: {
  song: Song;
  replacing: boolean;
  onDone: (r: MelodyReference) => void;
  onCancel: () => void;
}) {
  const toast = useToast();
  const tvBusy = useTv().busy; // SPEC-021 R8: the TV's run holds the mic
  const video = useRef<HTMLVideoElement>(null);
  const open = useRef(false); // a Rust capture is open and must be finished or aborted
  const [state, setState] = useState<CaptureStep>({ step: "intro" });
  const [frame, setFrame] = useState<MicFrame | null>(null);
  const cancelButton = useRef<HTMLButtonElement>(null);
  const counting = state.step === "countdown";
  useEffect(() => {
    if (counting) cancelButton.current?.focus(); // "Começar" unmounts; "Parar" takes over (autoFocus) when recording starts
  }, [counting]);

  useEffect(
    () => () => {
      if (open.current) abortPerformance().catch(warn("abort_performance"));
    },
    [],
  );

  useEffect(() => {
    if (state.step !== "countdown") return;
    const t = setTimeout(() => setState(state.n > 1 ? { step: "countdown", n: state.n - 1 } : { step: "recording" }), 1000);
    return () => clearTimeout(t);
  }, [state]);

  const abort = () => {
    video.current?.pause();
    if (!open.current) return;
    open.current = false;
    abortPerformance().catch(warn("abort_performance"));
  };

  const fail = (reason: string) => {
    abort();
    setState({ step: "failed", reason });
  };

  const recording = state.step === "recording";
  useEffect(() => {
    const v = video.current;
    if (!recording || !v) return;
    v.play().catch((e: unknown) => fail(errorMessage(e)));
    return startVideoSync(v); // media clock, as in the Player
  }, [recording]);

  const sync = (playing: boolean) => {
    if (open.current) syncPerformance(video.current?.currentTime ?? 0, playing, false).catch(warn("sync_performance"));
  };

  const begin = async () => {
    const v = video.current;
    if (!v) return;
    v.currentTime = 0; // before the capture opens: no seek reaches Rust
    try {
      await startPerformance({ songId: song.id, roundId: null, participantId: null, referenceCapture: true }, (t) => setFrame(t.mic));
      open.current = true;
      setState({ step: "countdown", n: COUNTDOWN_S });
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  };

  const stop = async () => {
    const v = video.current;
    if (!open.current || !v) return;
    open.current = false;
    setState({ step: "saving" });
    v.pause();
    await syncPerformance(v.currentTime, false, false).catch(warn("sync_performance"));
    try {
      const outcome = await finishPerformance();
      if (outcome.capturedReference) onDone(outcome.capturedReference);
      else setState({ step: "failed", reason: outcome.reason ?? "Poucas notas detectadas. Nada foi salvo. Cante mais perto do microfone, de fones, e grave de novo." });
    } catch (e) {
      setState({ step: "failed", reason: errorMessage(e) });
    }
  };

  return (
    <section aria-labelledby="capture-title" className="grid gap-6 xl:grid-cols-[2fr_1fr]">
      <div className="relative flex items-center justify-center overflow-hidden rounded-lg border border-line bg-black">
        <video
          ref={video}
          src={videoSrc(song)}
          preload="auto"
          className="aspect-video w-full"
          aria-label={`Vídeo de ${song.title}`}
          onPlay={() => sync(true)}
          onPause={() => sync(false)}
          onEnded={stop}
          onError={() => fail("Não foi possível tocar o vídeo desta música.")}
        />
        {state.step === "countdown" && (
          <p aria-live="assertive" className="absolute font-display text-[10rem] font-bold text-fg drop-shadow-lg">
            <span key={state.n} className="inline-block animate-enter">
              {state.n}
            </span>
          </p>
        )}
      </div>
      <Card className="flex flex-col gap-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <h2 id="capture-title" className="font-display text-2xl font-semibold">
            Gravar cantando
          </h2>
          {/* Outside the video (nothing covers the picture while singing); always mounted so the change is announced. */}
          <div role="status">{recording && <Badge tone="danger">Gravando notas</Badge>}</div>
        </div>
        <p>Cante a melodia junto com o vídeo; o app grava só as notas, nunca a sua voz. Use fones de ouvido.</p>
        {replacing && <p className="text-sm text-muted">A referência atual fica no histórico; a nova nasce “a conferir”.</p>}
        {recording && <MicMeter frame={frame} />}
        <GuideVocalControl key={String(song.guideOffsetMs)} video={video} song={song} />
        <div aria-live="polite">
          {tvBusy && (state.step === "intro" || state.step === "failed") && <p className="text-sm text-warning">{tvBusy}</p>}
          {state.step === "saving" && <p className="font-semibold">Salvando as notas…</p>}
          {state.step === "failed" && <p className="text-danger">{state.reason}</p>}
        </div>
        <div className="flex flex-wrap gap-3">
          {(state.step === "intro" || state.step === "failed") && (
            <Button variant="primary" autoFocus disabled={!!tvBusy} onClick={begin}>
              {state.step === "failed" ? "Gravar de novo" : "Começar"}
            </Button>
          )}
          {recording && (
            <Button variant="primary" autoFocus onClick={stop}>
              Parar
            </Button>
          )}
          {state.step !== "saving" && (
            <Button
              ref={cancelButton}
              variant="ghost"
              onClick={() => {
                abort();
                onCancel();
              }}
            >
              Cancelar
            </Button>
          )}
        </div>
      </Card>
    </section>
  );
}

/** Video with the reference notes drawn over it (R3). Uses video.currentTime (media clock) for the playhead. */
function AlignPreview({
  song,
  notes,
  offsetMs,
  onDeleteStretch,
}: {
  song: Song;
  notes: RefNote[];
  offsetMs: number;
  /** T-022-30: delete the notes of a marked stretch (absent = editing is off, e.g. while saving). */
  onDeleteStretch?: (stretch: Stretch) => void;
}) {
  const video = useRef<HTMLVideoElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const offsetRef = useRef(offsetMs);
  offsetRef.current = offsetMs;
  // T-022-30: the stretch is marked on the video's clock (buttons: works by keyboard), in ms.
  const [marks, setMarks] = useState<{ from: number | null; to: number | null }>({ from: null, to: null });
  const [confirmDelete, setConfirmDelete] = useState(false);
  const marksRef = useRef(marks);
  marksRef.current = marks;
  const mark = (which: "from" | "to") => setMarks((m) => ({ ...m, [which]: Math.round((video.current?.currentTime ?? 0) * 1000) }));
  const stretch = marks.from != null && marks.to != null ? { fromMs: marks.from, toMs: marks.to } : null;
  const inStretch = stretch ? notesInStretch(notes, offsetMs, stretch).size : 0;
  const span = stretch ? `${clock(Math.min(stretch.fromMs, stretch.toMs) / 1000)} e ${clock(Math.max(stretch.fromMs, stretch.toMs) / 1000)}` : "";

  useEffect(() => {
    const c = canvas.current;
    const ctx = c?.getContext("2d");
    if (!c || !ctx) return; // jsdom / no canvas
    const css = getComputedStyle(document.documentElement);
    const accent = css.getPropertyValue("--color-accent").trim() || "#ff4f8b";
    const focus = css.getPropertyValue("--color-focus").trim() || "#ffe066";
    let raf = 0;
    const draw = () => {
      const w = (c.width = c.clientWidth * devicePixelRatio);
      const h = (c.height = c.clientHeight * devicePixelRatio);
      ctx.clearRect(0, 0, w, h);
      const now = (video.current?.currentTime ?? 0) * 1000;
      // T-022-30: the marked stretch, shaded (a lone mark is a thin line).
      const { from, to } = marksRef.current;
      if (from != null) {
        const [a, b] = [rollX(Math.min(from, to ?? from), now) * w, rollX(Math.max(from, to ?? from), now) * w];
        ctx.fillStyle = focus;
        ctx.globalAlpha = 0.25;
        ctx.fillRect(a, 0, Math.max(2, b - a), h);
        ctx.globalAlpha = 1;
      }
      for (const b of rollLayout(notes, offsetRef.current, now)) {
        ctx.fillStyle = b.active ? focus : accent;
        ctx.globalAlpha = b.active ? 1 : 0.75;
        ctx.fillRect(b.x * w, b.y * h, Math.max(2, b.w * w), Math.max(2, b.h * h - 2));
      }
      ctx.globalAlpha = 1;
      ctx.fillStyle = "#ffffff";
      const playhead = (ROLL_BEFORE_MS / (ROLL_BEFORE_MS + ROLL_AFTER_MS)) * w;
      ctx.fillRect(playhead - 1, 0, 2, h);
      raf = requestAnimationFrame(draw);
    };
    raf = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(raf);
  }, [notes]);

  // No overflow-hidden on the frame: it would clip the focus ring of the native video controls (T-012-05 F3); the video rounds itself.
  return (
    <div className="flex flex-col gap-3">
      <div className="relative rounded-lg border border-line bg-black">
        <video ref={video} src={videoSrc(song)} controls className="aspect-video w-full rounded-lg" aria-label={`Vídeo de ${song.title}`} />
        <canvas
          ref={canvas}
          aria-hidden
          className="pointer-events-none absolute inset-x-0 top-0 h-2/5 w-full rounded-t-lg bg-linear-to-b from-bg/70 to-transparent"
        />
      </div>
      {/* SPEC-020 R6: hear where the singer comes in. */}
      <GuideVocalControl key={String(song.guideOffsetMs)} video={video} song={song} />
      {onDeleteStretch && (
        <section aria-labelledby="stretch-title" className="flex flex-col gap-3 rounded-md bg-surface-2 px-4 py-3">
          <h3 id="stretch-title" className="font-semibold">
            Apagar notas de um trecho
          </h3>
          <p className="text-sm text-muted">
            Para tirar notas falsas (um instrumento confundido com a voz): no vídeo, marque o início e o fim do trecho e apague as notas dele.
          </p>
          <div className="flex flex-wrap items-center gap-3">
            <Button onClick={() => mark("from")}>Marcar início</Button>
            <Button onClick={() => mark("to")}>Marcar fim</Button>
            <span role="status" className="text-sm tabular-nums">
              {marks.from == null && marks.to == null
                ? "Nenhum trecho marcado."
                : `Início ${marks.from == null ? "—" : clock(marks.from / 1000)} · fim ${marks.to == null ? "—" : clock(marks.to / 1000)}`}
            </span>
          </div>
          <div className="flex flex-wrap items-center gap-3">
            <Button variant="danger" disabled={!stretch || inStretch === 0} onClick={() => setConfirmDelete(true)}>
              Apagar notas deste trecho
            </Button>
            {stretch && inStretch === 0 && <span className="text-sm text-muted">Nenhuma nota neste trecho.</span>}
          </div>
        </section>
      )}
      <Dialog open={confirmDelete} onClose={() => setConfirmDelete(false)} title={`Apagar ${inStretch === 1 ? "1 nota" : `${inStretch} notas`} entre ${span}?`}>
        <p className="mb-6 text-muted">Dá para desfazer até salvar. O atraso das notas, a letra e a voz guia não mudam.</p>
        <div className="flex justify-end gap-3">
          <Button variant="ghost" onClick={() => setConfirmDelete(false)}>
            Cancelar
          </Button>
          <Button
            variant="danger"
            onClick={() => {
              if (stretch) onDeleteStretch?.(stretch);
              setConfirmDelete(false);
              setMarks({ from: null, to: null });
            }}
          >
            Apagar
          </Button>
        </div>
      </Dialog>
    </div>
  );
}
