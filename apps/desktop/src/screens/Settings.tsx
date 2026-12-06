// SPEC-010 T-010-04: settings. Each change is persisted by Rust (update_settings validates ranges/enums).
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useEffect, useRef, useState, type RefObject } from "react";
import { difficultyOptions, formatMB } from "../components/game";
import { lyricsModeText } from "../components/lyrics";
import { Button, Card, Dialog, ErrorState, LoadingState, Progress, Select, BROWSER_FAILED, PICKER_FAILED, errorMessage, pluginFailed, useToast } from "../components/ui";
import {
  deleteAllGuideVocals,
  getGuideVocalUsage,
  getSettings,
  getSpeechModelStatus,
  getToolsStatus,
  installSeparationModel,
  installSpeechModel,
  installTools,
  listKnownSeparationModels,
  removeSeparationModel,
  removeSpeechModel,
  removeTools,
  updateSettings,
  updateYtDlp,
  type AppSettings,
  type InstalledSeparationModel,
  type InstalledSpeechModel,
  type LyricsMode,
  type ToolName,
  type ToolsStatus,
} from "../lib/ipc";
import { applyReducedMotion, applyTvMode } from "../display";
import { useNav, type Route } from "../nav";
import { useAsync } from "../useAsync";
import { PhoneAccess } from "./Queue";
import { TvSettings } from "../tv/remote";

type SettingsSection = NonNullable<Extract<Route, { name: "settings" }>["section"]>;

export function Settings({ section }: { section?: SettingsSection }) {
  const [load, reload] = useAsync(getSettings, []);
  const page = useRef<HTMLDivElement>(null);
  return (
    <div className="flex max-w-4xl flex-col gap-8">
      <h1 className="font-display text-5xl font-bold">Ajustes</h1>
      {load.status === "loading" && <LoadingState />}
      {load.status === "error" && <ErrorState title="Não foi possível carregar os ajustes" error={load.error} onRetry={reload} />}
      {load.status === "ready" && (
        <div ref={page} className="flex flex-col gap-8">
          <PageIndex root={page} />
          <Form initial={load.data} section={section} />
        </div>
      )}
    </div>
  );
}

/**
 * UX-16: ten cards on one page get an index, read from the cards' own headings (it never goes stale). Only section
 * headings: a closed dialog's title is in the DOM too (T-022-32). Names are kept, and the heading is found when used,
 * so a re-rendered card still works.
 */
function PageIndex({ root }: { root: RefObject<HTMLElement | null> }) {
  const sections = () => [...(root.current?.querySelectorAll<HTMLElement>("h2") ?? [])].filter((h) => !h.closest("dialog"));
  const [names, setNames] = useState<string[]>([]);
  useEffect(() => setNames(sections().map((h) => h.textContent ?? "")), []);
  const go = (name: string) => {
    const h = sections().find((x) => x.textContent === name);
    if (!h) return;
    if (!h.hasAttribute("tabindex")) h.tabIndex = -1; // focusable by script only
    h.focus();
  };
  return (
    <nav aria-label="Seções dos ajustes">
      <ul className="flex flex-wrap gap-2">
        {names.map((name) => (
          <li key={name}>
            <Button variant="ghost" onClick={() => go(name)}>
              {name}
            </Button>
          </li>
        ))}
      </ul>
    </nav>
  );
}

function Toggle({ label, hint, checked, onChange }: { label: string; hint?: string; checked: boolean; onChange: (v: boolean) => void }) {
  return (
    <label className="flex min-h-12 cursor-pointer items-start gap-4">
      <input
        type="checkbox"
        role="switch"
        checked={checked}
        onChange={(e) => onChange(e.currentTarget.checked)}
        className="mt-1 size-6 shrink-0 accent-(--color-accent)"
      />
      <span className="flex flex-col">
        <span className="font-medium">{label}</span>
        {hint && <span className="text-sm text-muted">{hint}</span>}
      </span>
    </label>
  );
}

