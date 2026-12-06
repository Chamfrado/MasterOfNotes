// SPEC-017 R4/R7/R8: the phone page. See the queue, search the library or YouTube, add a song for someone, pick an official clip.
// It cannot remove, reorder, play or change settings (the API does not offer that either).
import { useCallback, useEffect, useRef, useState, type FormEvent } from "react";
import { Button, Card, Dialog, Input, ToastProvider, closeTouchKeyboard, errorMessage, useToast } from "../components/ui";
import { ClipChooser, JobStatusView, YoutubeFinder, queueItemLabel, wantsClip } from "../components/youtube";
import type { AddToQueue, QueueState, SongJob, YoutubeResult } from "../lib/ipc";
import { SCAN_HINT, api, takeToken, type ApiError, type LibraryHit, type PhoneState } from "./api";
import { plural } from "../components/game";

/** SPEC-017 R4: the page refreshes the queue every 2 s. */
export const POLL_MS = 2000;
const SINGER_KEY = "mon-singer";
const SINGER_MAX = 40;

const same = (a: string, b: string) => a.trim().toLocaleLowerCase("pt-BR") === b.trim().toLocaleLowerCase("pt-BR");
const queued = (q: QueueState) => q.items.filter((i) => i.status === "queued").sort((a, b) => a.position - b.position);

/** MOB-01/10: answers go to a toast (fixed on screen, announced, gone on its own) instead of the end of the card. */
export function MobileApp() {
  return (
    <ToastProvider>
      <Phone />
    </ToastProvider>
  );
}

function Phone() {
  const [token] = useState(takeToken);
  const [state, setState] = useState<PhoneState | null>(null);
  const [fatal, setFatal] = useState<{ text: string; offline: boolean } | null>(null); // nothing works until it changes
  const [clipJob, setClipJob] = useState<SongJob | null>(null);
  const [me, setMe] = useState(() => localStorage.getItem(SINGER_KEY) ?? ""); // MOB-02: the name this phone used
  const [updatedAt, setUpdatedAt] = useState(0);
  const [now, setNow] = useState(() => Date.now());

  // T-022-32: one poll at a time (a slow PC must not pile up requests answered out of order), and an answer older than
  // the last change (e.g. the queue an "Adicionar" just returned) is dropped.
  const inFlight = useRef(false);
  const generation = useRef(0);
  const refresh = useCallback(async () => {
    setNow(Date.now());
    if (inFlight.current) return;
    inFlight.current = true;
    const mine = ++generation.current;
    try {
      const fresh = await api.state();
      if (mine !== generation.current) return;
      setState(fresh);
      setUpdatedAt(Date.now());
      setFatal(null);
    } catch (e) {
      const status = (e as ApiError).status;
      if (mine === generation.current && (status === 0 || status === 401)) setFatal({ text: errorMessage(e), offline: status === 0 });
    } finally {
      inFlight.current = false;
    }
  }, []);
  useEffect(() => {
    if (!token) return;
    void refresh();
    const t = setInterval(() => void refresh(), POLL_MS);
    return () => clearInterval(t);
  }, [token, refresh]);

  const lineup = state ? queued(state) : [];
  const playing = state?.items.find((i) => i.status === "playing") ?? null;
  const mine = me ? lineup.findIndex((i) => same(i.singerName, me)) : -1;
  const myTurn = !!me && playing != null && same(playing.singerName, me);
  // MOB-03: offline, the queue on screen is old: say how old and keep the form off.
  const stale = fatal?.offline && updatedAt > 0 ? Math.max(1, Math.round((now - updatedAt) / 1000)) : null;

  return (
    <main className="mx-auto flex max-w-xl flex-col gap-6 p-4">
      <header>
        <p className="bg-(image:--gradient-accent) bg-clip-text font-display text-xl font-bold text-transparent">Master Of Notes</p>
        <h1 className="font-display text-4xl font-bold">Fila do karaokê</h1>
      </header>

      <div role="alert">
        {!token && <p className="rounded-md border border-danger/50 px-4 py-3">{SCAN_HINT}</p>}
        {fatal && <p className="rounded-md border border-danger/50 px-4 py-3">{fatal.text}</p>}
      </div>

      {token && state && (
        <div className="flex flex-col gap-6">
          {/* Said in words, not dimmed: dimming would drop the text below AA contrast. */}
          {stale && <p className="text-sm text-warning">A fila abaixo é de {plural(stale, "segundo", "segundos")} atrás.</p>}
          {/* MOB-02: where this phone's singer is, at the top (plain text: it changes with the 2 s polling). */}
          {(myTurn || mine >= 0) && (
            <Card className="border-accent/50 p-4">
              <p className="text-lg font-semibold">
                {myTurn
                  ? `É a sua vez, ${me}!`
                  : mine === 0
                    ? `${me}: a sua música é a próxima.`
                    : `${me}: a sua próxima música é a ${mine + 1}ª da fila; ${mine === 1 ? "falta" : "faltam"} ${plural(mine, "música", "músicas")} antes.`}
              </p>
            </Card>
          )}
          {playing && (
            <Card className="border-accent/50 p-4">
              <h2 className="text-sm font-semibold text-muted">Cantando agora</h2>
              <p className="text-lg">
                <strong>{playing.singerName}</strong> · {playing.title}
              </p>
            </Card>
          )}
          <fieldset disabled={!!fatal} className="contents">
            <AddSong
              youtubeAvailable={state.youtubeAvailable}
              onAdded={(q, name) => {
                generation.current++; // a poll still in flight is older than this
                setMe(name);
                setState((cur) => (cur ? { ...q, youtubeAvailable: cur.youtubeAvailable } : cur));
              }}
            />
          </fieldset>
          <section aria-labelledby="lineup-title" className="flex flex-col gap-3">
            <h2 id="lineup-title" className="font-display text-2xl font-semibold">
              Na fila <span className="text-base font-normal text-muted">({lineup.length})</span>
            </h2>
            {lineup.length === 0 ? (
              <p className="text-muted">A fila está vazia.</p>
            ) : (
              <ol aria-labelledby="lineup-title" className="flex flex-col gap-2">
                {lineup.map((item, i) => (
                  <li key={item.id} className="flex flex-col gap-2 rounded-lg border border-line bg-surface p-3">
                    <p>
                      <span className="font-display font-bold text-muted tabular-nums">{i + 1}.</span> <strong>{item.singerName}</strong>
                      {me && same(item.singerName, me) && <span className="text-accent"> (você)</span>}
                      <span className="text-muted"> canta </span>
                      <span className="break-words">{item.title}</span>
                    </p>
                    <JobStatusView job={item.job?.status === "ready" ? null : item.job} label={queueItemLabel(item)} />
                    {/* MOB-08: the phone can neither retry nor remove: say who can. */}
                    {item.job?.status === "failed" && <p className="text-sm">Peça a quem está no computador.</p>}
                    {item.job && wantsClip(item.job) && (
                      <Button className="self-start" aria-label={`Escolher clipe oficial: ${item.title}`} onClick={() => setClipJob(item.job)}>
                        Escolher clipe oficial
                      </Button>
                    )}
                  </li>
                ))}
              </ol>
            )}
          </section>
          <PhoneClipDialog job={clipJob} youtubeAvailable={state.youtubeAvailable} onClose={() => setClipJob(null)} onChosen={refresh} />
        </div>
      )}
    </main>
  );
}

