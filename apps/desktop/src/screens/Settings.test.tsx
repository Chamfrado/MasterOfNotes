import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../components/ui";
import * as ipc from "../lib/ipc";
import { NavContext } from "../nav";
import { Home } from "./Home";
import { Settings } from "./Settings";
import { Updates } from "./Updates";

vi.mock("../lib/ipc", () => ({
  listSongs: vi.fn(() => Promise.resolve([])), // Home's Preparação (UX-01)
  getSettings: vi.fn(),
  updateSettings: vi.fn(),
  listKnownSeparationModels: vi.fn(),
  installSeparationModel: vi.fn(),
  removeSeparationModel: vi.fn(),
  getToolsStatus: vi.fn(),
  installTools: vi.fn(),
  updateYtDlp: vi.fn(),
  removeTools: vi.fn(),
  getLanStatus: vi.fn(),
  getSpeechModelStatus: vi.fn(),
  installSpeechModel: vi.fn(),
  removeSpeechModel: vi.fn(),
  getGuideVocalUsage: vi.fn(),
  deleteAllGuideVocals: vi.fn(),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
import { open } from "@tauri-apps/plugin-dialog";
vi.mock("@tauri-apps/api/app", () => ({ getVersion: () => Promise.resolve("0.1.0") }));
vi.mock("@tauri-apps/plugin-updater", () => ({ check: vi.fn() }));
import { check, type Update } from "@tauri-apps/plugin-updater";
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn().mockResolvedValue(undefined) }));
import { openUrl } from "@tauri-apps/plugin-opener";

const base = {
  libraryFolder: "C:/k",
  recursiveScan: true,
  inputDeviceId: null,
  noiseFloorDbfs: -50,
  latencyOffsetMs: 0,
  difficulty: "normal",
  videoVolume: 0.8,
  reducedMotion: "system",
  feedbackOverlay: "full",
  autoCheckUpdates: false,
  leakCheck: null,
  tvMode: false,
  updateConsentAsked: false,
} as ipc.AppSettings;
const model: ipc.KnownSeparationModel = {
  id: "ab12cd34",
  name: "Separador Vocal X",
  fileName: "vocals-x.onnx",
  sizeBytes: 67_108_864,
  pageUrl: "https://example.org/vocals-x",
  sourceUrl: "https://example.org/vocals-x/model.onnx",
  license: "MIT; pesos de terceiros",
};
const speech: ipc.KnownSpeechModel = {
  id: "fala-base",
  name: "Fala Base",
  sizeBytes: 150_994_944,
  license: "MIT",
  pageUrl: "https://example.org/fala-base",
  languages: ["pt", "en"],
};
const tools: ipc.KnownTool[] = [
  { name: "ytDlp", version: "2026.11.01", sizeBytes: 18_874_368, sourceUrl: "https://example.org/yt-dlp/releases", license: "Unlicense (domínio público)" },
  { name: "ffmpeg", version: "7.1", sizeBytes: 83_886_080, sourceUrl: "https://example.org/ffmpeg/builds", license: "GPL; código-fonte na página oficial" },
];
const nav = { route: { name: "settings" as const }, navigate: vi.fn(), replace: vi.fn(), back: vi.fn() };
const wrap = (ui: React.ReactNode) =>
  render(
    <NavContext.Provider value={nav}>
      <ToastProvider>{ui}</ToastProvider>
    </NavContext.Provider>,
  );

beforeEach(() => {
  vi.clearAllMocks();
  delete document.documentElement.dataset.tv;
  delete document.documentElement.dataset.reducedMotion;
  vi.mocked(ipc.getSettings).mockResolvedValue(base);
  vi.mocked(ipc.listKnownSeparationModels).mockResolvedValue([model]);
  vi.mocked(ipc.getToolsStatus).mockResolvedValue({ known: tools, installed: null });
  vi.mocked(ipc.getLanStatus).mockResolvedValue(null);
  vi.mocked(ipc.getSpeechModelStatus).mockResolvedValue({ known: [speech], installed: null });
  vi.mocked(ipc.getGuideVocalUsage).mockResolvedValue({ count: 0, bytes: 0 });
});

