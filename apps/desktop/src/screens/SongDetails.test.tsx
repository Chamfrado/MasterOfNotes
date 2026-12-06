import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../components/ui";
import * as ipc from "../lib/ipc";
import { NavContext } from "../nav";
import { SongDetails, personalBest } from "./SongDetails";
import { TV_BUSY, TV_STOPPED_JOB, TvProvider } from "../tv/remote";

vi.mock("../lib/ipc", () => ({
  listSongs: vi.fn(),
  getSettings: vi.fn(),
  getLeaderboard: vi.fn(),
  listParticipants: vi.fn(),
  listPerformances: vi.fn(),
  updateSong: vi.fn(),
  getLyrics: vi.fn(),
  onLyricsChanged: vi.fn(),
  findLyrics: vi.fn(),
  fetchCaptions: vi.fn(),
  saveLyrics: vi.fn(),
  shiftLyrics: vi.fn(),
  setActiveLyrics: vi.fn(),
  validateLyrics: vi.fn(),
  generateLyrics: vi.fn(),
  prepareGuideVocal: vi.fn(),
  deleteGuideVocal: vi.fn(),
  cancelGenerateReference: vi.fn(() => Promise.resolve()),
  // TvProvider (SPEC-021): the TV's status makes the voice jobs stop (QA Q10)
  tvWindowOpen: vi.fn(() => Promise.resolve(true)),
  onTvStatus: vi.fn(),
  onTvClosed: vi.fn(() => Promise.resolve(() => {})),
  onAudioError: vi.fn(() => Promise.resolve(() => {})),
}));
// The WebView audio decode is covered in songAudio.test; here the token is handed over directly.
vi.mock("../songAudio", () => ({ withSongAudio: (_song: unknown, fn: (token: string) => Promise<unknown>) => fn("tok-1") }));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({}) })); // Player module import
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn().mockResolvedValue(undefined) }));
import { openUrl } from "@tauri-apps/plugin-opener";

const song = (over: Partial<ipc.Song> = {}): ipc.Song => ({
  id: "s1",
  path: "C:/k/aquarela.mp4",
  fileName: "aquarela.mp4",
  title: "Aquarela",
  artist: null,
  extension: "mp4",
  sizeBytes: 3_145_728,
  durationMs: 185_000,
  playable: "yes",
  available: true,
  referenceStatus: "validated",
  ...over,
});
const rows: ipc.LeaderboardRow[] = Array.from({ length: 7 }, (_, i) => ({
  rank: i + 1,
  participantName: ["Ana", "Bia", "Caio", "Duda", "Edu", "Fê", "Gil"][i],
  score: 95 - i * 3,
  createdMs: 0,
  performanceId: i + 1,
}));
const navigate = vi.fn();
let lyricsChanged: (songId: string) => void = () => {};
// Lei 19: invented lyrics.
const lyrics = (over: Partial<ipc.SongLyrics> = {}): ipc.SongLyrics => ({
  id: 7,
  songId: "s1",
  source: "lrclib",
  language: "pt",
  lines: [
    { startMs: 12_000, endMs: 15_000, text: "Luz de vela no quintal" },
    { startMs: 75_500, endMs: 78_000, text: "O vento leva a canção" },
  ],
  status: "experimental",
  revision: 2,
  active: true,
  offsetConfidence: 0.3,
  sourceRef: "lrclib #123",
  createdMs: 0,
  ...over,
});
const renderDetails = () =>
  render(
    <NavContext.Provider value={{ route: { name: "song", songId: "s1" }, navigate, replace: vi.fn(), back: vi.fn() }}>
      <ToastProvider>
        <TvProvider>
          <SongDetails songId="s1" />
        </TvProvider>
      </ToastProvider>
    </NavContext.Provider>,
  );