const noSearch = () =>
  Promise.reject({
    code: "tools_not_installed",
    message: "A busca no YouTube não está disponível: as ferramentas não estão instaladas no computador. Cole um link do YouTube ou escolha da biblioteca.",
  });

function AddSong({ youtubeAvailable, onAdded }: { youtubeAvailable: boolean; onAdded: (q: PhoneState, singer: string) => void }) {
  const toast = useToast();
  const [singer, setSinger] = useState(() => localStorage.getItem(SINGER_KEY) ?? "");
  const [singerTouched, setSingerTouched] = useState(false);
  const [source, setSource] = useState<"library" | "youtube">("library");
  const [karaoke, setKaraoke] = useState<YoutubeResult | null>(null);
  const [busy, setBusy] = useState(false);
  const singerInput = useRef<HTMLInputElement>(null);

  const name = singer.trim();
  const singerError = !name ? "Digite o nome de quem vai cantar." : name.length > SINGER_MAX ? `Use até ${SINGER_MAX} caracteres.` : undefined;

  const add = async (args: Omit<AddToQueue, "singer">) => {
    setSingerTouched(true);
    if (singerError) {
      singerInput.current?.focus();
      return;
    }
    setBusy(true);
    try {
      const q = await api.add({ singer: name, ...args });
      localStorage.setItem(SINGER_KEY, name); // remembered on this phone (R4)
      onAdded(q as PhoneState, name);
      setKaraoke(null);
      // MOB-02: with the position (the newest item of this singer).
      const line = queued(q);
      const newest = line.filter((i) => same(i.singerName, name)).sort((a, b) => b.id - a.id)[0];
      const pos = newest ? line.indexOf(newest) + 1 : 0;
      toast(pos ? `Pronto! ${name} entrou na fila, na ${pos}ª posição.` : `Pronto! ${name} entrou na fila.`, "success");
    } catch (e) {
      toast(errorMessage(e), "error");
    } finally {
      setBusy(false);
    }
  };

  return (
    <Card className="flex flex-col gap-4 p-4">
      <h2 className="font-display text-2xl font-semibold">Adicionar música</h2>
      <Input
        ref={singerInput}
        label="Quem vai cantar"
        autoComplete="nickname"
        value={singer}
        error={singerTouched ? singerError : undefined}
        onChange={(e) => setSinger(e.currentTarget.value)}
      />
      <fieldset className="flex flex-wrap gap-x-6">
        <legend className="mb-1 text-sm font-medium text-muted">De onde vem a música</legend>
        {(
          [
            ["library", "Da biblioteca"],
            ["youtube", "Do YouTube"],
          ] as const
        ).map(([value, label]) => (
          <label key={value} className="flex min-h-12 cursor-pointer items-center gap-3">
            <input
              type="radio"
              name="source"
              checked={source === value}
              onChange={() => {
                setSource(value);
                setKaraoke(null);
              }}
              className="size-5 accent-(--color-accent)"
            />
            {label}
          </label>
        ))}
      </fieldset>

      {source === "library" && <LibrarySearch busy={busy} onAdd={(id) => add({ songId: id })} />}
      {source === "youtube" &&
        (karaoke ? (
          <ClipChooser
            karaokeTitle={karaoke.title}
            search={youtubeAvailable ? api.search : noSearch}
            onChoose={(url) => add({ url: karaoke.url, title: karaoke.title, originalUrl: url })}
            onSkip={() => add({ url: karaoke.url, title: karaoke.title, originalUrl: null })}
            skipLabel="Adicionar sem o clipe"
          />
        ) : (
          <>
            {!youtubeAvailable && (
              <p className="text-sm text-muted">
                A busca no YouTube está desligada porque as ferramentas não estão instaladas no computador. Dá para colar um link.
              </p>
            )}
            <YoutubeFinder
              search={youtubeAvailable ? api.search : noSearch}
              label={youtubeAvailable ? "Buscar no YouTube ou colar um link" : "Colar um link do YouTube"}
              pickLabel="Adicionar"
              onPick={(r) => ("videoId" in r ? (r.looksKaraoke ? setKaraoke(r) : add({ url: r.url, title: r.title, originalUrl: null })) : add({ url: r.url, originalUrl: null }))}
            />
          </>
        ))}

    </Card>
  );
}

