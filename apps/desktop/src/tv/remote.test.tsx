import { act, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../components/ui";
import * as ipc from "../lib/ipc";
import { RemoteBar, TV_BUSY, TV_CLOSED, TvProvider, TvSettings, useTv } from "./remote";

vi.mock("../lib/ipc", () => ({
  tvWindowOpen: vi.fn(),
  openTvWindow: vi.fn(),
  closeTvWindow: vi.fn(() => Promise.resolve()),
  onTvStatus: vi.fn(),
  onTvClosed: vi.fn(),
  onAudioError: vi.fn(() => Promise.resolve(() => {})),
  sendTvCommand: vi.fn(() => Promise.resolve()),
  listSongs: vi.fn(),
}));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({}) })); // Player module import (clock)

const song = { id: "s1", title: "Aquarela", guideOffsetMs: 0 } as ipc.Song;
const playing: ipc.TvStatus = {
  phase: "playing",
  songId: "s1",
  timeMs: 65_000,
  durationMs: 185_000,
  score: 72,
  competitive: true,
  reason: null,
  videoVolume: 0.8,
  guideVolume: 0,
};
let status: (s: ipc.TvStatus) => void = () => {};
let closed: () => void = () => {};

function Busy() {
  return <p data-testid="busy">{useTv().busy ?? "livre"}</p>;
}
const renderRemote = () =>
  render(
    <ToastProvider>
      <TvProvider>
        <Busy />
        <TvSettings />
        <RemoteBar />
      </TvProvider>
    </ToastProvider>,
  );
const sent = () => vi.mocked(ipc.sendTvCommand).mock.calls.map((c) => c[0]);

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(ipc.tvWindowOpen).mockResolvedValue(false);
  vi.mocked(ipc.listSongs).mockResolvedValue([song]);
  vi.mocked(ipc.onTvStatus).mockImplementation((cb) => {
    status = cb;
    return Promise.resolve(() => {});
  });
  vi.mocked(ipc.onTvClosed).mockImplementation((cb) => {
    closed = cb;
    return Promise.resolve(() => {});
  });
});

