import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../components/ui";
import * as ipc from "../lib/ipc";
import { NavContext, type Route } from "../nav";
import { NEXT_S, PhoneAccess, Queue } from "./Queue";

vi.mock("../lib/ipc", () => ({
  addToQueue: vi.fn(),
  chooseOriginalClip: vi.fn(),
  endQueue: vi.fn(),
  getLanStatus: vi.fn(),
  getQueue: vi.fn(),
  getSettings: vi.fn(),
  listParticipants: vi.fn(),
  listSongs: vi.fn(),
  moveQueueItem: vi.fn(),
  onQueueChanged: vi.fn(() => Promise.resolve(() => {})),
  regenerateLanCode: vi.fn(),
  removeQueueItem: vi.fn(),
  retrySongJob: vi.fn(),
  searchYoutube: vi.fn(),
  skipQueueItem: vi.fn(),
  startLanServer: vi.fn(),
  startQueueItem: vi.fn(),
  stopLanServer: vi.fn(),
  suggestOriginalClips: vi.fn(),
}));

const item = (over: Partial<ipc.QueueItem>): ipc.QueueItem => ({
  id: 1,
  position: 1,
  singerName: "Ana",
  participantId: null,
  songId: "s1",
  title: "Canção da Manhã",
  status: "queued",
  job: null,
  playable: true,
  referenceStatus: "validated",
  roundId: null,
  score: null,
  ...over,
});
const job = (over: Partial<ipc.SongJob>): ipc.SongJob => ({
  id: 9,
  sourceUrl: "https://www.youtube.com/watch?v=abcdefghijk",
  originalUrl: null,
  title: "Rua da Chuva (Karaokê)",
  status: "downloading",
  stage: "download",
  fraction: 0.4,
  songId: null,
  message: null,
  ...over,
});
const state = (items: ipc.QueueItem[], scoreboard: ipc.NightScore[] = []): ipc.QueueState => ({ sessionId: 5, items, scoreboard });
const song = { id: "s2", path: "C:/k/s2.mp4", fileName: "s2.mp4", title: "Estrela Cadente", artist: "Banda Aurora", extension: "mp4", sizeBytes: 1, durationMs: null, playable: "yes", available: true, referenceStatus: "validated" } as ipc.Song;
const lan: ipc.LanInfo = { url: "http://192.168.0.10:41420/?t=00ff", qrSvg: '<svg xmlns="http://www.w3.org/2000/svg"><rect/></svg>', port: 41420 };

const navigate = vi.fn();
const replace = vi.fn();
function renderQueue(next?: boolean) {
  const route: Route = { name: "queue", next };
  return render(
    <NavContext.Provider value={{ route, navigate, replace, back: vi.fn() }}>
      <ToastProvider>
        <Queue next={next} />
      </ToastProvider>
    </NavContext.Provider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(ipc.getLanStatus).mockResolvedValue(null);
  vi.mocked(ipc.listSongs).mockResolvedValue([song]);
  vi.mocked(ipc.getSettings).mockResolvedValue({ youtubeTools: { ytDlpVersion: "1", ffmpegVersion: "1", acceptedMs: 0 } } as ipc.AppSettings);
  vi.mocked(ipc.listParticipants).mockResolvedValue([{ id: 1, name: "Ana" }]);
});
afterEach(() => vi.useRealTimers());