function Form({ initial, section }: { initial: AppSettings; section?: SettingsSection }) {
  const toast = useToast();
  const { navigate } = useNav();
  const [s, setS] = useState(initial);

  // <html> follows the saved state, so a value Rust rejects is undone on screen too.
  useEffect(() => applyTvMode(s.tvMode), [s.tvMode]);
  useEffect(() => applyReducedMotion(s.reducedMotion), [s.reducedMotion]);

  const patch = async (p: Partial<AppSettings>) => {
    const before = s;
    setS({ ...s, ...p }); // optimistic; reverted on error
    try {
      setS(await updateSettings(p));
    } catch (e) {
      setS(before);
      toast(errorMessage(e), "error");
    }
  };

  return (
    <>
      <Card className="flex flex-col gap-5">
        <h2 className="font-display text-2xl font-semibold">Jogo</h2>
        <Select
          label="Dificuldade"
          hint="Quanto a afinação pode desviar para contar como acerto. O ranking separa por dificuldade."
          value={s.difficulty}
          onChange={(e) => patch({ difficulty: e.currentTarget.value as AppSettings["difficulty"] })}
          options={difficultyOptions}
        />
        <Select
          label="Painel de feedback no player"
          hint="Também muda com a tecla H durante a música."
          value={s.feedbackOverlay}
          onChange={(e) => patch({ feedbackOverlay: e.currentTarget.value as AppSettings["feedbackOverlay"] })}
          options={[
            { value: "full", label: "Completo (nota e afinação)" },
            { value: "compact", label: "Compacto (só pontuação)" },
            { value: "hidden", label: "Oculto" },
          ]}
        />
      </Card>

      <Card className="flex flex-col gap-5">
        <h2 className="font-display text-2xl font-semibold">Tela e acessibilidade</h2>
        <Toggle
          label="Texto grande"
          hint="Textos e botões maiores, para ver de longe. A tela da TV usa sempre texto grande."
          checked={s.tvMode}
          onChange={(v) => patch({ tvMode: v })}
        />
        <Select
          label="Reduzir movimento"
          value={s.reducedMotion}
          onChange={(e) => patch({ reducedMotion: e.currentTarget.value as AppSettings["reducedMotion"] })}
          options={[
            { value: "system", label: "Seguir o sistema" },
            { value: "on", label: "Sempre reduzir" },
            { value: "off", label: "Nunca reduzir" },
          ]}
        />
      </Card>

      <Card className="flex flex-col gap-5">
        <h2 className="font-display text-2xl font-semibold">Biblioteca</h2>
        <Toggle
          label="Procurar também nas subpastas"
          hint="Vale a partir da próxima atualização da biblioteca."
          checked={s.recursiveScan}
          onChange={(v) => patch({ recursiveScan: v })}
        />
      </Card>

      <Card className="flex flex-col gap-5">
        <h2 className="font-display text-2xl font-semibold">Atualizações</h2>
        <Toggle
          label="Verificar atualizações ao abrir"
          hint="Nada é instalado sem você confirmar. O app só usa a internet quando você pede ou liga a opção (YouTube, busca de letras, modelo de fala)."
          checked={s.autoCheckUpdates}
          onChange={(v) => patch({ autoCheckUpdates: v })}
        />
        <Button className="self-start" onClick={() => navigate({ name: "updates" })}>
          Verificar agora
        </Button>
      </Card>

      <AutoReference
        installed={s.separationModel ?? null}
        onChange={(m) => setS((cur) => ({ ...cur, separationModel: m }))}
        focus={section === "autoReference"}
      />
      <LyricsScoring s={s} patch={patch} onModel={(m) => setS((cur) => ({ ...cur, speechModel: m }))} focus={section === "lyrics"} />
      <TvSettings />
      <GuideVocals />
      <YoutubeTools focus={section === "youtube"} />
      <PhoneAccess />
    </>
  );
}

const day = new Intl.DateTimeFormat("pt-BR", { dateStyle: "short" });

