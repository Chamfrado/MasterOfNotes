import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import * as ipc from "../lib/ipc";
import { TvApp } from "./TvApp";

vi.mock("../lib/ipc", () => ({
  getSettings: vi.fn(),
  listSongs: vi.fn(),
  onSettingsChanged: vi.fn(),
  onTvCommand: vi.fn(),
  sendTvStatus: vi.fn(() => Promise.resolve()),
  getQueue: vi.fn(),
  onQueueChanged: vi.fn(() => Promise.resolve(() => {})),
  getLanStatus: vi.fn(),
  onLanChanged: vi.fn(),
  startQueueItem: vi.fn(),
  skipQueueItem: vi.fn(),
  // the reused Player Stage
  startPerformance: vi.fn(),
  syncPerformance: vi.fn(() => Promise.resolve()),
  finishPerformance: vi.fn(),
  abortPerformance: vi.fn(() => Promise.resolve()),
  updateSong: vi.fn(() => Promise.resolve()),
  updateSettings: vi.fn(() => Promise.resolve()),
  onAudioError: vi.fn(() => Promise.resolve(() => {})),
  getGuideVocal: vi.fn(),
  getReference: vi.fn(() => Promise.resolve(null)),
  getLyrics: vi.fn(() => Promise.resolve([])),
  videoSrc: () => "asset://song.mp4",
}));
const setFullscreen = vi.fn(() => Promise.resolve());
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ setFullscreen, isFullscreen: () => Promise.resolve(true) }) }));

const song: ipc.Song = {
  id: "s1",
  path: "C:/k/a.mp4",
  fileName: "a.mp4",
  title: "Aquarela",
  artist: null,
  extension: "mp4",
  sizeBytes: 1,
  durationMs: null,
  playable: "yes",
  available: true,
  referenceStatus: "validated",
};
const settings = { videoVolume: 0.8, feedbackOverlay: "full", reducedMotion: "system", tvMode: false } as ipc.AppSettings;
const emptyQueue: ipc.QueueState = { sessionId: 1, items: [], scoreboard: [] };
const outcome: ipc.PerformanceOutcome = {
  performanceId: 9,
  competitive: true,
  result: { score: 81.5, pitch: 0.8, rhythm: 0.8, sustain: 0.8, coverage: 1, notesTotal: 10, notesHit: 8, algorithmVersion: 1 },
  exploratory: null,
  personalBest: null,
  songRecord: null,
};
const lan: ipc.LanInfo = { url: "http://192.168.0.10:7000/?c=1234", qrSvg: "<svg/>" } as ipc.LanInfo;

let command: (c: ipc.TvCommand) => void = () => {};
let lanChanged: (i: ipc.LanInfo | null) => void = () => {};
const statuses = () => vi.mocked(ipc.sendTvStatus).mock.calls.map((c) => c[0]);
const lastStatus = () => statuses()[statuses().length - 1];

beforeEach(() => {
  vi.clearAllMocks();
  vi.useFakeTimers({ shouldAdvanceTime: true });
  delete document.documentElement.dataset.tv;
  vi.mocked(ipc.getSettings).mockResolvedValue(settings);
  vi.mocked(ipc.listSongs).mockResolvedValue([song]);
  vi.mocked(ipc.onSettingsChanged).mockResolvedValue(() => {});
  vi.mocked(ipc.onTvCommand).mockImplementation((cb) => {
    command = cb;
    return Promise.resolve(() => {});
  });
  vi.mocked(ipc.getQueue).mockResolvedValue(emptyQueue);
  vi.mocked(ipc.getLanStatus).mockResolvedValue(null);
  vi.mocked(ipc.onLanChanged).mockImplementation((cb) => {
    lanChanged = cb;
    return Promise.resolve(() => {});
  });
  vi.mocked(ipc.startPerformance).mockResolvedValue({ competitive: true, reason: null });
  const proto = HTMLMediaElement.prototype as unknown as Record<string, unknown>;
  proto.play = function (this: HTMLMediaElement) {
    Object.defineProperty(this, "paused", { value: false, configurable: true });
    this.dispatchEvent(new Event("play"));
    return Promise.resolve();
  };
  proto.pause = function (this: HTMLMediaElement) {
    Object.defineProperty(this, "paused", { value: true, configurable: true });
    this.dispatchEvent(new Event("pause"));
  };
  proto.requestVideoFrameCallback = () => 1;
  proto.cancelVideoFrameCallback = () => {};
});
afterEach(() => vi.useRealTimers());