describe("Queue", () => {
  it("lists the lineup with job progress, scoreboard, and opens the Player for a queue round", async () => {
    vi.mocked(ipc.getQueue).mockResolvedValue(
      state(
        [
          item({ id: 1, position: 1 }),
          item({ id: 2, position: 2, singerName: "Beto", title: "Rua da Chuva (Karaokê)", songId: null, playable: false, job: job({}) }),
          item({ id: 3, position: 3, status: "done", score: 80 }),
        ],
        [{ rank: 1, participantId: 1, name: "Ana", best: 80, runs: 2 }],
      ),
    );
    vi.mocked(ipc.startQueueItem).mockResolvedValue({ sessionId: 5, roundId: 70, songId: "s1", participantId: 1 });
    renderQueue();

    const lineup = await screen.findByRole("list", { name: /Na fila/ });
    expect(within(lineup).getAllByRole("listitem")).toHaveLength(2); // done items leave the lineup
    expect(within(lineup).getByText("baixando · 40%")).toBeInTheDocument();
    expect(within(lineup).getByRole("progressbar", { name: "Preparo de Rua da Chuva (Karaokê)" })).toHaveAttribute("value", "0.4");
    expect(screen.getByRole("button", { name: /^Cantar Rua da Chuva/ })).toBeDisabled(); // not ready yet
    expect(screen.getByRole("table", { name: "Placar da noite" })).toHaveTextContent("Ana80");

    await userEvent.click(screen.getByRole("button", { name: /^Cantar Canção da Manhã/ }));
    await vi.waitFor(() =>
      expect(navigate).toHaveBeenCalledWith({ name: "player", songId: "s1", round: { sessionId: 5, roundId: 70, participantId: 1, queue: true } }),
    );
    expect(ipc.startQueueItem).toHaveBeenCalledWith(1);
  });

  it("reorders with buttons (keyboard) using the neighbour's position, skips and removes", async () => {
    vi.mocked(ipc.getQueue).mockResolvedValue(state([item({ id: 1, position: 3 }), item({ id: 2, position: 7, singerName: "Beto" })]));
    vi.mocked(ipc.moveQueueItem).mockResolvedValue(state([]));
    vi.mocked(ipc.skipQueueItem).mockResolvedValue(state([]));
    vi.mocked(ipc.removeQueueItem).mockResolvedValue(state([]));
    renderQueue();
    const up = await screen.findByRole("button", { name: "Subir Canção da Manhã de Beto" });
    expect(screen.getByRole("button", { name: "Subir Canção da Manhã de Ana" })).toBeDisabled();
    up.focus();
    await userEvent.keyboard("{Enter}");
    expect(ipc.moveQueueItem).toHaveBeenCalledWith(2, 3);
    await userEvent.click(await screen.findByRole("button", { name: "Pular Canção da Manhã de Ana" }));
    await vi.waitFor(() => expect(ipc.skipQueueItem).toHaveBeenCalledWith(1));
    await userEvent.click(await screen.findByRole("button", { name: "Remover Canção da Manhã de Beto" }));
    await vi.waitFor(() => expect(ipc.removeQueueItem).toHaveBeenCalledWith(2));
  });

  it("offers the clip for karaoke jobs and retry for failures", async () => {
    vi.mocked(ipc.getQueue).mockResolvedValue(
      state([
        item({ id: 1, job: job({ id: 11, status: "needsOriginal", songId: "s1" }) }),
        item({ id: 2, position: 2, playable: false, songId: null, job: job({ id: 12, status: "failed", message: "Não foi possível baixar. Atualize o yt-dlp." }) }),
      ]),
    );
    vi.mocked(ipc.suggestOriginalClips).mockResolvedValue([
      { videoId: "clipclipcli", url: "https://www.youtube.com/watch?v=clipclipcli", title: "Rua da Chuva (Clipe)", channel: null, durationS: null, looksKaraoke: false },
    ]);
    vi.mocked(ipc.chooseOriginalClip).mockResolvedValue(job({ id: 11, status: "waiting" }));
    vi.mocked(ipc.retrySongJob).mockResolvedValue(job({ id: 12, status: "waiting" }));
    renderQueue();

    expect(await screen.findByText("Não foi possível baixar. Atualize o yt-dlp.")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Tentar de novo" }));
    await vi.waitFor(() => expect(ipc.retrySongJob).toHaveBeenCalledWith(12));

    await userEvent.click(screen.getByRole("button", { name: "Escolher clipe oficial" }));
    const dialog = screen.getByRole("dialog", { name: "Escolha o videoclipe oficial" });
    await vi.waitFor(() => expect(ipc.suggestOriginalClips).toHaveBeenCalledWith(11));
    await userEvent.click(await within(dialog).findByRole("button", { name: "Usar este clipe: Rua da Chuva (Clipe)" }));
    await vi.waitFor(() => expect(ipc.chooseOriginalClip).toHaveBeenCalledWith(11, "https://www.youtube.com/watch?v=clipclipcli"));
  });

  it("adds a library song for someone, and a karaoke result with its official clip", async () => {
    vi.mocked(ipc.getQueue).mockResolvedValue(state([]));
    vi.mocked(ipc.addToQueue).mockResolvedValue(state([]));
    vi.mocked(ipc.searchYoutube)
      .mockResolvedValueOnce([{ videoId: "karaokekara", url: "https://www.youtube.com/watch?v=karaokekara", title: "Rua da Chuva Karaokê", channel: null, durationS: null, looksKaraoke: true }])
      .mockResolvedValueOnce([{ videoId: "clipclipcli", url: "https://www.youtube.com/watch?v=clipclipcli", title: "Rua da Chuva (Clipe)", channel: null, durationS: null, looksKaraoke: false }]);
    renderQueue();

    // No name yet: nothing is sent, and the field says why.
    await userEvent.type(await screen.findByLabelText("Buscar na biblioteca"), "estrela");
    await userEvent.click(await screen.findByRole("button", { name: "Adicionar Estrela Cadente" }));
    expect(ipc.addToQueue).not.toHaveBeenCalled();
    expect(screen.getByText("Digite o nome de quem vai cantar.")).toBeInTheDocument();

    await userEvent.type(screen.getByLabelText("Quem vai cantar"), "  Bia ");
    await userEvent.click(screen.getByRole("button", { name: "Adicionar Estrela Cadente" }));
    await vi.waitFor(() => expect(ipc.addToQueue).toHaveBeenCalledWith({ singer: "Bia", songId: "s2" }));

    await userEvent.type(screen.getByLabelText("Quem vai cantar"), "Caio");
    await userEvent.click(screen.getByRole("radio", { name: "Do YouTube" }));
    await userEvent.type(screen.getByLabelText("Buscar no YouTube ou colar um link"), "rua da chuva{Enter}");
    await userEvent.click(await screen.findByRole("button", { name: "Adicionar: Rua da Chuva Karaokê" }));
    // Karaoke: the official-clip step, searched with the cleaned title.
    await vi.waitFor(() => expect(ipc.searchYoutube).toHaveBeenLastCalledWith("Rua da Chuva clipe oficial"));
    await userEvent.click(await screen.findByRole("button", { name: "Usar este clipe: Rua da Chuva (Clipe)" }));
    await vi.waitFor(() =>
      expect(ipc.addToQueue).toHaveBeenLastCalledWith({
        singer: "Caio",
        url: "https://www.youtube.com/watch?v=karaokekara",
        title: "Rua da Chuva Karaokê",
        originalUrl: "https://www.youtube.com/watch?v=clipclipcli",
      }),
    );
  });

  it("without the YouTube tools, points to Ajustes", async () => {
    vi.mocked(ipc.getQueue).mockResolvedValue(state([]));
    vi.mocked(ipc.getSettings).mockResolvedValue({ youtubeTools: null } as ipc.AppSettings);
    renderQueue();
    await userEvent.click(await screen.findByRole("radio", { name: "Do YouTube" }));
    await userEvent.click(await screen.findByRole("button", { name: "Abrir Ajustes → YouTube" }));
    expect(navigate).toHaveBeenCalledWith({ name: "settings", section: "youtube" });
  });

  it(`back from a song: counts ${NEXT_S} s down to the next playable item, and Cancelar stops it`, async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    vi.mocked(ipc.getQueue).mockResolvedValue(
      state([item({ id: 1, playable: false, songId: null, job: job({}) }), item({ id: 2, position: 2, singerName: "Beto", title: "Estrela Cadente" })]),
    );
    vi.mocked(ipc.startQueueItem).mockResolvedValue({ sessionId: 5, roundId: 71, songId: "s2", participantId: 2 });
    renderQueue(true);
    const region = await screen.findByRole("region", { name: "Próxima música" });
    expect(region).toHaveTextContent(`Beto canta Estrela Cadente em ${NEXT_S} s`); // skips the item still preparing
    expect(replace).toHaveBeenCalledWith({ name: "queue" }); // Back from elsewhere won't restart it
    await act(() => vi.advanceTimersByTimeAsync(3000));
    expect(region).toHaveTextContent(`em ${NEXT_S - 3} s`);
    await act(() => vi.advanceTimersByTimeAsync(NEXT_S * 1000));
    await vi.waitFor(() => expect(ipc.startQueueItem).toHaveBeenCalledWith(2));
    expect(navigate).toHaveBeenCalledWith(expect.objectContaining({ name: "player", songId: "s2" }));
  });

  it("Cancelar stops the countdown", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    vi.mocked(ipc.getQueue).mockResolvedValue(state([item({})]));
    renderQueue(true);
    await screen.findByRole("region", { name: "Próxima música" });
    await userEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(screen.queryByRole("region", { name: "Próxima música" })).not.toBeInTheDocument();
    await act(() => vi.advanceTimersByTimeAsync((NEXT_S + 1) * 1000));
    expect(ipc.startQueueItem).not.toHaveBeenCalled();
  });

  it("Encerrar a noite asks first, then ends the queue session", async () => {
    vi.mocked(ipc.getQueue).mockResolvedValue(state([item({})]));
    vi.mocked(ipc.endQueue).mockResolvedValue(undefined);
    renderQueue();
    await userEvent.click(await screen.findByRole("button", { name: "Encerrar a noite" }));
    const dialog = screen.getByRole("dialog", { name: "Encerrar a noite?" });
    await userEvent.click(within(dialog).getByRole("button", { name: "Encerrar a noite" }));
    await vi.waitFor(() => expect(ipc.endQueue).toHaveBeenCalled());
  });
});

