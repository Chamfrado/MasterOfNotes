// SPEC-015/016 UI pieces shared by the desktop screens and the phone page (src/mobile).
// Type-only imports from ipc.ts: every call comes in as a prop, so the phone page (fetch) never loads @tauri-apps/*.
import { useEffect, useRef, useState, type FormEvent } from "react";
import type { JobStatus, NightScore, QueueItem, SongJob, YoutubeResult } from "../lib/ipc";
import { formatScore } from "./game";
import { Badge, Button, Input, Progress, errorMessage, focusLost, type Tone } from "./ui";

/** A pasted YouTube link (the backend validates and normalizes it, SPEC-015 R4); anything else is a search. */
export const isYoutubeLink = (s: string) => /^(https?:\/\/)?([a-z]+\.)?(youtube\.com|youtu\.be)\//i.test(s.trim());

/** SPEC-016 R4: the query `suggestOriginalClips` uses, for a karaoke result that has no job yet. */
export const clipQuery = (title: string) =>
  `${title.replace(/karaok[eê]|playback|instrumental|sem voz/gi, " ").replace(/[\s()[\]|-]+/g, " ").trim()} clipe oficial`;

export const formatSeconds = (s: number | null) => (s == null ? null : `${Math.floor(s / 60)}:${String(Math.round(s % 60)).padStart(2, "0")}`);

export const jobLabel: Record<JobStatus, { text: string; tone: Tone }> = {
  waiting: { text: "Esperando o preparo", tone: "neutral" }, // MOB-08: not "a queue" inside the queue
  downloading: { text: "Baixando", tone: "info" },
  preparing: { text: "Preparando", tone: "info" },
  needsOriginal: { text: "Precisa do clipe oficial", tone: "warning" },
  ready: { text: "Pronta", tone: "success" },
  noReference: { text: "Sem referência", tone: "warning" },
  failed: { text: "Falhou", tone: "danger" },
};
const stageLabel: Record<NonNullable<SongJob["stage"]>, string> = {
  download: "baixando",
  decode: "lendo o áudio",
  separate: "separando a voz",
  transcribe: "escrevendo as notas",
  lyrics: "buscando a letra",
  align: "alinhando ao karaokê",
  remux: "gravando o vídeo",
};
const percent = new Intl.NumberFormat("pt-BR", { style: "percent", maximumFractionDigits: 0 });
const running = (s: JobStatus) => s === "downloading" || s === "preparing";

/** A job needs (another) official clip: karaoke without one, or the chosen clip did not match (SPEC-016 R4). */
export const wantsClip = (j: SongJob) => j.status === "needsOriginal" || (j.status === "noReference" && j.originalUrl != null);

/** Status badge (the job's own by default) + stage progress + the job's pt-BR message. */
export function JobStatusView({ job, label = job ? jobLabel[job.status] : null }: { job: SongJob | null; label?: { text: string; tone: Tone } | null }) {
  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex flex-wrap items-center gap-2">
        {label && <Badge tone={label.tone}>{label.text}</Badge>}
        {job && running(job.status) && job.stage && (
          <span className="text-sm text-muted">
            {stageLabel[job.stage]} · {percent.format(job.fraction)}
          </span>
        )}
      </div>
      {job && running(job.status) && (
        <div className="max-w-xs">
          <Progress label={`Preparo de ${job.title}`} value={job.fraction} />
        </div>
      )}
      {job?.message && <p className="text-sm text-muted">{job.message}</p>}
    </div>
  );
}

/** Queue item state in words (SPEC-017 R4 also uses it on the phone). */
export function queueItemLabel(item: QueueItem): { text: string; tone: Tone } {
  if (item.status === "playing") return { text: "Cantando agora", tone: "accent" };
  if (item.job && item.job.status !== "ready") return jobLabel[item.job.status];
  if (!item.playable) return { text: "Preparando", tone: "info" };
  return item.referenceStatus === "none" || item.referenceStatus === "invalid" || item.referenceStatus === "processing"
    ? { text: "Pronta, sem nota (treino)", tone: "warning" }
    : { text: "Pronta", tone: "success" };
}