let tvStatus: (s: ipc.TvStatus) => void = () => {};
/** The TV starts singing (its first status). */
const tvSings = () =>
  act(() =>
    tvStatus({ phase: "countdown", songId: "s9", timeMs: 0, durationMs: null, score: null, competitive: true, reason: null, videoVolume: 1, guideVolume: 0 }),
  );

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(ipc.onTvStatus).mockImplementation((cb) => {
    tvStatus = cb;
    return Promise.resolve(() => {});
  });
  vi.mocked(ipc.listSongs).mockResolvedValue([song()]);
  vi.mocked(ipc.getSettings).mockResolvedValue({ difficulty: "hard" } as ipc.AppSettings);
  vi.mocked(ipc.getLeaderboard).mockResolvedValue(rows);
  vi.mocked(ipc.listPerformances).mockResolvedValue([]);
  vi.mocked(ipc.listParticipants).mockResolvedValue([
    { id: 1, name: "Bia" },
    { id: 2, name: "Zeca" },
  ]);
  vi.mocked(ipc.getLyrics).mockResolvedValue([]);
  vi.mocked(ipc.onLyricsChanged).mockImplementation((cb) => {
    lyricsChanged = cb;
    return Promise.resolve(() => {});
  });
});

describe("SongDetails", () => {
  it("shows file info, reference state, top 5 for the current difficulty and the actions", async () => {
    renderDetails();
    expect(await screen.findByRole("heading", { level: 1, name: "Aquarela" })).toBeInTheDocument();
    expect(screen.getByText("aquarela.mp4")).toBeInTheDocument();
    expect(screen.getByText("3:05")).toBeInTheDocument();
    expect(screen.getByText("3 MB")).toBeInTheDocument();
    expect(screen.getByText("Referência validada")).toBeInTheDocument();
    await vi.waitFor(() => expect(ipc.getLeaderboard).toHaveBeenCalledWith("s1", "hard"));
    const table = await screen.findByRole("table", { name: "Top 5 de Aquarela" });
    expect(within(table).getAllByRole("row")).toHaveLength(6); // header + 5
    expect(screen.getByText(/Recorde da música/)).toHaveTextContent("Ana");

    await userEvent.click(screen.getByRole("button", { name: "Cantar" }));
    expect(navigate).toHaveBeenCalledWith({ name: "player", songId: "s1" });
    await userEvent.click(screen.getByRole("button", { name: "Ranking completo" }));
    expect(navigate).toHaveBeenCalledWith({ name: "ranking", songId: "s1" });
    await userEvent.click(screen.getByRole("button", { name: "Abrir referência" }));
    expect(navigate).toHaveBeenCalledWith({ name: "reference", songId: "s1" });
  });

  it("personal best comes from listPerformances (no top-50 limit): competitive, current key, current difficulty", async () => {
    const row = (over: Partial<ipc.PerformanceRow>): ipc.PerformanceRow => ({
      performanceId: 1,
      songId: "s1",
      songTitle: "Aquarela",
      participantName: "Bia",
      score: 50,
      competitive: true,
      algorithmVersion: 2,
      referenceRevision: 1,
      difficulty: "hard",
      createdMs: 0,
      isCurrentKey: true,
      ...over,
    });
    vi.mocked(ipc.listPerformances).mockImplementation(async (args) =>
      args.participantId === 1
        ? [
            row({ score: 61.2 }),
            row({ performanceId: 2, score: 99, competitive: false }), // practice
            row({ performanceId: 3, score: 98, isCurrentKey: false }), // older version
            row({ performanceId: 4, score: 97, difficulty: "easy" }), // other difficulty
          ]
        : [],
    );
    renderDetails();
    const select = await screen.findByRole("combobox", { name: "Recorde pessoal de" });
    await userEvent.selectOptions(select, "Bia");
    expect(await screen.findByText("Bia: 61,2 pontos.")).toBeInTheDocument();
    expect(ipc.listPerformances).toHaveBeenCalledWith({ songId: "s1", participantId: 1, limit: 500 });
    await userEvent.selectOptions(select, "Zeca");
    expect(await screen.findByText("Zeca ainda não tem pontuação valendo ranking nesta música (Difícil).")).toBeInTheDocument();
  });

  it("explains an unplayable file and blocks Cantar", async () => {
    vi.mocked(ipc.listSongs).mockResolvedValue([song({ playable: "no", referenceStatus: "none" })]);
    renderDetails();
    expect(await screen.findByText(/H\.264 e áudio AAC/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cantar" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Preparar referência" })).toBeInTheDocument();
  });

  it("edits title and artist", async () => {
    vi.mocked(ipc.updateSong).mockResolvedValue(song({ title: "Aquarela (ao vivo)", artist: "Toquinho" }));
    renderDetails();
    const save = await screen.findByRole("button", { name: "Salvar alterações" });
    expect(save).toBeDisabled(); // nothing changed yet
    await userEvent.type(screen.getByRole("textbox", { name: "Título" }), " (ao vivo)");
    await userEvent.type(screen.getByRole("textbox", { name: "Artista" }), "Toquinho");
    await userEvent.click(save);
    expect(ipc.updateSong).toHaveBeenCalledWith("s1", { title: "Aquarela (ao vivo)", artist: "Toquinho" });
    expect(await screen.findByRole("heading", { level: 1, name: "Aquarela (ao vivo)" })).toBeInTheDocument();
  });

  it("keeps the page usable when only the records fail", async () => {
    vi.mocked(ipc.getLeaderboard).mockRejectedValue({ code: "db", message: "Banco ocupado." });
    renderDetails();
    expect(await screen.findByText("Banco ocupado.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cantar" })).toBeEnabled();
  });

  it("lists the last 10 performances with practice and older-version flags", async () => {
    const row = (over: Partial<ipc.PerformanceRow>): ipc.PerformanceRow => ({
      performanceId: 1,
      songId: "s1",
      songTitle: "Aquarela",
      participantName: "Ana",
      score: 88.4,
      competitive: true,
      algorithmVersion: 2,
      referenceRevision: 2,
      difficulty: "normal",
      createdMs: 0,
      isCurrentKey: true,
      ...over,
    });
    vi.mocked(ipc.listPerformances).mockResolvedValue([
      row({}),
      row({ performanceId: 2, participantName: null, competitive: false }),
      row({ performanceId: 3, isCurrentKey: false, score: 70 }),
    ]);
    renderDetails();
    const list = within(await screen.findByRole("region", { name: "Suas apresentações" }));
    await vi.waitFor(() => expect(ipc.listPerformances).toHaveBeenCalledWith({ songId: "s1", limit: 10 }));
    await vi.waitFor(() => expect(list.getAllByRole("listitem")).toHaveLength(3));
    const items = list.getAllByRole("listitem");
    expect(items[0]).toHaveTextContent("88,4");
    expect(items[0]).not.toHaveTextContent("Treino");
    expect(items[1]).toHaveTextContent("Anônimo");
    expect(items[1]).toHaveTextContent("Treino");
    expect(items[2]).toHaveTextContent("Versão anterior");
  });

  it("turns a missing history command into a discreet empty state", async () => {
    vi.mocked(ipc.listPerformances).mockRejectedValue("Command list_performances not found");
    renderDetails();
    expect(await screen.findByText(/Histórico indisponível no momento \(Command list_performances not found\)/)).toBeInTheDocument();
    expect(screen.queryByRole("listitem")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cantar" })).toBeEnabled();
  });

  it("shows the real error when the song list fails", async () => {
    vi.mocked(ipc.listSongs).mockRejectedValue({ code: "db", message: "Banco indisponível." });
    renderDetails();
    expect(await screen.findByText("Banco indisponível.")).toBeInTheDocument();
  });
});