/** play → the Stage loads and starts by itself (no "Começar"), then the 3-2-1 countdown. */
async function playOnTv(round?: ipc.TvRound) {
  await vi.waitFor(() => expect(ipc.onTvCommand).toHaveBeenCalled()); // this render's listener, not the last test's
  act(() => command({ type: "play", songId: "s1", round }));
  const video = (await screen.findByText("Carregando vídeo…")) && document.querySelector("video")!;
  Object.defineProperty(video, "duration", { value: 120, configurable: true });
  Object.defineProperty(video, "paused", { value: true, configurable: true });
  fireEvent.loadedMetadata(video);
  expect(await screen.findByText("3")).toBeInTheDocument();
  for (let i = 0; i < 3; i++) await act(() => vi.advanceTimersByTimeAsync(1000));
  return video;
}

describe("TvApp (SPEC-021)", () => {
  it("between songs: large text, empty-queue hint, the QR only while the phone server is on (lan://changed)", async () => {
    render(<TvApp />);
    expect(await screen.findByText("Adicione músicas pelo notebook ou pelo celular.")).toBeInTheDocument();
    expect(document.documentElement.dataset.tv).toBe("on");
    expect(screen.queryByAltText("QR code do acesso pelo celular")).toBeNull();
    await vi.waitFor(() => expect(ipc.onLanChanged).toHaveBeenCalled());
    act(() => lanChanged(lan));
    expect(screen.getByAltText("QR code do acesso pelo celular")).toBeInTheDocument();
    act(() => lanChanged(null));
    expect(screen.queryByAltText("QR code do acesso pelo celular")).toBeNull();
    expect(lastStatus()).toMatchObject({ phase: "between", songId: null });
  });

  it("play → starts on its own without controls, reports ~4 Hz; pause/resume; end scores and shows the result, then between", async () => {
    vi.mocked(ipc.finishPerformance).mockResolvedValue(outcome);
    render(<TvApp />);
    await screen.findByText("Adicione músicas pelo notebook ou pelo celular.");
    const video = await playOnTv();
    expect(video.paused).toBe(false);
    expect(screen.queryByRole("button")).toBeNull(); // controls live on the notebook
    expect(screen.getByRole("main")).toContainElement(video); // A11Y-405: the singing view has its landmark
    await act(() => vi.advanceTimersByTimeAsync(300));
    expect(lastStatus()).toMatchObject({ phase: "playing", songId: "s1", competitive: true, videoVolume: 0.8, guideVolume: 0 });

    act(() => command({ type: "pause" }));
    expect(video.paused).toBe(true);
    await act(() => vi.advanceTimersByTimeAsync(300));
    expect(lastStatus()).toMatchObject({ phase: "paused" });
    act(() => command({ type: "resume" }));
    expect(video.paused).toBe(false);
    act(() => command({ type: "volume", video: 0.5 }));
    expect(video.volume).toBe(0.5);

    await act(async () => command({ type: "end" }));
    expect(ipc.finishPerformance).toHaveBeenCalledTimes(1);
    expect(await screen.findByLabelText("81,5 pontos")).toBeInTheDocument();
    expect(statuses().find((s) => s.phase === "result")).toMatchObject({ outcome, score: 81.5 });
    await act(() => vi.advanceTimersByTimeAsync(10_000));
    expect(await screen.findByText("Adicione músicas pelo notebook ou pelo celular.")).toBeInTheDocument();
    expect(setFullscreen).not.toHaveBeenCalled(); // Rust owns the TV's fullscreen
  });

  it("queue: after the result, the next item counts down 10 s and starts by itself on the TV", async () => {
    vi.mocked(ipc.finishPerformance).mockResolvedValue(outcome);
    const next: ipc.QueueItem = { id: 2, position: 2, singerName: "Bia", participantId: 5, songId: "s1", title: "Aquarela", status: "queued", job: null, playable: true, referenceStatus: "validated", roundId: null, score: null };
    vi.mocked(ipc.getQueue).mockResolvedValue({ ...emptyQueue, items: [next], scoreboard: [{ rank: 1, participantId: 4, name: "Ana", best: 81.5, runs: 1 }] });
    vi.mocked(ipc.startQueueItem).mockResolvedValue({ sessionId: 1, roundId: 12, songId: "s1", participantId: 5 });
    render(<TvApp />);
    expect(await screen.findByText("Próximo: Bia — Aquarela")).toBeInTheDocument();
    expect(screen.getByText("Aguardando o notebook para começar.")).toBeInTheDocument(); // no auto start before a song
    await playOnTv({ sessionId: 1, roundId: 11, participantId: 4, queue: true });
    await act(async () => command({ type: "end" }));
    expect(await screen.findByRole("region", { name: "Placar da noite" })).toBeInTheDocument();
    await act(() => vi.advanceTimersByTimeAsync(10_000));
    expect(await screen.findByText("Começa em 10 s")).toBeInTheDocument();
    // A11Y-406: the live region says it once; the seconds are outside it.
    expect(screen.getByText("A próxima música começa em instantes.")).toHaveAttribute("role", "status");
    expect(screen.getByText("Começa em 10 s").closest('[role="status"]')).toBeNull();
    expect(lastStatus()).toMatchObject({ phase: "between", countdownS: 10 }); // Q1: the notebook stays busy meanwhile
    for (let i = 0; i < 10; i++) await act(() => vi.advanceTimersByTimeAsync(1000));
    expect(ipc.startQueueItem).toHaveBeenCalledWith(2);
    expect(await screen.findByText("Carregando vídeo…")).toBeInTheDocument();
    expect(statuses().some((s) => s.phase === "between" && s.countdownS == null && statuses().indexOf(s) > statuses().findIndex((x) => x.countdownS === 10))).toBe(false); // no free gap before the Stage
  });

  it("Q1: 'Sair' on the notebook during the countdown cancels it (nothing starts, the notebook is free)", async () => {
    vi.mocked(ipc.finishPerformance).mockResolvedValue(outcome);
    const next: ipc.QueueItem = { id: 2, position: 2, singerName: "Bia", participantId: 5, songId: "s1", title: "Aquarela", status: "queued", job: null, playable: true, referenceStatus: "validated", roundId: null, score: null };
    vi.mocked(ipc.getQueue).mockResolvedValue({ ...emptyQueue, items: [next] });
    render(<TvApp />);
    await screen.findByText("Próximo: Bia — Aquarela");
    await playOnTv({ sessionId: 1, roundId: 11, participantId: 4, queue: true });
    await act(async () => command({ type: "end" }));
    await act(() => vi.advanceTimersByTimeAsync(10_000));
    expect(await screen.findByText("Começa em 10 s")).toBeInTheDocument();
    act(() => command({ type: "exit" }));
    expect(await screen.findByText("Aguardando o notebook para começar.")).toBeInTheDocument();
    expect(lastStatus()).toMatchObject({ phase: "between", countdownS: null });
    await act(() => vi.advanceTimersByTimeAsync(12_000));
    expect(ipc.startQueueItem).not.toHaveBeenCalled();
  });

  it("Q9: start_performance fails (e.g. Rust's busy): back between songs with the reason, sent to the notebook", async () => {
    const reason = "Outra janela está usando o microfone agora.";
    vi.mocked(ipc.startPerformance).mockRejectedValue({ code: "busy", message: reason });
    render(<TvApp />);
    await screen.findByText("Adicione músicas pelo notebook ou pelo celular.");
    await vi.waitFor(() => expect(ipc.onTvCommand).toHaveBeenCalled());
    act(() => command({ type: "play", songId: "s1" }));
    const video = (await screen.findByText("Carregando vídeo…")) && document.querySelector("video")!;
    Object.defineProperty(video, "duration", { value: 120, configurable: true });
    fireEvent.loadedMetadata(video);
    expect(await screen.findByRole("heading", { name: "Entre músicas" })).toBeInTheDocument();
    expect(screen.getAllByText(reason).length).toBeGreaterThan(0);
    await vi.waitFor(() => expect(lastStatus()).toMatchObject({ phase: "between", reason }));
  });

  it("exit discards the run (abort) and goes back between songs; skip also skips the queue item", async () => {
    vi.mocked(ipc.getQueue).mockResolvedValue({ ...emptyQueue, items: [{ id: 3, position: 1, singerName: "Ana", participantId: 4, songId: "s1", title: "Aquarela", status: "playing", job: null, playable: true, referenceStatus: "validated", roundId: 11, score: null }] });
    render(<TvApp />);
    await screen.findByRole("heading", { name: "Entre músicas" });
    await vi.waitFor(() => expect(ipc.onTvCommand).toHaveBeenCalled());
    await playOnTv();
    act(() => command({ type: "exit" }));
    expect(ipc.abortPerformance).toHaveBeenCalledTimes(1);
    expect(await screen.findByRole("heading", { name: "Entre músicas" })).toBeInTheDocument();

    await playOnTv({ sessionId: 1, roundId: 11, participantId: 4, queue: true });
    act(() => command({ type: "skip" }));
    expect(ipc.abortPerformance).toHaveBeenCalledTimes(2);
    await vi.waitFor(() => expect(ipc.skipQueueItem).toHaveBeenCalledWith(3));
  });
});