/** SPEC-020 R4: how much disk the kept guide vocals take, and "Apagar todas" (after a confirmation). */
function GuideVocals() {
  const toast = useToast();
  const [load, reload] = useAsync(getGuideVocalUsage, []);
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(false);
  const removeAll = async () => {
    setBusy(true);
    try {
      await deleteAllGuideVocals();
      toast("Vozes guia apagadas.", "success");
      reload();
    } catch (e) {
      toast(errorMessage(e), "error");
    } finally {
      setBusy(false);
      setConfirm(false);
    }
  };
  const usage = load.status === "ready" ? load.data : null;
  return (
    <Card role="region" aria-label="Voz guia" className="flex flex-col gap-4">
      <h2 className="font-display text-2xl font-semibold">Voz guia</h2>
      <p className="text-muted">
        A voz original de cada música, separada quando o app gera a referência ou a letra, fica guardada só neste computador (cerca
        de 3 MB por música). Você pode preparar ou apagar a de cada música na página dela.
      </p>
      {load.status === "loading" && <LoadingState label="Calculando o espaço…" />}
      {load.status === "error" && <ErrorState title="Não foi possível ler o espaço usado" error={load.error} onRetry={reload} />}
      {usage && (
        <p className="font-semibold">
          {usage.count === 0 ? "Nenhuma voz guia guardada." : `${usage.count} ${usage.count === 1 ? "música" : "músicas"}, ${formatMB(usage.bytes)}.`}
        </p>
      )}
      {usage && usage.count > 0 && (
        <Button variant="danger" className="self-start" disabled={busy} onClick={() => setConfirm(true)}>
          Apagar todas
        </Button>
      )}
      <Dialog open={confirm} onClose={() => setConfirm(false)} title="Apagar todas as vozes guia?">
        <p className="mb-6 text-muted">As referências, letras e o histórico ficam. Para ouvir de novo, use "Preparar voz guia".</p>
        <div className="flex justify-end gap-3">
          <Button variant="ghost" onClick={() => setConfirm(false)}>
            Cancelar
          </Button>
          <Button variant="danger" disabled={busy} onClick={removeAll}>
            Apagar todas
          </Button>
        </div>
      </Dialog>
    </Card>
  );
}

