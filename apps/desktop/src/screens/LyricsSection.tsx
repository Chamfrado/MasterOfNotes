// SPEC-018 R1: the song's lyrics on the song page — lines with time, source, status, and the ways to get/fix them.
import { useEffect, useId, useRef, useState, type FormEvent } from "react";
import { lyricTime, lyricsSourceText } from "../components/lyrics";
import { Badge, Button, Card, Dialog, ErrorState, Input, LoadingState, Progress, Select, errorMessage, useToast } from "../components/ui";
import {
  cancelGenerateReference,
  fetchCaptions,
  findLyrics,
  generateLyrics,
  getLyrics,
  onLyricsChanged,
  saveLyrics,
  setActiveLyrics,
  shiftLyrics,
  validateLyrics,
  type AppSettings,
  type AutoLyricsStage,
  type Song,
  type SongLyrics,
} from "../lib/ipc";
import { useNav } from "../nav";
import { TV_STOPPED_JOB, useTv } from "../tv/remote";
import { warn } from "../player/sync";
import { withSongAudio } from "../songAudio";
import { useAsync } from "../useAsync";
import { plural } from "../components/game";

/** Below this, the LRCLIB/captions timing barely matches the reference notes (SPEC-018 R2). */
export const LOW_CONFIDENCE = 0.5;
const SHIFT_DEFAULT_MS = 250;
const MAX_SHIFT_MS = 30_000; // LRCLIB fitting already searches ±30 s
const languageOptions = [
  { value: "", label: "Não sei / detectar" },
  { value: "pt", label: "Português" },
  { value: "en", label: "Inglês" },
  { value: "es", label: "Espanhol" },
];
const stageText: Record<AutoLyricsStage | "extracting", string> = {
  extracting: "Lendo o áudio do vídeo…",
  separating: "Separando a voz…",
  recognizing: "Reconhecendo as palavras…",
  saving: "Salvando a letra…",
};
type Busy = null | "find" | "captions" | "generate" | "save" | "shift" | "activate" | "validate";