describe("PhoneAccess", () => {
  const wrap = () =>
    render(
      <ToastProvider>
        <PhoneAccess />
      </ToastProvider>,
    );

  it("starts off; turning on shows the QR as an image and the URL as text", async () => {
    vi.mocked(ipc.startLanServer).mockResolvedValue(lan);
    vi.mocked(ipc.regenerateLanCode).mockResolvedValue({ ...lan, url: "http://192.168.0.10:41420/?t=aa11" });
    vi.mocked(ipc.stopLanServer).mockResolvedValue(undefined);
    wrap();
    await userEvent.click(await screen.findByRole("button", { name: "Ligar acesso pelo celular" }));
    const img = await screen.findByRole("img", { name: "QR code do acesso pelo celular" });
    expect(img.getAttribute("src")).toBe(`data:image/svg+xml;utf8,${encodeURIComponent(lan.qrSvg)}`);
    expect(document.querySelector("svg")).toBeNull(); // never injected as markup
    expect(screen.getByText(lan.url)).toBeInTheDocument();
    expect(screen.getByText("O celular e este computador precisam estar no mesmo Wi-Fi.")).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Gerar novo código" }));
    expect(await screen.findByText("http://192.168.0.10:41420/?t=aa11")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Desligar" }));
    expect(await screen.findByRole("button", { name: "Ligar acesso pelo celular" })).toBeInTheDocument();
    expect(ipc.stopLanServer).toHaveBeenCalled();
  });

  it("shows an already running server", async () => {
    vi.mocked(ipc.getLanStatus).mockResolvedValue(lan);
    wrap();
    expect(await screen.findByText(lan.url)).toBeInTheDocument();
    expect(ipc.startLanServer).not.toHaveBeenCalled();
  });
});