/** Search box that also accepts a pasted link. `onPick` gets a result, or a bare link (title unknown). */
export function YoutubeFinder({
  search,
  onPick,
  label = "Buscar no YouTube ou colar um link",
  initialQuery = "",
  initialSearch,
  pickLabel = "Escolher",
}: {
  search: (q: string) => Promise<YoutubeResult[]>;
  onPick: (r: YoutubeResult | { url: string }) => void | Promise<void>;
  label?: string;
  /** Searched right away (the official-clip step starts with a suggestion), with `initialSearch` when given. */
  initialQuery?: string;
  initialSearch?: () => Promise<YoutubeResult[]>;
  pickLabel?: string;
}) {
  const [query, setQuery] = useState(initialQuery);
  const [state, setState] = useState<{ status: "idle" | "loading" } | { status: "done"; results: YoutubeResult[] } | { status: "error"; error: unknown }>({
    status: "idle",
  });
  const seq = useRef(0);
  const run = async (find: () => Promise<YoutubeResult[]>) => {
    const me = ++seq.current;
    setState({ status: "loading" });
    try {
      const results = await find();
      if (me === seq.current) setState({ status: "done", results });
    } catch (error) {
      if (me === seq.current) setState({ status: "error", error });
    }
  };
  useEffect(() => {
    if (initialQuery) void run(initialSearch ?? (() => search(initialQuery)));
  }, []); // once, with the suggestion
  const q = query.trim();
  const tooLong = q.length > 100;
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!q || tooLong) return;
    (document.activeElement as HTMLElement | null)?.blur(); // MOB-12: close the phone keyboard so the results show
    if (isYoutubeLink(q)) void onPick({ url: q });
    else void run(() => search(q));
  };
  return (
    <div className="flex flex-col gap-3">
      <form onSubmit={submit} className="flex flex-wrap items-end gap-3">
        <div className="min-w-0 flex-1 basis-56">
          <Input
            label={label}
            type="search"
            value={query}
            maxLength={isYoutubeLink(query) ? undefined : 100}
            error={tooLong ? "Use até 100 caracteres." : undefined}
            onChange={(e) => setQuery(e.currentTarget.value)}
          />
        </div>
        <Button type="submit" disabled={!q || tooLong || state.status === "loading"}>
          {q && isYoutubeLink(q) ? "Usar link" : "Buscar"}
        </Button>
      </form>
      <div aria-live="polite">
        {state.status === "loading" && <p className="text-muted">Buscando…</p>}
        {state.status === "error" && (
          <p role="alert" className="text-danger">
            {errorMessage(state.error)}
          </p>
        )}
        {state.status === "done" && state.results.length === 0 && <p className="text-muted">Nada encontrado.</p>}
      </div>
      {state.status === "done" && state.results.length > 0 && (
        <ul aria-label="Resultados do YouTube" className="flex flex-col gap-2">
          {state.results.map((r) => (
            <li key={r.videoId} className="flex flex-wrap items-center gap-3 rounded-md bg-surface-2 px-4 py-2">
              <span className="min-w-0 flex-1 basis-48">
                <span className="block font-semibold break-words">{r.title}</span>
                <span className="text-sm text-muted">
                  {[r.channel, formatSeconds(r.durationS)].filter(Boolean).join(" · ")}
                  {r.looksKaraoke && " · karaokê"}
                </span>
              </span>
              <Button onClick={() => void onPick(r)} aria-label={`${pickLabel}: ${r.title}`}>
                {pickLabel}
              </Button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

/**
 * SPEC-016 R4: the official clip of a karaoke video (its voice becomes the reference). Optional when adding.
 * `suggest` lists candidates (by job, or a search for a result not added yet); a pasted link works too.
 */
export function ClipChooser({
  karaokeTitle,
  search,
  suggest,
  onChoose,
  onSkip,
  skipLabel = "Pular",
}: {
  karaokeTitle: string;
  search: (q: string) => Promise<YoutubeResult[]>;
  /** First list (a job's `suggestOriginalClips`); default: a search for the karaoke title + "clipe oficial". */
  suggest?: () => Promise<YoutubeResult[]>;
  onChoose: (url: string) => void | Promise<void>;
  onSkip?: () => void;
  skipLabel?: string;
}) {
  // MOB-05: this step replaces the list that was just tapped: bring the keyboard and screen readers to its explanation.
  const intro = useRef<HTMLParagraphElement>(null);
  useEffect(() => {
    if (focusLost()) intro.current?.focus();
  }, []);
  return (
    <div className="flex flex-col gap-4">
      <p ref={intro} tabIndex={-1} className="outline-none">
        <strong>{karaokeTitle}</strong> parece ser um karaokê (sem voz). Para ter nota, escolha o <strong>videoclipe oficial</strong> da
        mesma música: o app ouve a voz dele e escreve a referência. Só o áudio do clipe é baixado, e ele é apagado depois.
      </p>
      <YoutubeFinder
        search={search}
        initialQuery={clipQuery(karaokeTitle)}
        initialSearch={suggest}
        label="Buscar o clipe oficial ou colar o link"
        pickLabel="Usar este clipe"
        onPick={(r) => onChoose(r.url)}
      />
      {onSkip && (
        <Button variant="ghost" className="self-start" onClick={onSkip}>
          {skipLabel}
        </Button>
      )}
    </div>
  );
}

/** SPEC-016 R6: best score per person tonight. */
export function NightScoreboard({ rows, caption = "Placar da noite" }: { rows: NightScore[]; caption?: string }) {
  if (rows.length === 0) return <p className="text-muted">Ninguém cantou com nota ainda.</p>;
  return (
    <table className="w-full border-separate border-spacing-y-1 text-left">
      <caption className="sr-only">{caption}</caption>
      <thead className="text-sm text-muted">
        <tr>
          <th scope="col" className="px-3">
            Posição
          </th>
          <th scope="col" className="px-3">
            Nome
          </th>
          <th scope="col" className="px-3 text-right">
            Melhor nota
          </th>
          <th scope="col" className="px-3 text-right">
            Músicas
          </th>
        </tr>
      </thead>
      <tbody>
        {rows.map((r) => (
          <tr key={r.participantId} className="bg-surface-2">
            <td className="rounded-l-md px-3 py-2 tabular-nums">{r.rank}</td>
            <th scope="row" className="px-3 py-2 font-semibold">
              {r.name}
            </th>
            <td className="px-3 py-2 text-right font-display text-xl font-bold tabular-nums">{formatScore(r.best)}</td>
            <td className="rounded-r-md px-3 py-2 text-right tabular-nums">{r.runs}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