export function LyricsSection({ song, settings }: { song: Song; settings: Pick<AppSettings, "lyricsOnline" | "speechModel" | "separationModel"> }) {
  const toast = useToast();
  const { navigate } = useNav();
  const [load, reload] = useAsync(() => getLyrics(song.id), [song.id]);
  const [busy, setBusy] = useState<Busy>(null);
  const [gen, setGen] = useState<{ stage: AutoLyricsStage | "extracting"; fraction?: number } | null>(null);
  const [dialog, setDialog] = useState<null | "find" | "edit">(null);
  const [shiftMs, setShiftMs] = useState(String(SHIFT_DEFAULT_MS));
  const abort = useRef<AbortController | null>(null);
  const titleId = useId();
  const tvBusy = useTv().busy; // SPEC-021 R8: separation + recognition compete with the TV's run for the CPU
  const job = useRef<{ started: boolean; stopped: boolean } | null>(null);

  // Q10: the TV started singing during "Gerar da voz": cancel it (the Rust job only once it started).
  useEffect(() => {
    const j = job.current;
    if (!tvBusy || !j) return;
    j.stopped = true;
    abort.current?.abort();
    if (j.started) cancelGenerateReference().catch(warn("cancel_generate_reference")); // same job slot as the reference
    toast(TV_STOPPED_JOB, "error");
  }, [tvBusy]);

  useEffect(() => {
    const off = onLyricsChanged((id) => id === song.id && reload()); // e.g. the queue job found lyrics
    off.catch(warn("listen lyrics://changed"));
    return () => void off.then((unlisten) => unlisten(), () => {});
  }, [song.id, reload]);
  useEffect(() => () => abort.current?.abort(), []);

  const versions = load.status === "ready" ? load.data : [];
  const active = versions.find((v) => v.active) ?? null;

  /** Runs one action; `done` turns its result into the success message (null result = nothing found). */
  const run = async <T,>(kind: NonNullable<Busy>, fn: () => Promise<T>, done: (r: T) => string) => {
    setBusy(kind);
    try {
      const r = await fn();
      toast(done(r), r == null ? "info" : "success");
      setDialog(null);
      reload();
    } catch (e) {
      if (!job.current?.stopped) toast(errorMessage(e), "error"); // stopped for the TV: already said
    } finally {
      setBusy(null);
    }
  };

  const shiftAbs = Number(shiftMs);
  const shiftValid = Number.isInteger(shiftAbs) && shiftAbs >= 1 && shiftAbs <= MAX_SHIFT_MS;
  const shift = (sign: 1 | -1) =>
    active && run("shift", () => shiftLyrics(active.id, sign * shiftAbs), () => (sign < 0 ? "Letra adiantada." : "Letra atrasada."));

  const generate = () => {
    if (!settings.speechModel) {
      toast("Instale o modelo de reconhecimento de fala para gerar a letra da voz.");
      return navigate({ name: "settings", section: "lyrics" });
    }
    if (!settings.separationModel) {
      toast("Instale um modelo de separação de voz para gerar a letra da voz.");
      return navigate({ name: "settings", section: "autoReference" });
    }
    abort.current = new AbortController();
    const j = { started: false, stopped: false };
    job.current = j;
    setGen({ stage: "extracting" });
    void run(
      "generate",
      () =>
        withSongAudio(
          song,
          (token) => {
            j.started = true;
            return generateLyrics(song.id, token, (p) => setGen(p));
          },
          { signal: abort.current?.signal, onExtract: () => setGen({ stage: "extracting" }) },
        ).finally(() => setGen(null)),
      (l) => (l ? "Letra gerada da voz da música. Confira o texto e o tempo." : "Não deu para reconhecer a letra na voz desta música."),
    ).finally(() => {
      if (job.current === j) job.current = null;
    });
  };

  return (
    <Card role="region" aria-labelledby={titleId} className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 id={titleId} className="font-display text-2xl font-semibold">
          Letra
        </h2>
        {active && (
          <Badge tone={active.status === "validated" ? "success" : "warning"}>{active.status === "validated" ? "Validada" : "Experimental"}</Badge>
        )}
      </div>
      {load.status === "loading" && <LoadingState label="Carregando letra…" />}
      {load.status === "error" && <ErrorState title="Não foi possível carregar a letra" error={load.error} onRetry={reload} />}
      {load.status === "ready" && !active && (
        <p className="text-muted">Esta música ainda não tem letra. Com uma letra, dá para pontuar também se você cantou as palavras certas.</p>
      )}
      {active && (
        <>
          <p className="text-sm text-muted">
            Fonte: {lyricsSourceText[active.source]}
            {active.sourceRef && ` (${active.sourceRef})`}
            {active.language && ` · idioma: ${active.language}`} · versão {active.revision}
            {active.source === "lrclib" && (
              <>
                {" · "}
                <button type="button" className="min-h-6 text-info underline" onClick={() => setDialog("find")}>
                  Música errada?
                </button>
              </>
            )}
          </p>
          {active.status === "experimental" && active.offsetConfidence != null && active.offsetConfidence < LOW_CONFIDENCE && (
            <p role="note" className="rounded-md border border-warning/50 px-4 py-3">
              <strong>Confira o tempo da letra.</strong> Ela pode estar adiantada ou atrasada em relação ao vídeo: ajuste abaixo e
              valide.
            </p>
          )}
          <ol
            aria-label={`Letra de ${song.title}`}
            tabIndex={0} // scrollable region must be reachable by keyboard
            className="flex max-h-80 flex-col gap-1 overflow-y-auto rounded-md bg-surface-2 px-4 py-3"
          >
            {active.lines.map((l, i) => (
              <li key={i} className="flex gap-4">
                <span className="w-12 shrink-0 text-sm text-muted tabular-nums">{lyricTime(l.startMs)}</span>
                <span>{l.text}</span>
              </li>
            ))}
          </ol>
          {active.status === "experimental" && (
            <div className="flex flex-wrap items-center gap-3">
              <Button
                variant="primary"
                disabled={busy != null}
                onClick={() => run("validate", () => validateLyrics(active.id), () => "Letra validada.")}
              >
                Validar letra
              </Button>
              <p className="flex-1 text-sm text-muted">No modo letra, o ranking só vale com a letra validada. Confira texto e tempo antes.</p>
            </div>
          )}
          <div className="flex flex-wrap items-end gap-3">
            <div className="w-44">
              <Input
                label="Ajustar tempo (ms)"
                type="number"
                step={50}
                min={1}
                max={MAX_SHIFT_MS}
                value={shiftMs}
                error={shiftValid ? undefined : `Entre 1 e ${MAX_SHIFT_MS} ms.`}
                onChange={(e) => setShiftMs(e.currentTarget.value)}
              />
            </div>
            <Button disabled={busy != null || !shiftValid} onClick={() => shift(-1)}>
              Adiantar a letra
            </Button>
            <Button disabled={busy != null || !shiftValid} onClick={() => shift(1)}>
              Atrasar a letra
            </Button>
          </div>
        </>
      )}

      <div className="flex flex-wrap gap-3">
        <Button disabled={busy != null} onClick={() => setDialog("find")}>
          Buscar letra
        </Button>
        {song.sourceUrl && (
          <Button
            disabled={busy != null}
            onClick={() =>
              run("captions", () => fetchCaptions(song.id), (l) => (l ? "Legendas do YouTube carregadas como letra." : "Este vídeo não tem legendas em português ou inglês."))
            }
          >
            {busy === "captions" ? "Buscando legendas…" : "Legendas do YouTube"}
          </Button>
        )}
        {/* YouTube files keep only the instrumental after preparation: their lyrics from the voice come from the queue job.
            ponytail: hidden until v0.4.0 stores the guide vocal. */}
        {!song.sourceUrl && (
          <Button disabled={busy != null || !!tvBusy} onClick={generate}>
            Gerar da voz
          </Button>
        )}
        <Button disabled={busy != null} onClick={() => setDialog("edit")}>
          {active ? "Editar" : "Colar letra"}
        </Button>
      </div>
      {tvBusy && !song.sourceUrl && <p className="text-sm text-warning">{tvBusy}</p>}
      {gen && (
        <div role="status" className="flex flex-col gap-2">
          <p>{stageText[gen.stage]}</p>
          <Progress label="Geração da letra" value={gen.fraction} />
        </div>
      )}

      {versions.length > 1 && (
        <details>
          <summary className="min-h-12 cursor-pointer content-center font-medium">Outras versões ({versions.length - 1})</summary>
          <ul className="mt-2 flex flex-col gap-2">
            {versions
              .filter((v) => !v.active)
              .map((v) => (
                <li key={v.id} className="flex flex-wrap items-center gap-3 rounded-md bg-surface-2 px-4 py-3">
                  <span className="flex-1">
                    {lyricsSourceText[v.source]} <span className="text-muted">· {plural(v.lines.length, "linha", "linhas")} · versão {v.revision}</span>
                  </span>
                  <Badge tone={v.status === "validated" ? "success" : "warning"}>{v.status === "validated" ? "Validada" : "Experimental"}</Badge>
                  <Button disabled={busy != null} onClick={() => run("activate", () => setActiveLyrics(v.id), () => "Versão da letra trocada.")}>
                    Usar esta
                  </Button>
                </li>
              ))}
          </ul>
        </details>
      )}

      <FindDialog
        open={dialog === "find"}
        song={song}
        online={settings.lyricsOnline ?? false}
        busy={busy === "find"}
        onClose={() => setDialog(null)}
        onFind={(title, artist) =>
          run("find", () => findLyrics(song.id, title, artist), (l) => (l ? "Letra encontrada. Confira o tempo e valide." : "Nenhuma letra encontrada. Confira o título e o artista."))
        }
        onSettings={() => navigate({ name: "settings", section: "lyrics" })}
      />
      <EditDialog
        open={dialog === "edit"}
        active={active}
        busy={busy === "save"}
        onClose={() => setDialog(null)}
        onSave={(text, language) => run("save", () => saveLyrics(song.id, text, language), () => "Letra salva.")}
      />
    </Card>
  );
}

