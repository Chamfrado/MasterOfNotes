// SPEC-016 T-016-06: the karaoke queue (host side). Rust owns order, jobs and the scoreboard; the UI reads and drives them.
// SPEC-017 T-017-02: the phone access card lives here too (also shown in Ajustes).
import { useEffect, useMemo, useRef, useState } from "react";
import { ClipChooser, JobStatusView, NightScoreboard, YoutubeFinder, queueItemLabel, wantsClip } from "../components/youtube";
import { Button, Card, Dialog, ErrorState, Input, LoadingState, errorMessage, useToast } from "../components/ui";
import {
  addToQueue,
  chooseOriginalClip,
  endQueue,
  getLanStatus,
  getQueue,
  getSettings,
  listParticipants,
  listSongs,
  moveQueueItem,
  onQueueChanged,
  regenerateLanCode,
  removeQueueItem,
  retrySongJob,
  searchYoutube,
  skipQueueItem,
  startLanServer,
  startQueueItem,
  stopLanServer,
  suggestOriginalClips,
  type AddToQueue,
  type LanInfo,
  type QueueItem,
  type SongJob,
  type YoutubeResult,
} from "../lib/ipc";
import { useNav } from "../nav";
import { useTv } from "../tv/remote";
import { useAsync } from "../useAsync";
import { songMatches } from "./Library";

/** SPEC-016 R5: seconds before the next playable song starts on its own. */
export const NEXT_S = 10;
const SINGER_MAX = 40;

/** Calls `cb` on every `queue://changed` (jobs or queue changed; payload-less, refetch). */
export function useQueueChanged(cb: () => void) {
  useEffect(() => {
    let alive = true;
    let unlisten: (() => void) | undefined;
    onQueueChanged(cb).then(
      (u) => (alive ? (unlisten = u) : u()),
      (e: unknown) => console.warn("queue://changed unavailable:", errorMessage(e)),
    );
    return () => {
      alive = false;
      unlisten?.();
    };
  }, [cb]);
}