describe("TV remote (SPEC-021 R8)", () => {
  it("no bar between songs; while singing: song, time, score, and every control sends its command", async () => {
    renderRemote();
    await vi.waitFor(() => expect(ipc.onTvStatus).toHaveBeenCalled());
    act(() => status({ ...playing, phase: "between", songId: null }));
    expect(screen.queryByRole("region", { name: "Controle da TV" })).toBeNull();
    expect(screen.getByTestId("busy")).toHaveTextContent("livre");

    act(() => status(playing));
    const bar = await screen.findByRole("region", { name: "Controle da TV" });
    expect(await within(bar).findByText("Na TV: Aquarela")).toBeInTheDocument();
    // Q4 (Law 16): the live region has the song and phase; the clock sits outside it.
    expect(within(bar).getByRole("status")).toHaveTextContent("Na TV: Aquarela — Tocando");
    expect(within(bar).getByRole("status")).not.toHaveTextContent("1:05");
    expect(within(bar).getByText("1:05 de 3:05")).toBeInTheDocument();
    expect(within(bar).getByLabelText("72 pontos")).toBeInTheDocument();
    expect(screen.getByTestId("busy")).toHaveTextContent(TV_BUSY); // mic-heavy actions are off meanwhile
    expect(screen.getByRole("button", { name: "Fechar a tela da TV" })).toBeInTheDocument(); // a status = the TV is open

    await userEvent.click(within(bar).getByRole("button", { name: "Pausar" }));
    await userEvent.click(within(bar).getByRole("button", { name: "Terminar e ver a nota" })); // UX-03: the label says what happens
    await userEvent.click(within(bar).getByRole("button", { name: "Painel" }));
    fireEvent.change(within(bar).getByRole("slider", { name: "Volume" }), { target: { value: "0.5" } });
    expect(sent()).toEqual([{ type: "pause" }, { type: "end" }, { type: "overlay" }, { type: "volume", video: 0.5 }]);

    act(() => status({ ...playing, phase: "paused" }));
    await userEvent.click(within(bar).getByRole("button", { name: "Continuar" }));
    expect(sent()[sent().length - 1]).toEqual({ type: "resume" });
  });

  it("guide vocal on the remote: the first raise of a competitive run asks (SPEC-020 R7); training runs don't", async () => {
    renderRemote();
    await vi.waitFor(() => expect(ipc.onTvStatus).toHaveBeenCalled());
    act(() => status(playing));
    const slider = await screen.findByRole("slider", { name: "Voz guia" });
    fireEvent.change(slider, { target: { value: "0.5" } });
    const dialog = screen.getByRole("dialog", { name: "Ligar a voz guia?" });
    expect(sent()).toEqual([]);
    await userEvent.click(within(dialog).getByRole("button", { name: "Ligar e virar treino" }));
    expect(sent()).toEqual([{ type: "volume", guide: 0.5 }]);

    act(() => status({ ...playing, competitive: false, reason: "Voz guia ligada: esta vez é treino.", guideVolume: 0.5 }));
    expect(screen.getByText("Voz guia ligada: esta vez é treino.")).toBeInTheDocument();
    fireEvent.change(slider, { target: { value: "0.2" } });
    expect(sent()[sent().length - 1]).toEqual({ type: "volume", guide: 0.2 });
  });

  it("analyzing: only 'Pular análise da letra' (no exit while the run is being saved)", async () => {
    renderRemote();
    await vi.waitFor(() => expect(ipc.onTvStatus).toHaveBeenCalled());
    act(() => status({ ...playing, phase: "analyzing" }));
    const bar = await screen.findByRole("region", { name: "Controle da TV" });
    expect(within(bar).queryByRole("button", { name: "Sair" })).toBeNull();
    await userEvent.click(within(bar).getByRole("button", { name: "Pular análise da letra" }));
    expect(sent()).toEqual([{ type: "skipLyricsAnalysis" }]);
  });

  it("the TV closed mid-song: says the song was interrupted and the notebook is back to normal", async () => {
    renderRemote();
    await vi.waitFor(() => expect(ipc.onTvClosed).toHaveBeenCalled());
    act(() => status(playing));
    await screen.findByRole("region", { name: "Controle da TV" });
    act(() => closed());
    expect(await screen.findByText(TV_CLOSED)).toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "Controle da TV" })).toBeNull();
    expect(screen.getByTestId("busy")).toHaveTextContent("livre");
    expect(screen.getByRole("button", { name: "Abrir na TV" })).toBeInTheDocument();
  });

  it("Ajustes → Tela da TV: one monitor shows Rust's reason; open/close otherwise", async () => {
    vi.mocked(ipc.openTvWindow)
      .mockRejectedValueOnce({ code: "single_monitor", message: "Conecte a TV como tela estendida (Windows + P → Estender)." })
      .mockResolvedValue();
    renderRemote();
    await userEvent.click(await screen.findByRole("button", { name: "Abrir na TV" }));
    expect(await screen.findByText("Conecte a TV como tela estendida (Windows + P → Estender).")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Abrir na TV" }));
    await userEvent.click(await screen.findByRole("button", { name: "Fechar a tela da TV" }));
    expect(ipc.closeTvWindow).toHaveBeenCalledTimes(1);
    expect(await screen.findByRole("button", { name: "Abrir na TV" })).toBeInTheDocument();
  });

  it("Q1: busy during the result and the countdown to the next queue item (Sair cancels it); free only between songs with nothing to start", async () => {
    renderRemote();
    await vi.waitFor(() => expect(ipc.onTvStatus).toHaveBeenCalled());
    act(() => status({ ...playing, phase: "result", score: 81 }));
    expect(screen.getByTestId("busy")).toHaveTextContent(TV_BUSY);

    act(() => status({ ...playing, phase: "between", songId: null, countdownS: 7 }));
    expect(screen.getByTestId("busy")).toHaveTextContent(TV_BUSY);
    const bar = screen.getByRole("region", { name: "Controle da TV" });
    expect(within(bar).getByRole("status")).toHaveTextContent("Na TV: a próxima música da fila vai começar sozinha");
    expect(within(bar).getByText("Em 7 s")).toBeInTheDocument(); // outside the live region (Q4)
    await userEvent.click(within(bar).getByRole("button", { name: "Sair" }));
    expect(sent()).toEqual([{ type: "exit" }]);

    act(() => status({ ...playing, phase: "between", songId: null, countdownS: null }));
    expect(screen.getByTestId("busy")).toHaveTextContent("livre");
    expect(screen.queryByRole("region", { name: "Controle da TV" })).toBeNull();
  });

  it("Q9 (Law 13): the TV failed to start and went back between songs: the notebook shows why, once", async () => {
    renderRemote();
    await vi.waitFor(() => expect(ipc.onTvStatus).toHaveBeenCalled());
    act(() => status({ ...playing, phase: "countdown", timeMs: 0 }));
    const reason = "O microfone não está disponível.";
    act(() => status({ ...playing, phase: "between", songId: null, reason }));
    expect(await screen.findByText(reason)).toBeInTheDocument();
    act(() => status({ ...playing, phase: "between", songId: null, reason })); // the same status again: no second toast
    expect(screen.getAllByText(reason)).toHaveLength(1);
  });

  it("Q5: a dragged slider keeps its value until the (late) status catches up", async () => {
    renderRemote();
    await vi.waitFor(() => expect(ipc.onTvStatus).toHaveBeenCalled());
    act(() => status(playing));
    const volume = await screen.findByRole("slider", { name: "Volume" });
    fireEvent.change(volume, { target: { value: "0.5" } });
    act(() => status(playing)); // a status from before the command: still 0.8
    expect(volume).toHaveValue("0.5");
    act(() => status({ ...playing, videoVolume: 0.5 }));
    fireEvent.change(volume, { target: { value: "0.45" } });
    fireEvent.change(volume, { target: { value: "0.4" } }); // faster than the status: steps from the dragged value
    expect(sent().slice(-2)).toEqual([{ type: "volume", video: 0.45 }, { type: "volume", video: 0.4 }]);
    expect(volume).toHaveValue("0.4");
  });

  it("UX-03: 'Pular (sem nota)' and 'Sair (sem nota)' mid-song pause and ask first; 'Continuar cantando' resumes", async () => {
    renderRemote();
    await vi.waitFor(() => expect(ipc.onTvStatus).toHaveBeenCalled());
    act(() => status(playing));
    const bar = await screen.findByRole("region", { name: "Controle da TV" });
    await userEvent.click(within(bar).getByRole("button", { name: "Pular (sem nota)" }));
    let dialog = screen.getByRole("dialog", { name: "Pular sem salvar?" });
    expect(sent()).toEqual([{ type: "pause" }]); // nothing discarded yet
    await userEvent.click(within(dialog).getByRole("button", { name: "Continuar cantando" }));
    expect(sent()).toEqual([{ type: "pause" }, { type: "resume" }]);

    await userEvent.click(within(bar).getByRole("button", { name: "Sair (sem nota)" }));
    dialog = screen.getByRole("dialog", { name: "Sair sem salvar?" });
    await userEvent.click(within(dialog).getByRole("button", { name: "Sair sem salvar" }));
    expect(sent().slice(-2)).toEqual([{ type: "pause" }, { type: "exit" }]);

    act(() => status({ ...playing, phase: "result", score: 72 })); // after the song, nothing to lose: no question
    await userEvent.click(within(bar).getByRole("button", { name: "Sair" }));
    expect(sent()[sent().length - 1]).toEqual({ type: "exit" });
  });
});