/** LRCLIB lookup. Title/artist editable: "música errada?" is answered by correcting them. */
function FindDialog({
  open,
  song,
  online,
  busy,
  onClose,
  onFind,
  onSettings,
}: {
  open: boolean;
  song: Song;
  online: boolean;
  busy: boolean;
  onClose: () => void;
  onFind: (title: string, artist: string | null) => void;
  onSettings: () => void;
}) {
  const [title, setTitle] = useState(song.title);
  const [artist, setArtist] = useState(song.artist ?? "");
  const submit = (e: FormEvent) => {
    e.preventDefault();
    onFind(title.trim(), artist.trim() || null);
  };
  return (
    <Dialog open={open} onClose={onClose} title="Buscar letra">
      {online ? (
        <form onSubmit={submit} className="flex flex-col gap-4">
          <p className="text-muted">
            Busca no LRCLIB. Só o título, o artista e a duração saem do seu PC. Veio a música errada? Corrija o título e o artista e busque
            de novo.
          </p>
          <Input label="Título" value={title} required onChange={(e) => setTitle(e.currentTarget.value)} />
          <Input label="Artista" hint="Opcional" value={artist} onChange={(e) => setArtist(e.currentTarget.value)} />
          <div className="flex justify-end gap-3">
            <Button type="button" variant="ghost" onClick={onClose}>
              Cancelar
            </Button>
            <Button type="submit" variant="primary" disabled={busy || !title.trim()}>
              {busy ? "Buscando…" : "Buscar"}
            </Button>
          </div>
        </form>
      ) : (
        <div className="flex flex-col gap-4">
          <p>Para buscar letras, ligue "Buscar letras na internet" em Ajustes. Só o título, o artista e a duração saem do seu PC.</p>
          <div className="flex justify-end gap-3">
            <Button variant="ghost" onClick={onClose}>
              Cancelar
            </Button>
            <Button variant="primary" onClick={onSettings}>
              Abrir Ajustes
            </Button>
          </div>
        </div>
      )}
    </Dialog>
  );
}