describe("Settings → Voz guia (SPEC-020 R4)", () => {
  it("shows the total kept, and 'Apagar todas' asks before deleting", async () => {
    vi.mocked(ipc.getGuideVocalUsage).mockResolvedValueOnce({ count: 3, bytes: 9_437_184 }).mockResolvedValue({ count: 0, bytes: 0 });
    vi.mocked(ipc.deleteAllGuideVocals).mockResolvedValue();
    wrap(<Settings />);
    const card = await screen.findByRole("region", { name: "Voz guia" });
    expect(await within(card).findByText("3 músicas, 9 MB.")).toBeInTheDocument();
    await userEvent.click(within(card).getByRole("button", { name: "Apagar todas" }));
    const dialog = screen.getByRole("dialog", { name: "Apagar todas as vozes guia?" });
    expect(ipc.deleteAllGuideVocals).not.toHaveBeenCalled();
    await userEvent.click(within(dialog).getByRole("button", { name: "Apagar todas" }));
    expect(ipc.deleteAllGuideVocals).toHaveBeenCalledTimes(1);
    expect(await within(card).findByText("Nenhuma voz guia guardada.")).toBeInTheDocument();
    expect(within(card).queryByRole("button", { name: "Apagar todas" })).toBeNull();
  });
});

describe("Settings → Referência automática (SPEC-012 R1)", () => {
  it("lists the known model with license and size, links to its source, and needs the terms before choosing a file", async () => {
    vi.mocked(open).mockResolvedValue("C:/Downloads/vocals-x.onnx");
    vi.mocked(ipc.installSeparationModel).mockResolvedValue({ id: "ab12cd34", name: "Separador Vocal X", acceptedMs: 0 });
    wrap(<Settings />);
    expect(await screen.findByText("Separador Vocal X")).toBeInTheDocument();
    expect(screen.getByText("Licença: MIT; pesos de terceiros")).toBeInTheDocument();
    expect(screen.getByText(/64 MB/)).toBeInTheDocument();
    // UX-06: four numbered steps; the file name and hash tucked in "Detalhes técnicos"; the disabled button says why.
    expect(screen.getAllByText(/^[1-4]\. /).map((p) => p.textContent?.slice(0, 2))).toEqual(["1.", "2.", "3.", "4."]);
    expect(screen.getByText(/SHA-256/).closest("details")).not.toBeNull();
    expect(screen.getByText("Marque o aceite no passo 3 para escolher o arquivo.")).toBeInTheDocument();
    const page = screen.getByRole("button", { name: "Abrir página do projeto" });
    const download = screen.getByRole("button", { name: "Baixar o arquivo do modelo" });
    expect(page.compareDocumentPosition(download) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy(); // terms first
    await userEvent.click(page);
    expect(openUrl).toHaveBeenLastCalledWith("https://example.org/vocals-x");
    await userEvent.click(download);
    expect(openUrl).toHaveBeenLastCalledWith("https://example.org/vocals-x/model.onnx");

    const choose = screen.getByRole("button", { name: "Escolher arquivo baixado…" });
    expect(choose).toBeDisabled();
    await userEvent.click(screen.getByRole("checkbox", { name: /Li e aceito os termos da fonte/ }));
    expect(screen.queryByText("Marque o aceite no passo 3 para escolher o arquivo.")).toBeNull();
    await userEvent.click(choose);
    expect(open).toHaveBeenCalledWith(expect.objectContaining({ filters: [{ name: "Modelo ONNX", extensions: ["onnx"] }] }));
    expect(ipc.installSeparationModel).toHaveBeenCalledWith("C:/Downloads/vocals-x.onnx", true);
    expect(await screen.findByText(/instalado em/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Remover" })).toBeInTheDocument();
  });

  it("shows Rust's refusal of an unknown file and stays uninstalled", async () => {
    vi.mocked(open).mockResolvedValue("C:/Downloads/outro.onnx");
    vi.mocked(ipc.installSeparationModel).mockRejectedValue({ code: "unknown_model", message: "Este arquivo não é um modelo conhecido." });
    wrap(<Settings />);
    await userEvent.click(await screen.findByRole("checkbox", { name: /Li e aceito/ }));
    await userEvent.click(screen.getByRole("button", { name: "Escolher arquivo baixado…" }));
    expect(await screen.findByText("Este arquivo não é um modelo conhecido.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Remover" })).not.toBeInTheDocument();
  });

  it("shows the installed model and removes it", async () => {
    vi.mocked(ipc.getSettings).mockResolvedValue({
      ...base,
      separationModel: { id: "ab12cd34", name: "Separador Vocal X", acceptedMs: Date.UTC(2026, 10, 20, 12) },
    });
    vi.mocked(ipc.removeSeparationModel).mockResolvedValue();
    wrap(<Settings />);
    expect(await screen.findByText("· instalado em 20/11/2026")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Remover" }));
    expect(ipc.removeSeparationModel).toHaveBeenCalled();
    expect(await screen.findByRole("button", { name: "Escolher arquivo baixado…" })).toBeDisabled();
  });

  it("focuses the section when opened from the Reference screen", async () => {
    wrap(<Settings section="autoReference" />);
    await vi.waitFor(() => expect(screen.getByRole("heading", { name: "Referência automática" })).toHaveFocus());
  });
});

describe("Settings", () => {
  it("persists game settings through updateSettings", async () => {
    vi.mocked(ipc.updateSettings).mockImplementation((p) => Promise.resolve({ ...base, ...p }));
    wrap(<Settings />);
    await userEvent.selectOptions(await screen.findByRole("combobox", { name: "Dificuldade" }), "hard");
    expect(screen.getByText("Nada é instalado sem você confirmar. O app só usa a internet quando você pede ou liga a opção (YouTube, busca de letras, modelo de fala).")).toBeInTheDocument();
    expect(ipc.updateSettings).toHaveBeenCalledWith({ difficulty: "hard" });
    await userEvent.click(screen.getByRole("switch", { name: /Procurar também nas subpastas/ }));
    expect(ipc.updateSettings).toHaveBeenCalledWith({ recursiveScan: false });
    await userEvent.click(screen.getByRole("switch", { name: /Verificar atualizações ao abrir/ }));
    expect(ipc.updateSettings).toHaveBeenCalledWith({ autoCheckUpdates: true });
  });

  it("applies reduced motion and TV mode to <html> immediately", async () => {
    vi.mocked(ipc.updateSettings).mockImplementation((p) => Promise.resolve({ ...base, ...p }));
    wrap(<Settings />);
    await userEvent.selectOptions(await screen.findByRole("combobox", { name: "Reduzir movimento" }), "on");
    expect(document.documentElement.dataset.reducedMotion).toBe("on");
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Reduzir movimento" }), "system");
    expect(document.documentElement.dataset.reducedMotion).toBeUndefined();
    await userEvent.click(screen.getByRole("switch", { name: /Texto grande/ }));
    expect(document.documentElement.dataset.tv).toBe("on");
    expect(ipc.updateSettings).toHaveBeenCalledWith({ tvMode: true });
  });

  it("undoes TV mode on screen when Rust rejects it", async () => {
    vi.mocked(ipc.updateSettings).mockRejectedValue({ code: "invalid_setting", message: "Valor inválido." });
    wrap(<Settings />);
    await userEvent.click(await screen.findByRole("switch", { name: /Texto grande/ }));
    expect(await screen.findByText("Valor inválido.")).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: /Texto grande/ })).not.toBeChecked();
    expect(document.documentElement.dataset.tv).toBeUndefined();
  });

  it("reverts and reports when Rust rejects a value", async () => {
    vi.mocked(ipc.updateSettings).mockRejectedValue({ code: "invalid_setting", message: "Valor inválido." });
    wrap(<Settings />);
    const select = await screen.findByRole("combobox", { name: "Dificuldade" });
    await userEvent.selectOptions(select, "easy");
    expect(await screen.findByText("Valor inválido.")).toBeInTheDocument();
    expect(select).toHaveValue("normal");
  });
});