/** SPEC-012 R1/R8: third-party separation model, downloaded by the user, checked by SHA-256 in Rust. */
function AutoReference({
  installed,
  onChange,
  focus,
}: {
  installed: InstalledSeparationModel | null;
  onChange: (m: InstalledSeparationModel | null) => void;
  focus: boolean;
}) {
  const toast = useToast();
  const [known, reload] = useAsync(listKnownSeparationModels, []);
  const [accepted, setAccepted] = useState(false);
  const [busy, setBusy] = useState(false);
  const title = useRef<HTMLHeadingElement>(null);

  useEffect(() => {
    if (focus) title.current?.focus(); // arrived from "Gerar automaticamente" without a model
  }, [focus]);

  const install = async () => {
    let path: string | null;
    try {
      path = await open({
        multiple: false,
        directory: false,
        title: "Escolha o modelo baixado",
        filters: [{ name: "Modelo ONNX", extensions: ["onnx"] }],
      });
    } catch (e) {
      pluginFailed(PICKER_FAILED, toast)(e);
      return;
    }
    if (!path) return;
    setBusy(true);
    try {
      const m = await installSeparationModel(path, accepted);
      onChange(m);
      setAccepted(false);
      toast(`Modelo ${m.name} instalado.`, "success");
    } catch (e) {
      toast(errorMessage(e), "error");
    } finally {
      setBusy(false);
    }
  };

  const remove = async () => {
    setBusy(true);
    try {
      await removeSeparationModel();
      onChange(null);
      toast("Modelo removido.", "success");
    } catch (e) {
      toast(errorMessage(e), "error");
    } finally {
      setBusy(false);
    }
  };

  return (
    <Card className="flex flex-col gap-5">
      <h2 ref={title} tabIndex={-1} className="font-display text-2xl font-semibold">
        Referência automática
      </h2>
      <p className="text-muted">
        Com um modelo de separação de voz, o app ouve a voz do próprio vídeo e escreve as notas para você. O resultado pode
        ter erros: confira sobre o vídeo e valide antes de valer ranking.
      </p>
      {installed ? (
        <div className="flex flex-wrap items-center justify-between gap-4 rounded-md bg-surface-2 px-4 py-3">
          <p>
            <strong>{installed.name}</strong> <span className="text-muted">· instalado em {day.format(installed.acceptedMs)}</span>
          </p>
          <Button variant="danger" disabled={busy} onClick={remove}>
            Remover
          </Button>
        </div>
      ) : (
        <>
          {known.status === "loading" && <LoadingState label="Carregando modelos…" />}
          {known.status === "error" && <ErrorState title="Não foi possível listar os modelos" error={known.error} onRetry={reload} />}
          {known.status === "ready" && (
            // UX-06: four numbered steps in order; the file name and the hash only for whoever wants them.
            <ol className="flex flex-col gap-4">
              <li className="flex flex-col gap-2">
                <p className="font-semibold">1. Leia a página do projeto (créditos e termos).</p>
                {known.data.map((m) => (
                  <div key={m.id} className="flex flex-col gap-2 rounded-md bg-surface-2 px-4 py-3">
                    <p className="font-semibold">
                      {m.name} <span className="font-normal text-muted">· {formatMB(m.sizeBytes)}</span>
                    </p>
                    <p className="text-sm">Licença: {m.license}</p>
                    <details className="text-sm text-muted">
                      <summary className="min-h-12 cursor-pointer content-center">Detalhes técnicos</summary>
                      <p className="break-all">
                        Arquivo {m.fileName} · SHA-256 {m.id}
                      </p>
                    </details>
                    <Button className="self-start" onClick={() => openUrl(m.pageUrl).catch(pluginFailed(BROWSER_FAILED, toast))}>
                      Abrir página do projeto
                    </Button>
                  </div>
                ))}
              </li>
              <li className="flex flex-col items-start gap-2">
                <p className="font-semibold">2. Baixe o arquivo do modelo pelo navegador.</p>
                {/* Order matters: credits/terms first, then the file (the browser downloads it, never the app). */}
                {known.data.map((m) => (
                  <Button key={m.id} onClick={() => openUrl(m.sourceUrl).catch(pluginFailed(BROWSER_FAILED, toast))}>
                    {known.data.length > 1 ? `Baixar ${m.name}` : "Baixar o arquivo do modelo"}
                  </Button>
                ))}
                <p className="text-sm text-muted">
                  O modelo é de terceiros: o download acontece no seu navegador. O app nunca baixa nem envia o modelo e só aceita
                  os arquivos listados acima.
                </p>
              </li>
              <li className="flex flex-col gap-2">
                <p className="font-semibold">3. Aceite os termos.</p>
                <label className="flex min-h-12 cursor-pointer items-start gap-4">
                  <input
                    type="checkbox"
                    checked={accepted}
                    onChange={(e) => setAccepted(e.currentTarget.checked)}
                    className="mt-1 size-6 shrink-0 accent-(--color-accent)"
                  />
                  <span>Li e aceito os termos da fonte; o modelo é de terceiros e o uso é de minha responsabilidade.</span>
                </label>
              </li>
              <li className="flex flex-col items-start gap-2">
                <p className="font-semibold">4. Escolha o arquivo baixado.</p>
                <Button variant="primary" disabled={!accepted || busy} onClick={install}>
                  {busy ? "Conferindo o arquivo…" : "Escolher arquivo baixado…"}
                </Button>
                {!accepted && <p className="text-sm text-muted">Marque o aceite no passo 3 para escolher o arquivo.</p>}
              </li>
            </ol>
          )}
        </>
      )}
    </Card>
  );
}