/** Paste or edit: one text line = one lyric line (SPEC-018 R5; timing is worked out by the app). */
function EditDialog({
  open,
  active,
  busy,
  onClose,
  onSave,
}: {
  open: boolean;
  active: SongLyrics | null;
  busy: boolean;
  onClose: () => void;
  onSave: (text: string, language: string | null) => void;
}) {
  const id = useId();
  const [text, setText] = useState("");
  const [language, setLanguage] = useState("");
  useEffect(() => {
    if (!open) return;
    setText(active?.lines.map((l) => l.text).join("\n") ?? "");
    setLanguage(active?.language ?? "");
  }, [open, active]);
  return (
    <Dialog open={open} onClose={onClose} title={active ? "Editar letra" : "Colar letra"}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          onSave(text, language || null);
        }}
        className="flex flex-col gap-4"
      >
        <div className="flex flex-col gap-1.5">
          <label htmlFor={id} className="text-sm font-medium text-muted">
            Letra
          </label>
          <textarea
            id={id}
            aria-describedby={`${id}-msg`}
            required
            rows={10}
            value={text}
            onChange={(e) => setText(e.currentTarget.value)}
            className="w-full rounded-md border border-line bg-surface-2 px-4 py-3 text-fg"
          />
          <p id={`${id}-msg`} className="text-sm text-muted">
            Uma linha de texto para cada linha cantada. O app acerta o tempo sozinho; depois confira e ajuste.
          </p>
        </div>
        <Select label="Idioma" value={language} onChange={(e) => setLanguage(e.currentTarget.value)} options={languageOptions} />
        <div className="flex justify-end gap-3">
          <Button type="button" variant="ghost" onClick={onClose}>
            Cancelar
          </Button>
          <Button type="submit" variant="primary" disabled={busy || !text.trim()}>
            {busy ? "Salvando…" : "Salvar"}
          </Button>
        </div>
      </form>
    </Dialog>
  );
}