describe("Settings → index (UX-16)", () => {
  it("lists the sections from their own headings; a click takes the keyboard to that section", async () => {
    wrap(<Settings />);
    const index = await screen.findByRole("navigation", { name: "Seções dos ajustes" });
    const names = (await within(index).findAllByRole("button")).map((b) => b.textContent);
    expect(names).toEqual(expect.arrayContaining(["Jogo", "Tela e acessibilidade", "Referência automática", "YouTube", "Tela da TV"]));
    // T-022-32: only section headings, never a closed dialog's title (it is in the DOM too).
    expect(names.filter((n) => n.endsWith("?"))).toEqual([]);
    const sectionHeadings = [...document.querySelectorAll("h2")].filter((h) => !h.closest("dialog")).map((h) => h.textContent);
    expect(names).toEqual(sectionHeadings);
    await userEvent.click(within(index).getByRole("button", { name: "YouTube" }));
    expect(screen.getByRole("heading", { level: 2, name: "YouTube" })).toHaveFocus();
  });
});

describe("Home update consent", () => {
  it("asks once; yes turns on autoCheckUpdates", async () => {
    vi.mocked(ipc.updateSettings).mockResolvedValue({ ...base, autoCheckUpdates: true, updateConsentAsked: true });
    const { unmount } = wrap(<Home />);
    // Updates are not the only internet use (YouTube since 0.2.0; lyrics and the speech model since 0.3.0).
    expect(await screen.findByRole("region", { name: "Atualizações automáticas" })).toHaveTextContent(
      "O app só usa a internet quando você pede ou liga a opção (YouTube, busca de letras, modelo de fala).",
    );
    await userEvent.click(await screen.findByRole("button", { name: "Sim, verificar" }));
    expect(ipc.updateSettings).toHaveBeenCalledWith({ autoCheckUpdates: true, updateConsentAsked: true });
    expect(screen.queryByRole("region", { name: "Atualizações automáticas" })).not.toBeInTheDocument();
    unmount();
    vi.mocked(ipc.getSettings).mockResolvedValue({ ...base, updateConsentAsked: true });
    wrap(<Home />);
    await screen.findByRole("heading", { name: "Preparação" });
    expect(screen.queryByRole("region", { name: "Atualizações automáticas" })).not.toBeInTheDocument();
  });
  it("'Agora não' keeps it off and does not ask again", async () => {
    vi.mocked(ipc.updateSettings).mockResolvedValue({ ...base, updateConsentAsked: true });
    wrap(<Home />);
    await userEvent.click(await screen.findByRole("button", { name: "Agora não" }));
    expect(ipc.updateSettings).toHaveBeenCalledWith({ updateConsentAsked: true });
    expect(screen.queryByRole("region", { name: "Atualizações automáticas" })).not.toBeInTheDocument();
  });
  it("is not shown when settings say it was already asked, and TV mode follows settings", async () => {
    vi.mocked(ipc.getSettings).mockResolvedValue({ ...base, updateConsentAsked: true, tvMode: true });
    wrap(<Home />);
    await screen.findByRole("heading", { name: "Preparação" });
    expect(screen.queryByRole("region", { name: "Atualizações automáticas" })).not.toBeInTheDocument();
    wrap(<Settings />);
    expect(await screen.findByRole("switch", { name: /Texto grande/ })).toBeChecked();
  });
});