/** SPEC-018 R6/R10 + SPEC-019 R2: lyrics mode, LRCLIB consent, speech model and what happens to the voice. */
function LyricsScoring({
  s,
  patch,
  onModel,
  focus,
}: {
  s: AppSettings;
  patch: (p: Partial<AppSettings>) => Promise<void>;
  onModel: (m: InstalledSpeechModel | null) => void;
  focus: boolean;
}) {
  const toast = useToast();
  const [known, reload] = useAsync(getSpeechModelStatus, []);
  const [accepted, setAccepted] = useState(false);
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<number | null>(null);
  const title = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (focus) title.current?.focus(); // arrived from the song page ("Gerar da voz" / lyrics mode without the model)
  }, [focus]);

  const mode = s.lyricsScoring ?? "off";
  const installed = s.speechModel ?? null;

  const install = async () => {
    setBusy(true);
    setProgress(0);
    try {
      const m = await installSpeechModel(accepted, setProgress);
      onModel(m);
      setAccepted(false);
      toast(`Modelo ${m.name} instalado.`, "success");
    } catch (e) {
      toast(errorMessage(e), "error");
    } finally {
      setBusy(false);
      setProgress(null);
    }
  };
  const remove = async () => {
    setBusy(true);
    try {
      await removeSpeechModel();
      onModel(null);
      toast("Modelo de fala removido.", "success");
    } catch (e) {
      toast(errorMessage(e), "error");
    } finally {
      setBusy(false);
    }
  };

  return (
    <Card className="flex flex-col gap-5">
      <h2 ref={title} tabIndex={-1} className="font-display text-2xl font-semibold">
        Pontuação pela letra
      </h2>
      <p className="text-muted">
        Opcional: além da afinação, o app confere se você cantou a letra certa. Precisa de uma letra na página da música e do
        modelo de reconhecimento de fala abaixo.
      </p>
      <fieldset className="flex flex-col gap-3">
        <legend className="font-medium">Modo</legend>
        <p className="mb-2 text-sm text-muted">Exige o teste de vazamento aprovado.</p>
        {(Object.keys(lyricsModeText) as LyricsMode[]).map((m) => (
          <label key={m} className="flex min-h-12 cursor-pointer items-start gap-4">
            <input
              type="radio"
              name="lyrics-mode"
              value={m}
              checked={mode === m}
              onChange={() => patch({ lyricsScoring: m })}
              className="mt-1 size-6 shrink-0 accent-(--color-accent)"
            />
            <span className="flex flex-col">
              <span className="font-medium">{lyricsModeText[m].label}</span>
              <span className="text-sm text-muted">{lyricsModeText[m].hint}</span>
            </span>
          </label>
        ))}
      </fieldset>
      {mode !== "off" && !installed && (
        <p role="note" className="rounded-md border border-warning/50 px-4 py-3">
          Sem o modelo de fala, as músicas continuam valendo só pela afinação. Instale o modelo abaixo.
        </p>
      )}
      <Toggle
        label="Buscar letras na internet"
        hint="Usa o LRCLIB, um banco de letras gratuito. Só o título, o artista e a duração da música saem do seu PC."
        checked={s.lyricsOnline ?? false}
        onChange={(v) => patch({ lyricsOnline: v })}
      />
      <p className="rounded-md bg-surface-2 px-4 py-3 text-sm">
        Privacidade: no modo letra, sua voz fica só na memória do PC até o fim da música, para reconhecer as palavras, e depois é
        descartada. A voz não é gravada; ficam salvos só a nota e o texto reconhecido em cada linha.
      </p>

      <h3 className="font-display text-xl font-semibold">Modelo de reconhecimento de fala</h3>
      {installed ? (
        <div className="flex flex-wrap items-center justify-between gap-4 rounded-md bg-surface-2 px-4 py-3">
          <p>
            <strong>{installed.name}</strong> <span className="text-muted">· instalado em {day.format(installed.acceptedMs)}</span>
          </p>
          <Button variant="danger" disabled={busy} onClick={remove}>
            Remover modelo de fala
          </Button>
        </div>
      ) : (
        <>
          {known.status === "loading" && <LoadingState label="Carregando modelos…" />}
          {known.status === "error" && <ErrorState title="Não foi possível listar os modelos" error={known.error} onRetry={reload} />}
          {known.status === "ready" && (
            <ul aria-label="Modelos de fala" className="flex flex-col gap-3">
              {known.data.known.map((m) => (
                <li key={m.id} className="flex flex-col gap-1.5 rounded-md bg-surface-2 px-4 py-3">
                  <p className="font-semibold">
                    {m.name} <span className="font-normal text-muted">· {formatMB(m.sizeBytes)}</span>
                  </p>
                  <p className="text-sm">Licença: {m.license}</p>
                  {m.languages.length > 0 && <p className="text-sm">Idiomas: {m.languages.join(", ")}</p>}
                  <a
                    href={m.pageUrl}
                    onClick={(e) => {
                      e.preventDefault();
                      openUrl(m.pageUrl).catch(pluginFailed(BROWSER_FAILED, toast));
                    }}
                    className="self-start text-sm break-all text-info underline"
                  >
                    Página do projeto: {m.pageUrl}
                  </a>
                </li>
              ))}
            </ul>
          )}
          <p className="text-sm text-muted">
            O app baixa o modelo da conversão ONNX da onnx-community no Hugging Face (pesos da OpenAI, licença MIT) e confere cada arquivo antes de usar. O reconhecimento roda no seu PC, sem internet.
          </p>
          <label className="flex min-h-12 cursor-pointer items-start gap-4">
            <input
              type="checkbox"
              checked={accepted}
              onChange={(e) => setAccepted(e.currentTarget.checked)}
              className="mt-1 size-6 shrink-0 accent-(--color-accent)"
            />
            <span>Aceito a licença do modelo de fala; ele é de terceiros.</span>
          </label>
          {progress != null && <Progress label="Download do modelo de fala" value={progress} />}
          <Button className="self-start" variant="primary" disabled={!accepted || busy} onClick={install}>
            {busy ? "Baixando e conferindo…" : "Instalar modelo de fala"}
          </Button>
        </>
      )}
    </Card>
  );
}