function LibrarySearch({ busy, onAdd }: { busy: boolean; onAdd: (songId: string) => void }) {
  const [query, setQuery] = useState("");
  const [result, setResult] = useState<{ hits: LibraryHit[] } | { error: unknown } | null>(null);
  const search = async (e: FormEvent) => {
    e.preventDefault();
    if (!query.trim()) return;
    closeTouchKeyboard(); // MOB-12
    try {
      setResult({ hits: await api.library(query) });
    } catch (error) {
      setResult({ error });
    }
  };
  return (
    <div className="flex flex-col gap-3">
      <form onSubmit={search} className="flex flex-wrap items-end gap-3">
        <div className="min-w-0 flex-1 basis-48">
          <Input label="Buscar na biblioteca" type="search" maxLength={100} value={query} onChange={(e) => setQuery(e.currentTarget.value)} />
        </div>
        <Button type="submit" disabled={!query.trim()}>
          Buscar
        </Button>
      </form>
      <div aria-live="polite">
        {result && "error" in result && (
          <p role="alert" className="text-danger">
            {errorMessage(result.error)}
          </p>
        )}
        {result && "hits" in result && result.hits.length === 0 && <p className="text-muted">Nada encontrado na biblioteca.</p>}
      </div>
      {result && "hits" in result && result.hits.length > 0 && (
        <ul aria-label="Músicas da biblioteca" className="flex flex-col gap-2">
          {result.hits.map((s) => (
            <li key={s.id} className="flex flex-wrap items-center gap-3 rounded-md bg-surface-2 px-3 py-2">
              <span className="min-w-0 flex-1 basis-40">
                <span className="block font-semibold break-words">{s.title}</span>
                {s.artist && <span className="text-sm text-muted">{s.artist}</span>}
              </span>
              <Button disabled={busy} aria-label={`Adicionar ${s.title}`} onClick={() => onAdd(s.id)}>
                Adicionar
              </Button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

function PhoneClipDialog({
  job,
  youtubeAvailable,
  onClose,
  onChosen,
}: {
  job: SongJob | null;
  youtubeAvailable: boolean;
  onClose: () => void;
  onChosen: () => void;
}) {
  const [error, setError] = useState<string | null>(null);
  const close = () => {
    setError(null);
    onClose();
  };
  return (
    <Dialog open={job != null} onClose={close} title="Escolha o videoclipe oficial">
      {job && (
        <div className="flex flex-col gap-4">
          <ClipChooser
            karaokeTitle={job.title}
            search={youtubeAvailable ? api.search : noSearch}
            suggest={youtubeAvailable ? () => api.suggestions(job.id) : noSearch}
            onChoose={async (url) => {
              try {
                await api.chooseOriginal(job.id, url);
                onChosen();
                close();
              } catch (e) {
                setError(errorMessage(e));
              }
            }}
            onSkip={close}
            skipLabel="Agora não"
          />
          <div role="alert">{error && <p className="text-danger">{error}</p>}</div>
        </div>
      )}
    </Dialog>
  );
}