describe("Updates", () => {
  it("says when the app is current", async () => {
    vi.mocked(check).mockResolvedValue(null);
    wrap(<Updates />);
    expect(await screen.findByText("Você já está na versão mais recente.")).toBeInTheDocument();
    expect(screen.getByText("Versão instalada: 0.1.0")).toBeInTheDocument();
  });

  it("shows notes, downloads with progress, and installs only after confirmation", async () => {
    const update = {
      version: "0.2.0",
      body: "Modo dueto",
      download: vi.fn(async (on: (e: unknown) => void) => {
        on({ event: "Started", data: { contentLength: 2_097_152 } });
        on({ event: "Progress", data: { chunkLength: 1_048_576 } });
        on({ event: "Progress", data: { chunkLength: 1_048_576 } });
        on({ event: "Finished" });
      }),
      install: vi.fn(() => Promise.resolve()),
      close: vi.fn(() => Promise.resolve()),
    };
    vi.mocked(check).mockResolvedValue(update as unknown as Update);
    wrap(<Updates />);
    expect(await screen.findByRole("heading", { name: "Versão 0.2.0 disponível" })).toBeInTheDocument();
    expect(screen.getByText("Modo dueto")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Baixar atualização" }));
    expect(update.download).toHaveBeenCalled();
    const dialog = await screen.findByRole("dialog", { name: "Instalar agora?" });
    expect(update.install).not.toHaveBeenCalled();
    await userEvent.click(within(dialog).getByRole("button", { name: "Instalar e reiniciar" }));
    expect(update.install).toHaveBeenCalled();
  });

  it("says updates are not configured when the build has no updater (no pubkey)", async () => {
    vi.mocked(check).mockRejectedValue("plugin updater not found");
    wrap(<Updates />);
    expect(await screen.findByText(/Atualizações automáticas ainda não estão configuradas nesta versão/)).toBeInTheDocument();
    expect(screen.queryByText(/plugin updater not found/)).not.toBeInTheDocument();
  });

  it("explains failures (network / signature) and keeps the app usable", async () => {
    vi.mocked(check).mockRejectedValue("error sending request for url");
    wrap(<Updates />);
    expect(await screen.findByText(/O app continua funcionando normalmente\./)).toBeInTheDocument();
    expect(screen.getByText(/error sending request for url/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Tentar de novo" })).toBeInTheDocument();
  });

  it("treats a missing release manifest (404, pre-releases only) as no new version, with a link to the releases page", async () => {
    vi.mocked(check).mockRejectedValue("Could not fetch a valid release JSON from the remote");
    wrap(<Updates />);
    expect(await screen.findByText("Nenhuma versão nova pelo canal de atualizações automáticas.")).toBeInTheDocument();
    expect(screen.queryByText(/Could not fetch/)).not.toBeInTheDocument();
    expect(screen.queryByText(/Não foi possível verificar/)).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Abrir página de versões" }));
    expect(openUrl).toHaveBeenCalledWith("https://github.com/Chamfrado/MasterOfNotes/releases");
  });
});

describe("Settings → YouTube (SPEC-015 R1/R2)", () => {
  it("shows each tool with version, size, license and official link; installs only after the acceptance, with progress", async () => {
    let report: ((p: ipc.ToolsProgress) => void) | undefined;
    let finish: ((s: ipc.ToolsStatus) => void) | undefined;
    vi.mocked(ipc.installTools).mockImplementation((_accept, onProgress) => {
      report = onProgress;
      return new Promise((resolve) => (finish = resolve));
    });
    wrap(<Settings />);
    const list = await screen.findByRole("list", { name: "Ferramentas do YouTube" });
    expect(list).toHaveTextContent("yt-dlp · versão 2026.11.01 · 18 MB");
    expect(list).toHaveTextContent("Licença: GPL; código-fonte na página oficial");
    await userEvent.click(screen.getByRole("link", { name: "Fonte oficial: https://example.org/ffmpeg/builds" }));
    expect(openUrl).toHaveBeenLastCalledWith("https://example.org/ffmpeg/builds");
    expect(screen.getByRole("note")).toHaveTextContent("Os Termos de Serviço do YouTube proíbem baixar conteúdo");

    const install = screen.getByRole("button", { name: "Instalar" });
    expect(install).toBeDisabled();
    await userEvent.click(
      screen.getByRole("checkbox", {
        name: "Entendo que baixar vídeos pode violar os termos do YouTube e direitos autorais; o uso é de minha responsabilidade",
      }),
    );
    await userEvent.click(install);
    expect(ipc.installTools).toHaveBeenCalledWith(true, expect.any(Function));
    act(() => report?.({ tool: "ytDlp", fraction: 0.5 }));
    expect(screen.getByRole("progressbar", { name: "Download do yt-dlp" })).toHaveAttribute("value", "0.5");
    await act(async () => finish?.({ known: tools, installed: { ytDlpVersion: "2026.11.01", ffmpegVersion: "7.1", acceptedMs: Date.UTC(2026, 11, 5, 12) } }));
    expect(await screen.findByText(/Instaladas em 05\/12\/2026/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Atualizar yt-dlp" })).toBeInTheDocument();
  });

  it("updates yt-dlp (shows the new version) and removes the tools", async () => {
    const installed = { ytDlpVersion: "2026.11.01", ffmpegVersion: "7.1", acceptedMs: 0 };
    vi.mocked(ipc.getToolsStatus).mockResolvedValue({ known: tools, installed });
    vi.mocked(ipc.updateYtDlp).mockResolvedValue({ known: tools, installed: { ...installed, ytDlpVersion: "2026.12.01" } });
    vi.mocked(ipc.removeTools).mockResolvedValue(undefined);
    wrap(<Settings />);
    await userEvent.click(await screen.findByRole("button", { name: "Atualizar yt-dlp" }));
    expect(await screen.findByText("yt-dlp atualizado: versão 2026.12.01.")).toBeInTheDocument();
    expect(screen.getByRole("list", { name: "Ferramentas do YouTube" })).toHaveTextContent("versão 2026.12.01");
    const card = screen.getByRole("heading", { name: "YouTube" }).parentElement as HTMLElement;
    await userEvent.click(within(card).getByRole("button", { name: "Remover" }));
    expect(ipc.removeTools).toHaveBeenCalled();
    expect(await within(card).findByRole("button", { name: "Instalar" })).toBeDisabled(); // the acceptance is asked again
  });

  it("shows the checksum refusal and stays uninstalled", async () => {
    vi.mocked(ipc.installTools).mockRejectedValue({ code: "tool_checksum_mismatch", message: "O download do ffmpeg veio corrompido. Nada foi instalado." });
    wrap(<Settings />);
    await userEvent.click(await screen.findByRole("checkbox", { name: /Entendo que baixar vídeos/ }));
    await userEvent.click(screen.getByRole("button", { name: "Instalar" }));
    expect(await screen.findByText("O download do ffmpeg veio corrompido. Nada foi instalado.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Instalar" })).toBeEnabled();
  });

  it("focuses the section when opened from Adicionar do YouTube", async () => {
    wrap(<Settings section="youtube" />);
    await vi.waitFor(() => expect(screen.getByRole("heading", { name: "YouTube" })).toHaveFocus());
  });
});

describe("Settings → Pontuação da letra (SPEC-018 R6/R10, SPEC-019 R2)", () => {
  it("persists the mode and the LRCLIB consent, and explains what stays in memory and what leaves the PC", async () => {
    vi.mocked(ipc.updateSettings).mockImplementation((p) => Promise.resolve({ ...base, ...p }));
    wrap(<Settings />);
    const off = await screen.findByRole("radio", { name: /Desligado/ });
    expect(off).toBeChecked(); // default "off" when the key is absent
    expect(screen.getByText("Exige o teste de vazamento aprovado.")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("radio", { name: /Nota combinada/ }));
    expect(ipc.updateSettings).toHaveBeenCalledWith({ lyricsScoring: "combined" });
    expect(screen.getByRole("radio", { name: /Nota combinada/ })).toBeChecked();
    expect(screen.getByText("70% afinação + 30% letra.")).toBeInTheDocument();
    // mode on without the model: told it stays pitch only
    expect(screen.getByText(/Sem o modelo de fala, as músicas continuam valendo só pela afinação/)).toBeInTheDocument();

    const online = screen.getByRole("switch", { name: /Buscar letras na internet/ });
    expect(online).not.toBeChecked();
    expect(screen.getByText(/Só o título, o artista e a duração da música saem do seu PC/)).toBeInTheDocument();
    await userEvent.click(online);
    expect(ipc.updateSettings).toHaveBeenCalledWith({ lyricsOnline: true });
    expect(screen.getByText(/sua voz fica só na memória do PC até o fim da música/)).toHaveTextContent("A voz não é gravada");
  });

  it("installs the speech model only after the acceptance, with progress, and removes it", async () => {
    let report: (f: number) => void = () => {};
    let finish: (m: ipc.InstalledSpeechModel) => void = () => {};
    vi.mocked(ipc.installSpeechModel).mockImplementation((_accept, onProgress) => {
      report = onProgress;
      return new Promise((r) => (finish = r));
    });
    vi.mocked(ipc.removeSpeechModel).mockResolvedValue();
    wrap(<Settings />);
    const list = await screen.findByRole("list", { name: "Modelos de fala" });
    // QA #18: says where the download really comes from (not "the official site").
    expect(screen.getByText(/conversão ONNX da onnx-community no Hugging Face \(pesos da OpenAI, licença MIT\)/)).toBeInTheDocument();
    expect(within(list).getByText("Fala Base")).toBeInTheDocument();
    expect(within(list).getByText("· 144 MB")).toBeInTheDocument();
    expect(within(list).getByText("Licença: MIT")).toBeInTheDocument();
    await userEvent.click(within(list).getByRole("link", { name: /example.org\/fala-base/ }));
    expect(openUrl).toHaveBeenCalledWith("https://example.org/fala-base");

    const install = screen.getByRole("button", { name: "Instalar modelo de fala" });
    expect(install).toBeDisabled();
    await userEvent.click(screen.getByRole("checkbox", { name: /Aceito a licença do modelo de fala/ }));
    await userEvent.click(install);
    expect(ipc.installSpeechModel).toHaveBeenCalledWith(true, expect.any(Function));
    act(() => report(0.4));
    expect(screen.getByRole("progressbar", { name: "Download do modelo de fala" })).toHaveAttribute("value", "0.4");
    await act(async () => finish({ id: "fala-base", name: "Fala Base", acceptedMs: Date.UTC(2026, 11, 5, 12) }));
    expect(await screen.findByText(/Modelo Fala Base instalado/)).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Remover modelo de fala" }));
    expect(ipc.removeSpeechModel).toHaveBeenCalled();
    expect(await screen.findByRole("button", { name: "Instalar modelo de fala" })).toBeDisabled(); // acceptance asked again
  });

  it("focuses the section when opened from the song page", async () => {
    wrap(<Settings section="lyrics" />);
    await vi.waitFor(() => expect(screen.getByRole("heading", { name: "Pontuação pela letra" })).toHaveFocus());
  });
});