const toolText: Record<ToolName, { name: string; what: string }> = {
  ytDlp: { name: "yt-dlp", what: "Busca e baixa os vídeos do YouTube." },
  ffmpeg: { name: "ffmpeg", what: "Junta áudio e vídeo e lê o áudio para preparar a referência." },
};
/** ADR-0005 "Risco aceito": shown before the acceptance checkbox. */
export const YOUTUBE_NOTICE =
  "Os Termos de Serviço do YouTube proíbem baixar conteúdo sem permissão do YouTube ou de quem tem os direitos, e o uso pode violar direitos autorais, conforme o conteúdo e o país. Use só com vídeos que você pode baixar. A responsabilidade de cada uso é sua.";
/** SPEC-015 R1, verbatim. */
export const YOUTUBE_TERMS =
  "Entendo que baixar vídeos pode violar os termos do YouTube e direitos autorais; o uso é de minha responsabilidade";

/** SPEC-015 R1/R2: third-party tools downloaded by the app (pinned SHA-256 checked in Rust), after the user accepts. */
function YoutubeTools({ focus }: { focus: boolean }) {
  const toast = useToast();
  const [load, reload] = useAsync(getToolsStatus, []);
  const [status, setStatus] = useState<ToolsStatus | null>(null);
  const [accepted, setAccepted] = useState(false);
  const [busy, setBusy] = useState<null | "install" | "update" | "remove">(null);
  const [progress, setProgress] = useState<Partial<Record<ToolName, number>>>({});
  const title = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (focus) title.current?.focus(); // arrived from "Adicionar do YouTube" without the tools
  }, [focus]);
  useEffect(() => {
    if (load.status === "ready") setStatus(load.data);
  }, [load]);

  const run = async (kind: NonNullable<typeof busy>, fn: () => Promise<ToolsStatus | void>, done: (s: ToolsStatus | void) => string) => {
    setBusy(kind);
    try {
      const s = await fn();
      if (s) setStatus(s);
      toast(done(s), "success");
    } catch (e) {
      toast(errorMessage(e), "error");
    } finally {
      setBusy(null);
      setProgress({});
    }
  };
  const install = () =>
    run(
      "install",
      () => installTools(accepted, (p) => setProgress((cur) => ({ ...cur, [p.tool]: p.fraction }))),
      () => "Ferramentas do YouTube instaladas.",
    );
  const update = () => run("update", updateYtDlp, (s) => (s?.installed ? `yt-dlp atualizado: versão ${s.installed.ytDlpVersion}.` : "yt-dlp atualizado."));
  const remove = () =>
    run(
      "remove",
      async () => {
        await removeTools();
        setStatus((cur) => (cur ? { ...cur, installed: null } : cur));
        setAccepted(false);
      },
      () => "Ferramentas do YouTube removidas.",
    );

  const installed = status?.installed ?? null;
  return (
    <Card className="flex flex-col gap-5">
      <h2 ref={title} tabIndex={-1} className="font-display text-2xl font-semibold">
        YouTube
      </h2>
      <p className="text-muted">
        Com duas ferramentas gratuitas de terceiros, você salva músicas na biblioteca colando um link ou buscando no YouTube, e a fila
        prepara a referência sozinha. O app baixa as ferramentas dos sites oficiais e confere cada arquivo antes de usar.
      </p>
      {load.status === "loading" && !status && <LoadingState label="Carregando ferramentas…" />}
      {load.status === "error" && !status && <ErrorState title="Não foi possível ver as ferramentas" error={load.error} onRetry={reload} />}
      {status && (
        <ul aria-label="Ferramentas do YouTube" className="flex flex-col gap-3">
          {status.known.map((t) => (
            <li key={t.name} className="flex flex-col gap-1.5 rounded-md bg-surface-2 px-4 py-3">
              <p className="font-semibold">
                {toolText[t.name].name}{" "}
                <span className="font-normal text-muted">
                  · versão {installed ? (t.name === "ytDlp" ? installed.ytDlpVersion : installed.ffmpegVersion) : t.version} · {formatMB(t.sizeBytes)}
                </span>
              </p>
              <p className="text-sm">{toolText[t.name].what}</p>
              <p className="text-sm">Licença: {t.license}</p>
              <a
                href={t.sourceUrl}
                onClick={(e) => {
                  e.preventDefault();
                  openUrl(t.sourceUrl).catch(pluginFailed(BROWSER_FAILED, toast));
                }}
                className="self-start text-sm break-all text-info underline"
              >
                Fonte oficial: {t.sourceUrl}
              </a>
              {busy === "install" && (
                <Progress label={`Download do ${toolText[t.name].name}`} value={progress[t.name] ?? 0} />
              )}
            </li>
          ))}
        </ul>
      )}
      {status && installed && (
        <div className="flex flex-wrap items-center justify-between gap-4 rounded-md bg-surface-2 px-4 py-3">
          <p>
            Instaladas em {day.format(installed.acceptedMs)}. Se um download do YouTube falhar, atualize o yt-dlp primeiro.
          </p>
          <div className="flex flex-wrap gap-3">
            <Button disabled={busy != null} onClick={update}>
              {busy === "update" ? "Atualizando…" : "Atualizar yt-dlp"}
            </Button>
            <Button variant="danger" disabled={busy != null} onClick={remove}>
              Remover
            </Button>
          </div>
        </div>
      )}
      {status && !installed && (
        <>
          <p role="note" className="rounded-md border border-warning/50 px-4 py-3">
            {YOUTUBE_NOTICE}
          </p>
          <label className="flex min-h-12 cursor-pointer items-start gap-4">
            <input
              type="checkbox"
              checked={accepted}
              onChange={(e) => setAccepted(e.currentTarget.checked)}
              className="mt-1 size-6 shrink-0 accent-(--color-accent)"
            />
            <span>{YOUTUBE_TERMS}</span>
          </label>
          <Button className="self-start" variant="primary" disabled={!accepted || busy != null} onClick={install}>
            {busy === "install" ? "Baixando e conferindo…" : "Instalar"}
          </Button>
        </>
      )}
    </Card>
  );
}