export function Queue({ next }: { next?: boolean }) {
  const { navigate, replace } = useNav();
  const toast = useToast();
  const tv = useTv();
  const [openingTv, setOpeningTv] = useState(false);
  const [load, reload] = useAsync(getQueue, []);
  useQueueChanged(reload);
  const [count, setCount] = useState<number | null>(null);
  const [clipJob, setClipJob] = useState<SongJob | null>(null);
  const [confirmEnd, setConfirmEnd] = useState(false);
  const [busy, setBusy] = useState(false);
  const focusAfterMove = useRef<string | null>(null);

  // Back from a finished song: start the countdown once, and drop the flag so Back from another screen doesn't restart it.
  useEffect(() => {
    if (!next) return;
    setCount(NEXT_S);
    replace({ name: "queue" });
  }, [next, replace]);

  const q = load.status === "ready" ? load.data : null;
  const lineup = useMemo(
    () => (q ? q.items.filter((i) => i.status === "queued" || i.status === "playing").sort((a, b) => a.position - b.position) : []),
    [q],
  );
  const upNext = lineup.find((i) => i.status === "queued" && i.playable) ?? null;

  const act = async (fn: () => Promise<unknown>) => {
    setBusy(true);
    try {
      await fn();
      reload();
    } catch (e) {
      toast(errorMessage(e), "error");
    } finally {
      setBusy(false);
    }
  };

  const sing = async (item: QueueItem) => {
    setCount(null);
    if (tv.busy) return toast(tv.busy, "error"); // before start_queue_item marks it playing
    try {
      const s = await startQueueItem(item.id);
      navigate({ name: "player", songId: s.songId, round: { sessionId: s.sessionId, roundId: s.roundId, participantId: s.participantId, queue: true } });
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  };

  // Countdown to the next playable song; it waits (still cancelable) while nothing is ready yet.
  const counting = count != null && count > 0 && upNext != null;
  useEffect(() => {
    if (!counting) return;
    const t = setInterval(() => setCount((c) => (c == null ? c : Math.max(0, c - 1))), 1000);
    return () => clearInterval(t);
  }, [counting]);
  useEffect(() => {
    if (count === 0 && upNext) void sing(upNext);
  }, [count, upNext?.id]);

  const move = (item: QueueItem, dir: -1 | 1) => {
    const other = lineup[lineup.indexOf(item) + dir];
    if (!other || busy) return; // the buttons stay enabled: disabling the focused one would drop keyboard focus
    focusAfterMove.current = `move-${dir < 0 ? "up" : "down"}-${item.id}`;
    void act(() => moveQueueItem(item.id, other.position));
  };
  // Keep keyboard focus on the moved item once the new order arrives (its other button when it reached an end).
  useEffect(() => {
    const id = focusAfterMove.current;
    if (!id) return;
    focusAfterMove.current = null;
    const el = document.getElementById(id) as HTMLButtonElement | null;
    if (el && !el.disabled) el.focus();
    else document.getElementById(id.replace(/^move-(up|down)/, (_, d: string) => (d === "up" ? "move-down" : "move-up")))?.focus();
  }, [q]);

  return (
    <div className="flex flex-col gap-8">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="font-display text-5xl font-bold">Fila</h1>
          <p className="mt-2 text-muted">Cada pessoa põe sua música; a fila prepara as do YouTube enquanto as outras tocam.</p>
        </div>
        <div className="flex flex-wrap gap-3">
          {/* SPEC-021 R1: the TV shortcut, next to the night it shows. */}
          {!tv.open && (
            <Button
              disabled={openingTv} // Q13: a second call while the first runs fails in Rust
              onClick={() => {
                setOpeningTv(true);
                tv.openTv()
                  .catch((e: unknown) => toast(errorMessage(e), "error"))
                  .finally(() => setOpeningTv(false));
              }}
            >
              Abrir na TV
            </Button>
          )}
          {q && (
            <Button variant="danger" onClick={() => setConfirmEnd(true)}>
              Encerrar a noite
            </Button>
          )}
        </div>
      </header>

      {count != null && (
        <Card role="region" aria-label="Próxima música" className="flex flex-wrap items-center justify-between gap-4 border-accent/50">
          {upNext ? (
            <p className="text-xl">
              <strong>{upNext.singerName}</strong> canta <strong>{upNext.title}</strong> em{" "}
              <span role="timer" aria-live="off" className="font-display text-3xl font-bold tabular-nums">
                {count}
              </span>{" "}
              s
            </p>
          ) : (
            <p className="text-xl">A próxima música começa assim que uma estiver pronta.</p>
          )}
          <div className="flex gap-3">
            {upNext && (
              <Button variant="primary" onClick={() => void sing(upNext)}>
                Cantar agora
              </Button>
            )}
            <Button autoFocus onClick={() => setCount(null)}>
              Cancelar
            </Button>
          </div>
        </Card>
      )}

      {load.status === "loading" && <LoadingState label="Carregando a fila…" />}
      {load.status === "error" && <ErrorState title="Não foi possível carregar a fila" error={load.error} onRetry={reload} />}
      {q && (
        <div className="grid gap-8 xl:grid-cols-[3fr_2fr]">
          <div className="flex flex-col gap-8">
            <AddForm onAdded={reload} />
            <section aria-labelledby="lineup-title" className="flex flex-col gap-3">
              <h2 id="lineup-title" className="font-display text-2xl font-semibold">
                Na fila <span className="text-base font-normal text-muted">({lineup.length})</span>
              </h2>
              {lineup.length === 0 ? (
                <p className="text-muted">A fila está vazia. Adicione a primeira música.</p>
              ) : (
                <ol aria-labelledby="lineup-title" className="flex flex-col gap-2">
                  {lineup.map((item, i) => (
                    <li key={item.id} className="flex flex-col gap-3 rounded-lg border border-line bg-surface p-4">
                      <div className="flex flex-wrap items-start gap-4">
                        <span aria-hidden className="w-8 font-display text-2xl font-bold text-muted tabular-nums">
                          {i + 1}
                        </span>
                        <div className="flex min-w-0 flex-1 basis-56 flex-col gap-2">
                          <p>
                            <span className="sr-only">Posição {i + 1}: </span>
                            <strong className="font-display text-xl">{item.singerName}</strong>
                            <span className="text-muted"> canta </span>
                            <span className="font-semibold break-words">{item.title}</span>
                          </p>
                          <JobStatusView job={item.job?.status === "ready" ? null : item.job} label={queueItemLabel(item)} />
                        </div>
                      </div>
                      <div className="flex flex-wrap gap-2">
                        <Button variant="primary" disabled={!item.playable || busy || !!tv.busy} onClick={() => void sing(item)}>
                          Cantar <span className="sr-only">{item.title}, {item.singerName}</span>
                        </Button>
                        {item.job && wantsClip(item.job) && (
                          <Button onClick={() => setClipJob(item.job)}>Escolher clipe oficial</Button>
                        )}
                        {(item.job?.status === "failed" || item.job?.status === "noReference") && (
                          <Button disabled={busy} onClick={() => act(() => retrySongJob(item.job?.id ?? 0))}>
                            Tentar de novo
                          </Button>
                        )}
                        <Button
                          id={`move-up-${item.id}`}
                          variant="ghost"
                          disabled={i === 0}
                          aria-label={`Subir ${item.title} de ${item.singerName}`}
                          onClick={() => move(item, -1)}
                        >
                          ↑ Subir
                        </Button>
                        <Button
                          id={`move-down-${item.id}`}
                          variant="ghost"
                          disabled={i === lineup.length - 1}
                          aria-label={`Descer ${item.title} de ${item.singerName}`}
                          onClick={() => move(item, 1)}
                        >
                          ↓ Descer
                        </Button>
                        <Button variant="ghost" disabled={busy} aria-label={`Pular ${item.title} de ${item.singerName}`} onClick={() => act(() => skipQueueItem(item.id))}>
                          Pular
                        </Button>
                        <Button variant="ghost" disabled={busy} aria-label={`Remover ${item.title} de ${item.singerName}`} onClick={() => act(() => removeQueueItem(item.id))}>
                          Remover
                        </Button>
                      </div>
                    </li>
                  ))}
                </ol>
              )}
            </section>
          </div>
          <div className="flex flex-col gap-8">
            <Card className="flex flex-col gap-4">
              <h2 className="font-display text-2xl font-semibold">Placar da noite</h2>
              <p className="text-sm text-muted">Melhor nota de cada pessoa hoje, valendo ranking ou não. O ranking das músicas não muda.</p>
              <NightScoreboard rows={q.scoreboard} />
            </Card>
            <PhoneAccess />
          </div>
        </div>
      )}

      <ClipDialog job={clipJob} onClose={() => setClipJob(null)} onChosen={reload} />
      <Dialog open={confirmEnd} onClose={() => setConfirmEnd(false)} title="Encerrar a noite?">
        <p className="mb-6 text-muted">O placar fica no Histórico e a fila recomeça vazia. As músicas continuam na biblioteca.</p>
        <div className="flex justify-end gap-3">
          <Button variant="ghost" onClick={() => setConfirmEnd(false)}>
            Continuar a noite
          </Button>
          <Button
            variant="danger"
            disabled={busy}
            onClick={() =>
              act(async () => {
                await endQueue();
                setConfirmEnd(false);
                setCount(null);
                toast("Noite encerrada. O placar está no Histórico.", "success");
              })
            }
          >
            Encerrar a noite
          </Button>
        </div>
      </Dialog>
    </div>
  );
}

/** SPEC-016 R4: pick (or replace) the official clip of a karaoke job. */
export function ClipDialog({ job, onClose, onChosen }: { job: SongJob | null; onClose: () => void; onChosen: () => void }) {
  const toast = useToast();
  return (
    <Dialog open={job != null} onClose={onClose} title="Escolha o videoclipe oficial">
      {job && (
        <ClipChooser
          karaokeTitle={job.title}
          search={searchYoutube}
          suggest={() => suggestOriginalClips(job.id)}
          onChoose={async (url) => {
            try {
              await chooseOriginalClip(job.id, url);
              toast("Clipe escolhido. A referência vai ser preparada.", "success");
              onChosen();
              onClose();
            } catch (e) {
              toast(errorMessage(e), "error");
            }
          }}
          onSkip={onClose}
          skipLabel="Agora não"
        />
      )}
    </Dialog>
  );
}
/** Who sings + a library song or a YouTube result/link (SPEC-016 R5). */
function AddForm({ onAdded }: { onAdded: () => void }) {
  const toast = useToast();
  const [data] = useAsync(() => Promise.all([listSongs(), getSettings(), listParticipants()]), []);
  const [singer, setSinger] = useState("");
  const [singerTouched, setSingerTouched] = useState(false);
  const [source, setSource] = useState<"library" | "youtube">("library");
  const [query, setQuery] = useState("");
  const [karaoke, setKaraoke] = useState<YoutubeResult | null>(null);
  const [busy, setBusy] = useState(false);
  const singerInput = useRef<HTMLInputElement>(null);

  const name = singer.trim();
  const singerError = !name ? "Digite o nome de quem vai cantar." : name.length > SINGER_MAX ? `Use até ${SINGER_MAX} caracteres.` : undefined;
  const ready = data.status === "ready" ? data.data : null;
  const youtube = !!ready?.[1].youtubeTools;
  const matches = useMemo(
    () => (ready && query.trim() ? ready[0].filter((s) => s.available && s.playable !== "no" && songMatches(s, query)).slice(0, 8) : []),
    [ready, query],
  );

  const add = async (args: Omit<AddToQueue, "singer">) => {
    setSingerTouched(true);
    if (singerError) {
      singerInput.current?.focus();
      return;
    }
    setBusy(true);
    try {
      await addToQueue({ singer: name, ...args });
      toast(`${name} entrou na fila.`, "success");
      setSinger("");
      setSingerTouched(false);
      setQuery("");
      setKaraoke(null);
      onAdded();
      singerInput.current?.focus();
    } catch (e) {
      toast(errorMessage(e), "error");
    } finally {
      setBusy(false);
    }
  };

  return (
    <Card className="flex flex-col gap-5">
      <h2 className="font-display text-2xl font-semibold">Adicionar à fila</h2>
      <Input
          ref={singerInput}
          label="Quem vai cantar"
          list="queue-singers"
          autoComplete="off"
          maxLength={SINGER_MAX + 10}
          value={singer}
          error={singerTouched ? singerError : undefined}
          onChange={(e) => setSinger(e.currentTarget.value)}
          onBlur={() => name && setSingerTouched(true)}
        />
      <datalist id="queue-singers">{ready?.[2].map((p) => <option key={p.id} value={p.name} />)}</datalist>
      <fieldset className="flex flex-wrap gap-4">
        <legend className="mb-2 text-sm font-medium text-muted">De onde vem a música</legend>
        {(
          [
            ["library", "Da biblioteca"],
            ["youtube", "Do YouTube"],
          ] as const
        ).map(([value, label]) => (
          <label key={value} className="flex min-h-12 cursor-pointer items-center gap-3">
            <input
              type="radio"
              name="queue-source"
              value={value}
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

      {source === "library" && (
        <div className="flex flex-col gap-3">
          <Input label="Buscar na biblioteca" type="search" placeholder="Título, artista ou arquivo" value={query} onChange={(e) => setQuery(e.currentTarget.value)} />
          {query.trim() && matches.length === 0 && <p className="text-muted">Nada encontrado na biblioteca.</p>}
          {matches.length > 0 && (
            <ul aria-label="Músicas da biblioteca" className="flex flex-col gap-2">
              {matches.map((s) => (
                <li key={s.id} className="flex flex-wrap items-center gap-3 rounded-md bg-surface-2 px-4 py-2">
                  <span className="min-w-0 flex-1 basis-48">
                    <span className="block font-semibold break-words">{s.title}</span>
                    <span className="text-sm text-muted">{s.artist ?? s.fileName}</span>
                  </span>
                  <Button disabled={busy} aria-label={`Adicionar ${s.title}`} onClick={() => add({ songId: s.id })}>
                    Adicionar
                  </Button>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}

      {source === "youtube" &&
        (!ready ? (
          <LoadingState />
        ) : !youtube ? (
          <YoutubeMissing />
        ) : karaoke ? (
          <ClipChooser
            karaokeTitle={karaoke.title}
            search={searchYoutube}
            onChoose={(url) => add({ url: karaoke.url, title: karaoke.title, originalUrl: url })}
            onSkip={() => add({ url: karaoke.url, title: karaoke.title, originalUrl: null })}
            skipLabel="Adicionar sem o clipe (escolher depois)"
          />
        ) : (
          <YoutubeFinder
            search={searchYoutube}
            pickLabel="Adicionar"
            // The result's title shows in the queue until the download gives the real one; a bare link has none.
            onPick={(r) => ("videoId" in r ? (r.looksKaraoke ? setKaraoke(r) : add({ url: r.url, title: r.title, originalUrl: null })) : add({ url: r.url, originalUrl: null }))}
          />
        ))}
    </Card>
  );
}

/** YouTube tools not installed: say why and where (SPEC-015 R1). */
export function YoutubeMissing() {
  const { navigate } = useNav();
  return (
    <div className="flex flex-col items-start gap-3 rounded-md bg-surface-2 px-4 py-3">
      <p>Para buscar e baixar do YouTube, instale primeiro as ferramentas em Ajustes → YouTube.</p>
      <Button onClick={() => navigate({ name: "settings", section: "youtube" })}>Abrir Ajustes → YouTube</Button>
    </div>
  );
}

/** SPEC-017 R1: phone access on/off, QR + URL as text, new code. Off by default; never starts by itself. */
export function PhoneAccess() {
  const toast = useToast();
  const [load, reload] = useAsync(getLanStatus, []);
  const [info, setInfo] = useState<LanInfo | null | undefined>(undefined);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (load.status === "ready") setInfo(load.data);
  }, [load]);

  const run = async (fn: () => Promise<LanInfo | null>, done: string) => {
    setBusy(true);
    try {
      setInfo(await fn());
      toast(done, "success");
    } catch (e) {
      toast(errorMessage(e), "error");
    } finally {
      setBusy(false);
    }
  };

  return (
    <Card className="flex flex-col gap-4">
      <h2 className="font-display text-2xl font-semibold">Celular</h2>
      <p className="text-muted">
        Quem estiver no mesmo Wi-Fi escaneia o código com a câmera do celular e põe músicas na fila. Pelo celular dá para ver a fila,
        buscar e adicionar; não dá para remover, reordenar nem tocar.
      </p>
      {info === undefined && load.status === "loading" && <LoadingState label="Verificando o acesso pelo celular…" />}
      {load.status === "error" && info === undefined && <ErrorState title="Não foi possível ver o acesso pelo celular" error={load.error} onRetry={reload} />}
      {info === null && (
        <Button variant="primary" className="self-start" disabled={busy} onClick={() => run(startLanServer, "Acesso pelo celular ligado.")}>
          Ligar acesso pelo celular
        </Button>
      )}
      {info && (
        <>
          {/* The SVG comes from Rust (qrcode crate) and is shown as an image, never injected as markup. */}
          <img
            src={`data:image/svg+xml;utf8,${encodeURIComponent(info.qrSvg)}`}
            alt="QR code do acesso pelo celular"
            width={224}
            height={224}
            className="self-start rounded-md bg-white p-3"
          />
          <p>
            Ou digite no navegador do celular:{" "}
            <code className="rounded-sm bg-surface-2 px-2 py-1 break-all select-all">{info.url}</code>
          </p>
          <p className="text-sm text-warning">O celular e este computador precisam estar no mesmo Wi-Fi.</p>
          <div className="flex flex-wrap gap-3">
            <Button disabled={busy} onClick={() => run(regenerateLanCode, "Novo código gerado. Os celulares precisam escanear de novo.")}>
              Gerar novo código
            </Button>
            <Button
              variant="danger"
              disabled={busy}
              onClick={() =>
                run(async () => {
                  await stopLanServer();
                  return null;
                }, "Acesso pelo celular desligado.")
              }
            >
              Desligar
            </Button>
          </div>
        </>
      )}
    </Card>
  );
}