describe("personalBest", () => {
  const r = (score: number, competitive = true, isCurrentKey = true, difficulty: ipc.Difficulty = "normal") =>
    ({ score, competitive, isCurrentKey, difficulty }) as ipc.PerformanceRow;
  it("takes the max among ranked rows of the difficulty, null when none", () => {
    expect(personalBest([r(70), r(80), r(95, false), r(96, true, false), r(97, true, true, "hard")], "normal")).toBe(80);
    expect(personalBest([r(95, false)], "normal")).toBeNull();
    expect(personalBest([], "hard")).toBeNull();
  });
});


describe("SongDetails → YouTube links (SPEC-015 R7)", () => {
  it("shows the source and the reference clip, opened in the browser", async () => {
    vi.mocked(ipc.listSongs).mockResolvedValue([
      song({ sourceUrl: "https://www.youtube.com/watch?v=karaokekara", referenceSourceUrl: "https://www.youtube.com/watch?v=clipclipcli" }),
    ]);
    renderDetails();
    await userEvent.click(await screen.findByRole("link", { name: "https://www.youtube.com/watch?v=karaokekara" }));
    expect(openUrl).toHaveBeenLastCalledWith("https://www.youtube.com/watch?v=karaokekara");
    expect(screen.getByText("Clipe da referência")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("link", { name: "https://www.youtube.com/watch?v=clipclipcli" }));
    expect(openUrl).toHaveBeenLastCalledWith("https://www.youtube.com/watch?v=clipclipcli");
  });

  it("local songs have no source line", async () => {
    renderDetails();
    await screen.findByRole("heading", { level: 1, name: "Aquarela" });
    expect(screen.queryByText("Origem")).toBeNull();
  });
});

