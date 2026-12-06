import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../components/ui";
import * as ipc from "../lib/ipc";
import { NavContext } from "../nav";
import { Library, searchKey } from "./Library";

const replace = vi.fn();
vi.mock("../lib/ipc", () => ({
  listSongs: vi.fn(),
  getSettings: vi.fn(),
  onLibraryChanged: vi.fn(() => Promise.resolve(() => {})),
  rescanLibrary: vi.fn(),
  setLibraryFolder: vi.fn(),
  updateSong: vi.fn(),
  listSongJobs: vi.fn(() => Promise.resolve([])),
  onQueueChanged: vi.fn(() => Promise.resolve(() => {})),
  addYoutubeSong: vi.fn(),
  searchYoutube: vi.fn(),
  retrySongJob: vi.fn(),
  suggestOriginalClips: vi.fn(),
  chooseOriginalClip: vi.fn(),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
import { open } from "@tauri-apps/plugin-dialog";

const song = (over: Partial<ipc.Song>): ipc.Song => ({
  id: "x",
  path: "C:/k/x.mp4",
  fileName: "x.mp4",
  title: "x",
  artist: null,
  extension: "mp4",
  sizeBytes: 1,
  durationMs: null,
  playable: "unknown",
  available: true,
  referenceStatus: "none",
  ...over,
});
const settings = (libraryFolder: string | null) => ({ libraryFolder, recursiveScan: true }) as ipc.AppSettings;

const navigate = vi.fn();
function renderLibrary() {
  return render(
    <NavContext.Provider value={{ route: { name: "library" }, navigate, replace, back: vi.fn() }}>
      <ToastProvider>
        <Library />
      </ToastProvider>
    </NavContext.Provider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(ipc.listSongJobs).mockResolvedValue([]);
});

describe("searchKey", () => {
  it("folds case and accents", () => {
    expect(searchKey("Canção DO Coração")).toBe("cancao do coracao");
  });
});

describe("Library", () => {
  it("searches without case or accents across title, artist and file name; hides unavailable", async () => {
    vi.mocked(ipc.listSongs).mockResolvedValue([
      song({ id: "1", title: "Canção da Manhã", artist: "Zé", referenceStatus: "validated", durationMs: 185_000 }),
      song({ id: "2", title: "Night Song", fileName: "noite_feliz.mp4", playable: "no" }),
      song({ id: "3", title: "Canção Sumida", available: false }),
    ]);
    vi.mocked(ipc.getSettings).mockResolvedValue(settings("C:/karaoke"));
    renderLibrary();

    expect(await screen.findByText("Canção da Manhã")).toBeInTheDocument();
    expect(screen.queryByText("Canção Sumida")).not.toBeInTheDocument();
    expect(screen.getByText("Referência validada")).toBeInTheDocument();
    expect(screen.getByText("3:05")).toBeInTheDocument();
    expect(screen.getByText("Formato incompatível")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cantar Night Song noite_feliz.mp4" })).toBeDisabled();

    const search = screen.getByRole("searchbox", { name: "Buscar músicas" });
    await userEvent.type(search, "CANCAO");
    expect(screen.getByText("Canção da Manhã")).toBeInTheDocument();
    expect(screen.queryByText("Night Song")).not.toBeInTheDocument();
    expect(screen.getByText("1 de 2 músicas")).toBeInTheDocument();

    await userEvent.clear(search);
    await userEvent.type(search, "noite");
    expect(screen.getByText("Night Song")).toBeInTheDocument();

    await userEvent.clear(search);
    await userEvent.type(search, "zzz");
    expect(screen.getByText(/Nada encontrado/)).toBeInTheDocument();
  });

  it("opens details from the title and the player from Cantar", async () => {
    vi.mocked(ipc.listSongs).mockResolvedValue([song({ id: "1", title: "Aquarela" })]);
    vi.mocked(ipc.getSettings).mockResolvedValue(settings("C:/k"));
    renderLibrary();
    await userEvent.click(await screen.findByRole("button", { name: "Cantar Aquarela x.mp4" }));
    expect(navigate).toHaveBeenCalledWith({ name: "player", songId: "1" });
    await userEvent.click(screen.getByRole("button", { name: "Detalhes de Aquarela x.mp4" }));
    expect(navigate).toHaveBeenCalledWith({ name: "song", songId: "1" });
  });

  it("shows the first-run empty state and scans the chosen folder", async () => {
    vi.mocked(ipc.listSongs).mockResolvedValue([]);
    vi.mocked(ipc.getSettings).mockResolvedValue(settings(null));
    vi.mocked(open).mockResolvedValue("C:/karaoke");
    vi.mocked(ipc.setLibraryFolder).mockResolvedValue({ found: 3, added: 3, updated: 0, removed: 0, skipped: 1, durationMs: 10 });
    renderLibrary();

    expect(await screen.findByText("Comece escolhendo sua pasta de músicas")).toBeInTheDocument();
    await userEvent.click(screen.getAllByRole("button", { name: "Escolher pasta" })[0]);
    expect(ipc.setLibraryFolder).toHaveBeenCalledWith("C:/karaoke", true);
    expect(await screen.findByText("3 músicas encontradas (3 novas, 0 removidas)")).toBeInTheDocument();
  });

  it("UX-09: 'Adicionar do YouTube' shows without a folder and explains why one is needed, offering 'Escolher pasta'", async () => {
    vi.mocked(ipc.listSongs).mockResolvedValue([]);
    vi.mocked(ipc.getSettings).mockResolvedValue(settings(null));
    vi.mocked(open).mockResolvedValue(null);
    renderLibrary();
    await userEvent.click(await screen.findByRole("button", { name: "Adicionar do YouTube" }));
    const dialog = screen.getByRole("dialog", { name: "Adicionar do YouTube" });
    expect(within(dialog).getByText("O vídeo do YouTube é salvo na pasta da biblioteca. Escolha a pasta primeiro.")).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole("button", { name: "Escolher pasta" }));
    expect(open).toHaveBeenCalledWith(expect.objectContaining({ directory: true }));
  });

  it("MSG-42: the folder picker failing says so in pt-BR, not the plugin's English text", async () => {
    vi.mocked(ipc.listSongs).mockResolvedValue([]);
    vi.mocked(ipc.getSettings).mockResolvedValue(settings(null));
    vi.mocked(open).mockRejectedValue("dialog plugin: failed to open the file dialog");
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    renderLibrary();
    await userEvent.click((await screen.findAllByRole("button", { name: "Escolher pasta" }))[0]);
    expect(await screen.findByText("Não foi possível abrir a janela de escolha de arquivo.")).toBeInTheDocument();
    expect(screen.queryByText(/failed to open/)).toBeNull();
    warn.mockRestore();
  });

  it("shows the real backend error with retry", async () => {
    vi.mocked(ipc.listSongs).mockRejectedValueOnce({ code: "db", message: "Banco de dados indisponível." });
    vi.mocked(ipc.getSettings).mockResolvedValue(settings(null));
    renderLibrary();
    expect(await screen.findByText("Banco de dados indisponível.")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Não foi possível carregar a biblioteca" })).toBeInTheDocument();
    vi.mocked(ipc.listSongs).mockResolvedValueOnce([song({ title: "Voltou" })]);
    await userEvent.click(screen.getByRole("button", { name: "Tentar de novo" }));
    expect(await screen.findByText("Voltou")).toBeInTheDocument();
  });

  it("edits title and artist through updateSong", async () => {
    vi.mocked(ipc.listSongs).mockResolvedValue([song({ id: "1", title: "Velho" })]);
    vi.mocked(ipc.getSettings).mockResolvedValue(settings("C:/k"));
    vi.mocked(ipc.updateSong).mockResolvedValue(song({ id: "1", title: "Novo" }));
    renderLibrary();
    await userEvent.click(await screen.findByRole("button", { name: "Editar Velho" }));
    const title = screen.getByRole("textbox", { name: "Título" });
    await userEvent.clear(title);
    expect(screen.getByRole("button", { name: "Salvar" })).toBeDisabled();
    await userEvent.type(title, "Novo");
    await userEvent.type(screen.getByRole("textbox", { name: "Artista" }), "Ana");
    await userEvent.click(screen.getByRole("button", { name: "Salvar" }));
    expect(ipc.updateSong).toHaveBeenCalledWith("1", { title: "Novo", artist: "Ana" });
  });
});

describe("Library → YouTube (SPEC-015 R5/R7, SPEC-016 R4)", () => {
  const tools = { ytDlpVersion: "1", ffmpegVersion: "1", acceptedMs: 0 };
  const job = (over: Partial<ipc.SongJob>): ipc.SongJob => ({
    id: 9,
    sourceUrl: "https://www.youtube.com/watch?v=karaokekara",
    originalUrl: null,
    title: "Rua da Chuva Karaokê",
    status: "waiting",
    stage: null,
    fraction: 0,
    songId: null,
    message: null,
    ...over,
  });

  it("badges songs that came from YouTube", async () => {
    vi.mocked(ipc.listSongs).mockResolvedValue([song({ id: "1", title: "Do Link", sourceUrl: "https://www.youtube.com/watch?v=abcdefghijk" }), song({ id: "2", title: "Local" })]);
    vi.mocked(ipc.getSettings).mockResolvedValue(settings("C:/k"));
    renderLibrary();
    const items = await screen.findAllByRole("listitem");
    expect(within(items[0]).getByText("YouTube")).toBeInTheDocument();
    expect(within(items[1]).queryByText("YouTube")).toBeNull();
  });

  it("adds a karaoke result with its official clip, or a link directly", async () => {
    vi.mocked(ipc.listSongs).mockResolvedValue([song({})]);
    vi.mocked(ipc.getSettings).mockResolvedValue({ ...settings("C:/k"), youtubeTools: tools });
    vi.mocked(ipc.searchYoutube)
      .mockResolvedValueOnce([{ videoId: "karaokekara", url: "https://www.youtube.com/watch?v=karaokekara", title: "Rua da Chuva Karaokê", channel: null, durationS: null, looksKaraoke: true }])
      .mockResolvedValueOnce([{ videoId: "clipclipcli", url: "https://www.youtube.com/watch?v=clipclipcli", title: "Rua da Chuva (Clipe)", channel: null, durationS: null, looksKaraoke: false }]);
    vi.mocked(ipc.addYoutubeSong).mockResolvedValue(job({}));
    renderLibrary();
    await userEvent.click(await screen.findByRole("button", { name: "Adicionar do YouTube" }));
    let dialog = screen.getByRole("dialog", { name: "Adicionar do YouTube" });
    await userEvent.type(within(dialog).getByLabelText("Buscar no YouTube ou colar um link"), "rua da chuva{Enter}");
    await userEvent.click(await within(dialog).findByRole("button", { name: "Salvar: Rua da Chuva Karaokê" }));
    dialog = screen.getByRole("dialog", { name: "Escolha o videoclipe oficial" });
    await userEvent.click(await within(dialog).findByRole("button", { name: "Usar este clipe: Rua da Chuva (Clipe)" }));
    await vi.waitFor(() => expect(ipc.addYoutubeSong).toHaveBeenCalledWith("https://www.youtube.com/watch?v=karaokekara", "https://www.youtube.com/watch?v=clipclipcli", "Rua da Chuva Karaokê"));
    expect(await screen.findByText("Preparando “Rua da Chuva Karaokê”. Acompanhe na Biblioteca.")).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Adicionar do YouTube" }));
    dialog = screen.getByRole("dialog", { name: "Adicionar do YouTube" });
    vi.mocked(ipc.addYoutubeSong).mockRejectedValueOnce({ code: "invalid_input", message: "Esse link não é de um vídeo do YouTube." });
    await userEvent.type(within(dialog).getByLabelText("Buscar no YouTube ou colar um link"), "https://youtu.be/abcdefghij");
    await userEvent.click(within(dialog).getByRole("button", { name: "Usar link" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Esse link não é de um vídeo do YouTube.");
    expect(ipc.addYoutubeSong).toHaveBeenLastCalledWith("https://youtu.be/abcdefghij", null, null);
  });

  it("without the tools, the dialog points to Ajustes", async () => {
    vi.mocked(ipc.listSongs).mockResolvedValue([song({})]);
    vi.mocked(ipc.getSettings).mockResolvedValue(settings("C:/k"));
    renderLibrary();
    await userEvent.click(await screen.findByRole("button", { name: "Adicionar do YouTube" }));
    await userEvent.click(screen.getByRole("button", { name: "Abrir Ajustes → YouTube" }));
    expect(navigate).toHaveBeenCalledWith({ name: "settings", section: "youtube" });
  });

  it("lists jobs being prepared with progress, and retries failures", async () => {
    vi.mocked(ipc.listSongs).mockResolvedValue([song({})]);
    vi.mocked(ipc.getSettings).mockResolvedValue(settings("C:/k"));
    vi.mocked(ipc.listSongJobs).mockResolvedValue([
      job({ id: 1, title: "Baixando Agora", status: "downloading", stage: "download", fraction: 0.25 }),
      job({ id: 2, title: "Deu Ruim", status: "failed", message: "Não foi possível baixar o vídeo. Atualize o yt-dlp em Ajustes." }),
      job({ id: 3, title: "Já Pronta", status: "ready", songId: "x" }),
    ]);
    vi.mocked(ipc.retrySongJob).mockResolvedValue(job({ id: 2, status: "waiting" }));
    renderLibrary();
    const section = await screen.findByRole("region", { name: "Do YouTube" });
    expect(within(section).getByRole("progressbar", { name: "Preparo de Baixando Agora" })).toHaveAttribute("value", "0.25");
    expect(within(section).queryByText("Já Pronta")).toBeNull();
    await userEvent.click(within(section).getByRole("button", { name: "Tentar de novo: Deu Ruim" }));
    expect(ipc.retrySongJob).toHaveBeenCalledWith(2);
  });
});
