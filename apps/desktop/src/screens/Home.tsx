import { Button, Card, ErrorState, LoadingState, errorMessage, useToast } from "../components/ui";
import { useState } from "react";
import { getSettings, listSongs, updateSettings, type AppSettings, type Song } from "../lib/ipc";
import { useNav } from "../nav";
import { leakCheckState } from "../player/leak";
import { useAsync } from "../useAsync";
import { plural } from "../components/game";

export function Home() {
  const { navigate } = useNav();
  const [settings, reload] = useAsync(getSettings, []);
  const [songs] = useAsync(listSongs, []);
  return (
    <div className="flex flex-col gap-12">
      <section className="flex animate-enter flex-col items-start gap-6 pt-8">
        <h1 className="max-w-4xl font-display text-7xl leading-none font-bold">
          Cante. Afine.{" "}
          <span className="bg-(image:--gradient-accent) bg-clip-text text-transparent">Suba no ranking.</span>
        </h1>
        <p className="max-w-2xl text-xl text-muted">
          Master Of Notes pontua sua voz contra a melodia de verdade, nota por nota. Tudo offline, no seu computador.
        </p>
        <div className="flex flex-wrap gap-4">
          <Button variant="primary" size="lg" onClick={() => navigate({ name: "library" })}>
            Escolher música
          </Button>
          <Button size="lg" onClick={() => navigate({ name: "mic" })}>
            Configurar microfone
          </Button>
        </div>
      </section>

      {/* UX-18: a question of its own, not a setup step. */}
      {settings.status === "ready" && !settings.data.autoCheckUpdates && !settings.data.updateConsentAsked && <UpdateConsent />}

      <section aria-labelledby="setup-title" className="flex flex-col gap-4">
        <h2 id="setup-title" className="font-display text-2xl font-semibold">
          Preparação
        </h2>
        {settings.status === "loading" && <LoadingState label="Carregando configurações…" />}
        {settings.status === "error" && (
          <ErrorState title="Não foi possível ler as configurações" error={settings.error} onRetry={reload} />
        )}
        {settings.status === "ready" && <Setup settings={settings.data} songs={songs.status === "ready" ? songs.data : null} />}
      </section>
    </div>
  );
}

/**
 * UX-01: the three steps to a score that counts, in order, each "done" from the real state: a library folder, a song
 * with a checked (validated) reference, and a calibrated mic that passed the leak test (the ranking requires it).
 */
function Setup({ settings, songs }: { settings: AppSettings; songs: Song[] | null }) {
  const { navigate } = useNav();
  const validated = songs?.filter((s) => s.referenceStatus === "validated").length ?? 0;
  const toCheck = songs?.find((s) => s.available && s.referenceStatus === "experimental") ?? null;
  const calibrated = settings.noiseFloorDbfs != null;
  const leak = leakCheckState(settings);
  const micTodo = !calibrated
    ? "Calibre o microfone e faça o teste de vazamento, obrigatório para valer ranking."
    : leak === "failed"
      ? "Falta passar no teste de vazamento: use fones de ouvido ou baixe o volume e repita."
      : leak === "stale"
        ? "Falta refazer o teste de vazamento: o microfone ou o volume mudou."
        : "Falta o teste de vazamento, obrigatório para valer ranking.";
  return (
    <ol className="grid gap-4 lg:grid-cols-3">
      <SetupStep
        n={1}
        done={settings.libraryFolder != null}
        title="Biblioteca"
        doneText={settings.libraryFolder ?? ""}
        todoText="Escolha a pasta com seus vídeos de karaokê."
        action="Abrir biblioteca"
        onAction={() => navigate({ name: "library" })}
      />
      <SetupStep
        n={2}
        done={validated > 0}
        title="Uma música com referência"
        doneText={`${plural(validated, "música", "músicas")} com referência conferida.`}
        todoText={
          toCheck
            ? `A referência de “${toCheck.title}” falta conferir: veja se as notas batem com a voz e valide.`
            : "A referência melódica é o que dá a nota. Escolha uma música na biblioteca e prepare a referência dela."
        }
        action={toCheck ? "Conferir referência" : "Preparar referência"}
        onAction={() => navigate(toCheck ? { name: "reference", songId: toCheck.id } : { name: "library" })}
      />
      <SetupStep
        n={3}
        done={calibrated && leak === "passed"}
        title="Microfone"
        doneText="Calibrado e aprovado no teste de vazamento."
        todoText={micTodo}
        action={calibrated ? "Fazer o teste" : "Calibrar"}
        onAction={() => navigate({ name: "mic" })}
      />
    </ol>
  );
}

/** SPEC-001 R2 / Law 10: autoCheckUpdates starts off; ask once. */
function UpdateConsent() {
  const toast = useToast();
  const [asked, setAsked] = useState(false);
  if (asked) return null;
  const answer = async (yes: boolean) => {
    try {
      await updateSettings(yes ? { autoCheckUpdates: true, updateConsentAsked: true } : { updateConsentAsked: true });
      if (yes) toast("Combinado: vamos verificar atualizações ao abrir.", "success");
      setAsked(true);
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  };
  return (
    <Card role="region" aria-label="Atualizações automáticas" className="flex flex-wrap items-center gap-4">
      <p className="flex-1">
        Quer que o Master Of Notes verifique se há versão nova ao abrir? Nada é instalado sem você confirmar. O app só usa a
        internet quando você pede ou liga a opção (YouTube, busca de letras, modelo de fala).
      </p>
      <div className="flex gap-3">
        <Button variant="ghost" onClick={() => answer(false)}>
          Agora não
        </Button>
        <Button variant="primary" onClick={() => answer(true)}>
          Sim, verificar
        </Button>
      </div>
    </Card>
  );
}

function SetupStep(p: { n: number; done: boolean; title: string; doneText: string; todoText: string; action: string; onAction: () => void }) {
  return (
    <li>
      {/* T-022-26: the button never shrinks below its label; on a narrow card it wraps under the text. */}
      <Card className="flex h-full flex-wrap items-center gap-4">
        <span
          aria-hidden
          className={`grid size-12 shrink-0 place-items-center rounded-full font-bold ${p.done ? "bg-success text-accent-fg" : "bg-surface-3 text-muted"}`}
        >
          {p.done ? "✓" : p.n}
        </span>
        <div className="min-w-48 flex-1">
          <h3 className="font-semibold">
            {p.title} <span className="sr-only">{p.done ? "(pronto)" : "(pendente)"}</span>
          </h3>
          <p className="text-muted">{p.done ? p.doneText : p.todoText}</p>
        </div>
        <Button variant={p.done ? "ghost" : "secondary"} className="shrink-0" onClick={p.onAction}>
          {p.action}
        </Button>
      </Card>
    </li>
  );
}