describe("SongDetails → Letra (SPEC-018 R1)", () => {
  const section = async () => {
    renderDetails();
    return screen.findByRole("region", { name: "Letra" });
  };

  it("without lyrics: says so; local songs have no YouTube captions action", async () => {
    const card = await section();
    expect(await within(card).findByText(/Esta música ainda não tem letra/)).toBeInTheDocument();
    for (const name of ["Buscar letra", "Gerar da voz", "Colar letra"]) expect(within(card).getByRole("button", { name })).toBeEnabled();
    expect(within(card).queryByRole("button", { name: "Legendas do YouTube" })).toBeNull();
  });

  it("shows lines with time, source and status; warns about the timing; validates, shifts and switches versions", async () => {
    vi.mocked(ipc.getLyrics).mockResolvedValue([
      lyrics(),
      lyrics({ id: 3, source: "manual", active: false, revision: 1, status: "validated", offsetConfidence: null }),
    ]);
    vi.mocked(ipc.validateLyrics).mockResolvedValue(lyrics({ status: "validated" }));
    vi.mocked(ipc.shiftLyrics).mockResolvedValue(lyrics({ revision: 3 }));
    vi.mocked(ipc.setActiveLyrics).mockResolvedValue(lyrics({ id: 3 }));
    const card = await section();
    const lines = await within(card).findByRole("list", { name: "Letra de Aquarela" });
    expect(within(lines).getAllByRole("listitem").map((li) => li.textContent)).toEqual(["0:12Luz de vela no quintal", "1:15O vento leva a canção"]);
    expect(within(card).getByText(/Fonte: LRCLIB \(internet\) \(lrclib #123\) · idioma: pt · versão 2/)).toBeInTheDocument();
    expect(within(card).getAllByText("Experimental")[0]).toBeInTheDocument();
    expect(within(card).getByRole("note")).toHaveTextContent("Confira o tempo da letra.");

    await userEvent.click(within(card).getByRole("button", { name: "Validar letra" }));
    expect(ipc.validateLyrics).toHaveBeenCalledWith(7);
    expect(await screen.findByText("Letra validada.")).toBeInTheDocument();

    const ms = within(card).getByRole("spinbutton", { name: "Ajustar tempo (ms)" });
    await userEvent.click(within(card).getByRole("button", { name: "Adiantar a letra" }));
    await vi.waitFor(() => expect(ipc.shiftLyrics).toHaveBeenLastCalledWith(7, -250));
    await userEvent.clear(ms);
    await userEvent.type(ms, "100");
    await userEvent.click(within(card).getByRole("button", { name: "Atrasar a letra" }));
    await vi.waitFor(() => expect(ipc.shiftLyrics).toHaveBeenLastCalledWith(7, 100));
    await userEvent.clear(ms);
    expect(within(card).getByRole("button", { name: "Atrasar a letra" })).toBeDisabled();

    await userEvent.click(within(card).getByText("Outras versões (1)"));
    await userEvent.click(within(card).getByRole("button", { name: "Usar esta" }));
    expect(ipc.setActiveLyrics).toHaveBeenCalledWith(3);
    await vi.waitFor(() => expect(ipc.getLyrics).toHaveBeenCalledTimes(5)); // initial + a reload after each of the 4 actions
  });

  it("Buscar letra: needs the internet consent; with it, title/artist are editable (música errada?)", async () => {
    vi.mocked(ipc.findLyrics).mockResolvedValue(null);
    const card = await section();
    await userEvent.click(within(card).getByRole("button", { name: "Buscar letra" }));
    const off = screen.getByRole("dialog", { name: "Buscar letra" });
    await userEvent.click(within(off).getByRole("button", { name: "Abrir Ajustes" }));
    expect(navigate).toHaveBeenCalledWith({ name: "settings", section: "lyrics" });
    expect(ipc.findLyrics).not.toHaveBeenCalled();
  });

  it("Buscar letra with consent: sends the corrected title/artist and says when nothing was found", async () => {
    vi.mocked(ipc.getSettings).mockResolvedValue({ difficulty: "hard", lyricsOnline: true } as ipc.AppSettings);
    vi.mocked(ipc.getLyrics).mockResolvedValue([lyrics()]);
    vi.mocked(ipc.findLyrics).mockResolvedValue(null);
    const card = await section();
    await userEvent.click(await within(card).findByRole("button", { name: "Música errada?" }));
    const dlg = screen.getByRole("dialog", { name: "Buscar letra" });
    expect(within(dlg).getByText(/Só o título, o artista e a duração saem do seu PC/)).toBeInTheDocument();
    const title = within(dlg).getByRole("textbox", { name: "Título" });
    expect(title).toHaveValue("Aquarela");
    await userEvent.clear(title);
    await userEvent.type(title, "Aquarela Nova");
    await userEvent.type(within(dlg).getByRole("textbox", { name: "Artista" }), "Banda Inventada");
    await userEvent.click(within(dlg).getByRole("button", { name: "Buscar" }));
    expect(ipc.findLyrics).toHaveBeenCalledWith("s1", "Aquarela Nova", "Banda Inventada");
    expect(await screen.findByText("Nenhuma letra encontrada. Confira o título e o artista.")).toBeInTheDocument();
  });

  it("YouTube songs offer the video's captions", async () => {
    vi.mocked(ipc.listSongs).mockResolvedValue([song({ sourceUrl: "https://www.youtube.com/watch?v=karaokekara" })]);
    vi.mocked(ipc.fetchCaptions).mockResolvedValue(lyrics({ source: "captions" }));
    const card = await section();
    expect(within(card).queryByRole("button", { name: "Gerar da voz" })).toBeNull(); // instrumental-only file; the queue job did it
    await userEvent.click(within(card).getByRole("button", { name: "Legendas do YouTube" }));
    expect(ipc.fetchCaptions).toHaveBeenCalledWith("s1");
    expect(await screen.findByText("Legendas do YouTube carregadas como letra.")).toBeInTheDocument();
  });

  it("Gerar da voz: sends to Ajustes without the speech model; with the models, shows progress", async () => {
    const card = await section();
    await userEvent.click(within(card).getByRole("button", { name: "Gerar da voz" }));
    expect(navigate).toHaveBeenCalledWith({ name: "settings", section: "lyrics" });
    expect(ipc.generateLyrics).not.toHaveBeenCalled();
  });

  it("Gerar da voz with the models: same audio upload as the automatic reference, progress per stage", async () => {
    vi.mocked(ipc.getSettings).mockResolvedValue({
      difficulty: "hard",
      speechModel: { id: "fala-base", name: "Fala Base", acceptedMs: 0 },
      separationModel: { id: "ab12", name: "Separador", acceptedMs: 0 },
    } as ipc.AppSettings);
    let report: (p: ipc.AutoLyricsProgress) => void = () => {};
    let finish: (l: ipc.SongLyrics | null) => void = () => {};
    vi.mocked(ipc.generateLyrics).mockImplementation((_id, _token, onProgress) => {
      report = onProgress;
      return new Promise((r) => (finish = r));
    });
    const card = await section();
    await userEvent.click(within(card).getByRole("button", { name: "Gerar da voz" }));
    expect(ipc.generateLyrics).toHaveBeenCalledWith("s1", "tok-1", expect.any(Function));
    act(() => report({ stage: "recognizing", fraction: 0.5 }));
    expect(within(card).getByText("Reconhecendo as palavras…")).toBeInTheDocument();
    expect(within(card).getByRole("progressbar", { name: "Geração da letra" })).toHaveAttribute("value", "0.5");
    expect(within(card).getByRole("button", { name: "Buscar letra" })).toBeDisabled();
    await act(async () => finish(lyrics({ source: "auto" })));
    expect(await screen.findByText("Letra gerada da voz da música. Confira o texto e o tempo.")).toBeInTheDocument();
    expect(within(card).queryByRole("progressbar", { name: "Geração da letra" })).toBeNull();
  });

  it("Q10: the TV starts singing during Gerar da voz: the job is cancelled, said once, and the button waits", async () => {
    vi.mocked(ipc.getSettings).mockResolvedValue({
      difficulty: "hard",
      speechModel: { id: "fala-base", name: "Fala Base", acceptedMs: 0 },
      separationModel: { id: "ab12", name: "Separador", acceptedMs: 0 },
    } as ipc.AppSettings);
    let reject: (e: unknown) => void = () => {};
    vi.mocked(ipc.generateLyrics).mockImplementation(() => new Promise((_r, j) => (reject = j)));
    vi.mocked(ipc.cancelGenerateReference).mockImplementation(() => {
      reject({ code: "cancelled", message: "Cancelado." }); // Rust rejects the running job with `cancelled`
      return Promise.resolve();
    });
    const card = await section();
    await vi.waitFor(() => expect(ipc.onTvStatus).toHaveBeenCalled());
    await userEvent.click(within(card).getByRole("button", { name: "Gerar da voz" }));
    tvSings();
    expect(ipc.cancelGenerateReference).toHaveBeenCalledTimes(1);
    expect(await screen.findByText(TV_STOPPED_JOB)).toBeInTheDocument();
    await vi.waitFor(() => expect(within(card).queryByRole("progressbar", { name: "Geração da letra" })).toBeNull());
    expect(screen.queryByText("Cancelado.")).toBeNull(); // no second toast for the same stop
    expect(within(card).getByRole("button", { name: "Gerar da voz" })).toBeDisabled();
    expect(within(card).getByText(TV_BUSY)).toBeInTheDocument();
  });

  it("Colar/Editar: one text line per sung line, with the language", async () => {
    vi.mocked(ipc.getLyrics).mockResolvedValue([lyrics()]);
    vi.mocked(ipc.saveLyrics).mockResolvedValue(lyrics({ source: "manual" }));
    const card = await section();
    await userEvent.click(await within(card).findByRole("button", { name: "Editar" }));
    const dlg = screen.getByRole("dialog", { name: "Editar letra" });
    const text = within(dlg).getByRole("textbox", { name: "Letra" });
    expect(text).toHaveValue("Luz de vela no quintal\nO vento leva a canção");
    await userEvent.type(text, "{Enter}Chuva fina no portão");
    await userEvent.selectOptions(within(dlg).getByRole("combobox", { name: "Idioma" }), "es");
    await userEvent.click(within(dlg).getByRole("button", { name: "Salvar" }));
    expect(ipc.saveLyrics).toHaveBeenCalledWith("s1", "Luz de vela no quintal\nO vento leva a canção\nChuva fina no portão", "es");
    expect(await screen.findByText("Letra salva.")).toBeInTheDocument();
  });

  it("reloads when the backend says this song's lyrics changed (e.g. found by the queue job)", async () => {
    await section();
    await vi.waitFor(() => expect(ipc.getLyrics).toHaveBeenCalledTimes(1));
    act(() => lyricsChanged("other"));
    act(() => lyricsChanged("s1"));
    await vi.waitFor(() => expect(ipc.getLyrics).toHaveBeenCalledTimes(2));
  });
});

describe("SongDetails → Voz guia (SPEC-020 R3/R4)", () => {
  const card = async () => {
    renderDetails();
    return screen.findByRole("region", { name: "Voz guia" });
  };

  it("library song: Preparar uploads the video's audio, shows progress, then offers Apagar", async () => {
    let report: (p: ipc.GuideVocalProgress) => void = () => {};
    let done: (s: ipc.Song) => void = () => {};
    vi.mocked(ipc.prepareGuideVocal).mockImplementation((_id, _token, onProgress) => {
      report = onProgress;
      return new Promise((r) => (done = r));
    });
    vi.mocked(ipc.deleteGuideVocal).mockResolvedValue();
    const c = await card();
    expect(within(c).getByText("Sem voz guia")).toBeInTheDocument();
    await userEvent.click(within(c).getByRole("button", { name: "Preparar voz guia" }));
    expect(ipc.prepareGuideVocal).toHaveBeenCalledWith("s1", "tok-1", expect.any(Function));
    act(() => report({ stage: "encode", fraction: 0.5 }));
    expect(within(c).getByText("Gravando a voz guia…")).toBeInTheDocument();
    expect(within(c).getByRole("progressbar", { name: "Preparo da voz guia" })).toHaveAttribute("value", "0.5");
    await act(async () => done(song({ guideOffsetMs: 0 })));
    expect(within(c).getByText("Pronta")).toBeInTheDocument();
    await userEvent.click(within(c).getByRole("button", { name: "Apagar voz guia" }));
    expect(ipc.deleteGuideVocal).not.toHaveBeenCalled(); // A11Y-403/UX: preparing again takes minutes, so it asks
    const dialog = screen.getByRole("dialog", { name: "Apagar a voz guia?" });
    await userEvent.click(within(dialog).getByRole("button", { name: "Apagar voz guia" }));
    expect(ipc.deleteGuideVocal).toHaveBeenCalledWith("s1");
    expect(await within(c).findByRole("button", { name: "Preparar voz guia" })).toBeInTheDocument();
  });

  it("YouTube song: no token (Rust downloads the source again); Cancelar cancels the job", async () => {
    vi.mocked(ipc.listSongs).mockResolvedValue([song({ sourceUrl: "https://www.youtube.com/watch?v=abc" })]);
    vi.mocked(ipc.prepareGuideVocal).mockImplementation(() => new Promise(() => {}));
    const c = await card();
    await userEvent.click(within(c).getByRole("button", { name: "Preparar voz guia" }));
    expect(ipc.prepareGuideVocal).toHaveBeenCalledWith("s1", null, expect.any(Function));
    expect(within(c).getByText("Baixando o vídeo de novo…")).toBeInTheDocument();
    await userEvent.click(within(c).getByRole("button", { name: "Cancelar" }));
    expect(ipc.cancelGenerateReference).toHaveBeenCalledTimes(1);
    expect(within(c).getByRole("button", { name: "Preparar voz guia" })).toBeInTheDocument();
  });

  it("tools_not_installed offers the YouTube tools install; other errors are shown as they come", async () => {
    vi.mocked(ipc.prepareGuideVocal).mockRejectedValueOnce({ code: "tools_not_installed", message: "Instale as ferramentas do YouTube para preparar a voz guia." });
    const c = await card();
    await userEvent.click(within(c).getByRole("button", { name: "Preparar voz guia" }));
    expect(await within(c).findByText("Instale as ferramentas do YouTube para preparar a voz guia.")).toBeInTheDocument();
    await userEvent.click(within(c).getByRole("button", { name: "Instalar as ferramentas" }));
    expect(navigate).toHaveBeenCalledWith({ name: "settings", section: "youtube" });
    vi.mocked(ipc.prepareGuideVocal).mockRejectedValueOnce({ code: "no_voice", message: "Não há voz nesta música. Nada foi guardado." });
    await userEvent.click(within(c).getByRole("button", { name: "Tentar de novo" }));
    expect(await within(c).findByText("Não há voz nesta música. Nada foi guardado.")).toBeInTheDocument();
    expect(within(c).queryByRole("button", { name: "Instalar as ferramentas" })).toBeNull();
  });

  it("clip_mismatch (karaoke + clip that does not align): Rust's message, no install button", async () => {
    const message = "O clipe não combina com o karaokê desta música. Nada foi guardado.";
    vi.mocked(ipc.prepareGuideVocal).mockRejectedValueOnce({ code: "clip_mismatch", message });
    const c = await card();
    await userEvent.click(within(c).getByRole("button", { name: "Preparar voz guia" }));
    expect(await within(c).findByText(message)).toBeInTheDocument();
    expect(within(c).queryByRole("button", { name: "Instalar as ferramentas" })).toBeNull();
    expect(within(c).getByRole("button", { name: "Tentar de novo" })).toBeEnabled();
  });

  it("Q10: the TV starts singing during Preparar: the job is cancelled with the reason, and stays off until the TV is free", async () => {
    vi.mocked(ipc.prepareGuideVocal).mockImplementation(() => new Promise(() => {}));
    const c = await card();
    await vi.waitFor(() => expect(ipc.onTvStatus).toHaveBeenCalled());
    await userEvent.click(within(c).getByRole("button", { name: "Preparar voz guia" }));
    expect(within(c).getByRole("progressbar", { name: "Preparo da voz guia" })).toBeInTheDocument();
    tvSings();
    expect(ipc.cancelGenerateReference).toHaveBeenCalledTimes(1);
    expect(within(c).getByText(TV_STOPPED_JOB)).toBeInTheDocument();
    expect(within(c).queryByRole("progressbar", { name: "Preparo da voz guia" })).toBeNull();
    expect(within(c).getByRole("button", { name: "Tentar de novo" })).toBeDisabled();
    act(() => tvStatus({ phase: "between", songId: null, timeMs: 0, durationMs: null, score: null, competitive: true, reason: null, videoVolume: 1, guideVolume: 0 }));
    expect(within(c).getByRole("button", { name: "Tentar de novo" })).toBeEnabled();
  });
});
