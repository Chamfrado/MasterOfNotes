import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../components/ui";
import * as ipc from "../lib/ipc";
import { NavContext } from "../nav";
import { Player, clock } from "./Player";

const replace = vi.fn();
vi.mock("../lib/ipc", () => ({
  listSongs: vi.fn(),
  getSettings: vi.fn(),
  startPerformance: vi.fn(),
  syncPerformance: vi.fn(() => Promise.resolve()),
  finishPerformance: vi.fn(),
  abortPerformance: vi.fn(() => Promise.resolve()),
  updateSong: vi.fn(() => Promise.resolve()),
  updateSettings: vi.fn(() => Promise.resolve()),
  onAudioError: vi.fn(() => Promise.resolve(() => {})),
  getGuideVocal: vi.fn(() => Promise.resolve(new ArrayBuffer(8))),
  getReference: vi.fn(() => Promise.resolve(null)),
  getLyrics: vi.fn(() => Promise.resolve([])),
  videoSrc: () => "asset://song.mp4",
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({ setFullscreen: vi.fn(() => Promise.resolve()), isFullscreen: () => Promise.resolve(false) }),
}));

const song: ipc.Song = {
  id: "s1",
  path: "C:/k/a.mp4",
  fileName: "a.mp4",
  title: "Aquarela",
  artist: null,
  extension: "mp4",
  sizeBytes: 1,
  durationMs: null,
  playable: "unknown",
  available: true,
  referenceStatus: "validated",
};
const passedCheck = { deviceId: null, videoVolume: 1, passed: true, atMs: 0 };
const settings = { videoVolume: 0.8, feedbackOverlay: "full", inputDeviceId: null, leakCheck: passedCheck } as ipc.AppSettings;
const navigate = vi.fn();
const back = vi.fn();

// jsdom has no media pipeline: emulate play/pause state + events, and the frame callback.
beforeEach(() => {
  vi.clearAllMocks();
  vi.useFakeTimers({ shouldAdvanceTime: true });
  vi.mocked(ipc.listSongs).mockResolvedValue([song]);
  vi.mocked(ipc.getSettings).mockResolvedValue(settings);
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
  URL.createObjectURL = vi.fn(() => "blob:guide");
  URL.revokeObjectURL = vi.fn();
});
afterEach(() => vi.useRealTimers());

async function renderToPlaying() {
  const { container, unmount } = render(
    <NavContext.Provider value={{ route: { name: "player", songId: "s1" }, navigate, replace, back }}>
      <ToastProvider>
        <Player songId="s1" />
      </ToastProvider>
    </NavContext.Provider>,
  );
  await screen.findByText("Carregando vídeo…");
  const video = container.querySelector("video")!;
  Object.defineProperty(video, "duration", { value: 120, configurable: true });
  Object.defineProperty(video, "paused", { value: true, configurable: true });
  fireEvent.loadedMetadata(video);
  fireEvent.click(await screen.findByRole("button", { name: "Começar" }));
  expect(await screen.findByText("3")).toBeInTheDocument();
  for (let i = 0; i < 3; i++) await act(() => vi.advanceTimersByTimeAsync(1000));
  return Object.assign(video, { unmountPlayer: unmount });
}

describe("clock", () => {
  it("formats seconds", () => {
    expect(clock(0)).toBe("0:00");
    expect(clock(185.9)).toBe("3:05");
    expect(clock(Number.NaN)).toBe("0:00");
  });
});

describe("Player", () => {
  it("loads metadata, counts down, plays and syncs with the real IPC calls", async () => {
    const video = await renderToPlaying();
    expect(ipc.updateSong).toHaveBeenCalledWith("s1", { durationMs: 120_000, playable: "yes" });
    expect(ipc.startPerformance).toHaveBeenCalledWith({ songId: "s1", roundId: null, participantId: null }, expect.any(Function));
    expect(video.paused).toBe(false);
    expect(ipc.syncPerformance).toHaveBeenCalledWith(0, true, false, false);
    expect(await screen.findByRole("button", { name: "Pausar (Espaço)" })).toBeInTheDocument();
    expect(video.volume).toBe(0.8);
  });

  it("feeds the note lane and the lyrics line once per song (SPEC-021 R9): the active lyrics version", async () => {
    const lines = [{ startMs: 0, endMs: 60_000, text: "Luz de vela no quintal" }]; // Lei 19: invented
    vi.mocked(ipc.getLyrics).mockResolvedValue([
      { id: 1, songId: "s1", source: "manual", language: "pt", lines: [{ startMs: 0, endMs: 1, text: "velha" }], status: "validated", revision: 1, active: false, offsetConfidence: null, sourceRef: null, createdMs: 0 },
      { id: 2, songId: "s1", source: "manual", language: "pt", lines, status: "validated", revision: 1, active: true, offsetConfidence: null, sourceRef: null, createdMs: 0 },
    ]);
    await renderToPlaying();
    expect(ipc.getReference).toHaveBeenCalledWith("s1");
    expect(ipc.getLyrics).toHaveBeenCalledTimes(1);
    vi.stubGlobal("requestAnimationFrame", (cb: FrameRequestCallback) => setTimeout(() => cb(0), 16));
    expect(await screen.findByText("Luz de vela no quintal")).toBeInTheDocument();
    vi.unstubAllGlobals();
  });

  it("stops the run and explains when the mic fails mid-song", async () => {
    const video = await renderToPlaying();
    await vi.waitFor(() => expect(ipc.onAudioError).toHaveBeenCalled()); // registered by an effect
    const onError = vi.mocked(ipc.onAudioError).mock.calls[0][0];
    act(() => onError({ code: "audio_device", message: "Problema com o microfone: desconectado." }));
    expect(screen.getByText("A apresentação foi interrompida. Problema com o microfone: desconectado.")).toHaveAttribute("role", "alert");
    expect(video.paused).toBe(true);
    // Rust already dropped the run: nothing to finish or abort.
    video.unmountPlayer();
    expect(ipc.abortPerformance).not.toHaveBeenCalled();
    expect(ipc.finishPerformance).not.toHaveBeenCalled();
  });

  it("Space pauses and resumes", async () => {
    const video = await renderToPlaying();
    fireEvent.keyDown(window, { key: " " });
    expect(video.paused).toBe(true);
    expect(ipc.syncPerformance).toHaveBeenLastCalledWith(0, false, false, false);
    expect(await screen.findByRole("button", { name: "Continuar (Espaço)" })).toBeInTheDocument();
    fireEvent.keyDown(window, { key: " " });
    expect(video.paused).toBe(false);
  });

  it("MSG-40: a resume that fails stays paused with a pt-BR way out (the English DOMException goes to the console)", async () => {
    const video = await renderToPlaying();
    fireEvent.keyDown(window, { key: " " });
    expect(video.paused).toBe(true);
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    video.play = () => Promise.reject(new DOMException("play() failed because the user didn't interact", "NotAllowedError"));
    fireEvent.keyDown(window, { key: " " });
    expect(await screen.findByText("O vídeo não voltou a tocar. Clique em Continuar para tentar de novo.")).toBeInTheDocument();
    expect(screen.queryByText(/user didn't interact/)).toBeNull();
    expect(screen.getByRole("button", { name: "Continuar (Espaço)" })).toBeInTheDocument(); // the run is still there
    expect(warn).toHaveBeenCalled();
    warn.mockRestore();
  });

  it("asks before a seek turns a competitive run into practice", async () => {
    const video = await renderToPlaying();
    fireEvent.keyDown(window, { key: "ArrowRight" });
    expect(screen.getByRole("dialog", { name: "Pular trecho?" })).toBeInTheDocument();
    expect(video.currentTime).toBe(0);
    fireEvent.click(screen.getByRole("button", { name: "Pular e virar treino" }));
    expect(video.currentTime).toBe(5);
    expect(screen.getAllByText(/Treino/).length).toBeGreaterThan(0);
    // Already practice: further seeks need no confirmation.
    fireEvent.keyDown(window, { key: "ArrowRight" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(video.currentTime).toBe(10);
  });

  it("volume keys and H persist settings", async () => {
    const video = await renderToPlaying();
    fireEvent.keyDown(window, { key: "ArrowUp" });
    expect(video.volume).toBe(0.85);
    expect(ipc.updateSettings).toHaveBeenCalledWith({ videoVolume: 0.85 });
    fireEvent.keyDown(window, { key: "h" });
    expect(ipc.updateSettings).toHaveBeenCalledWith({ feedbackOverlay: "compact" });
    expect(screen.getByRole("button", { name: /Painel: compacto/ })).toBeInTheDocument();
  });

  it("finishes the performance and opens the result on ended", async () => {
    const outcome: ipc.PerformanceOutcome = {
      performanceId: 7,
      competitive: true,
      result: null,
      exploratory: null,
      personalBest: null,
      songRecord: null,
    };
    vi.mocked(ipc.finishPerformance).mockResolvedValue(outcome);
    const video = await renderToPlaying();
    fireEvent.ended(video);
    await act(() => vi.advanceTimersByTimeAsync(0));
    expect(replace).toHaveBeenCalledWith({ name: "result", songId: "s1", outcome, round: undefined });
  });

  it("lyrics mode (SPEC-018): badge while singing, then 'Analisando a letra…' with progress before the result; Esc can't leave, skip cancels it", async () => {
    vi.mocked(ipc.startPerformance).mockResolvedValue({ competitive: true, reason: null, lyricsMode: "gate", lyricsReason: null });
    let report: (f: number) => void = () => {};
    let finish: (o: ipc.PerformanceOutcome) => void = () => {};
    vi.mocked(ipc.finishPerformance).mockImplementation((onProgress) => {
      report = onProgress ?? (() => {});
      return new Promise((r) => (finish = r));
    });
    const video = await renderToPlaying();
    expect(screen.getByText("Modo letra")).toBeInTheDocument();
    fireEvent.ended(video);
    expect(await screen.findByRole("heading", { name: "Analisando a letra…" })).toBeInTheDocument();
    // Re-QA N7: no skip before finish_performance is in Rust (its first progress message);
    // an earlier abort would drop the run and finish would fail with no_performance.
    expect(screen.queryByRole("button", { name: "Pular análise da letra" })).toBeNull();
    act(() => report(0.6));
    expect(screen.getByRole("progressbar", { name: "Análise da letra" })).toHaveAttribute("value", "0.6");
    const esc = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
    window.dispatchEvent(esc);
    expect(esc.defaultPrevented).toBe(true); // App's Esc = back ignores prevented events
    expect(replace).not.toHaveBeenCalled();
    // #15: skipping cancels the analysis in Rust; finish_performance then resolves with the pitch-only run.
    vi.mocked(ipc.abortPerformance).mockClear();
    fireEvent.click(screen.getByRole("button", { name: "Pular análise da letra" }));
    expect(ipc.abortPerformance).toHaveBeenCalledTimes(1);
    const outcome = { performanceId: 8, competitive: true, result: null, exploratory: null, personalBest: null, songRecord: null };
    await act(async () => finish(outcome));
    expect(replace).toHaveBeenCalledWith({ name: "result", songId: "s1", outcome, round: undefined });
  });

  it("says why lyrics scoring is off for this run (lyricsReason)", async () => {
    vi.mocked(ipc.startPerformance).mockResolvedValue({
      competitive: true,
      reason: null,
      lyricsMode: "off",
      lyricsReason: "Esta música ainda não tem letra: vale só a afinação.",
    });
    vi.mocked(ipc.finishPerformance).mockResolvedValue({ performanceId: 9, competitive: true, result: null, exploratory: null, personalBest: null, songRecord: null });
    const video = await renderToPlaying();
    expect(screen.getByText("Esta música ainda não tem letra: vale só a afinação.")).toBeInTheDocument();
    expect(screen.queryByText("Modo letra")).toBeNull();
    fireEvent.ended(video);
    await act(() => vi.advanceTimersByTimeAsync(0));
    expect(screen.queryByRole("heading", { name: "Analisando a letra…" })).toBeNull(); // pitch only: straight to the result
    expect(replace).toHaveBeenCalled();
  });

  it("warns when the mic picks up the music outside notes (R9)", async () => {
    await renderToPlaying();
    const onTick = vi.mocked(ipc.startPerformance).mock.calls[0][1];
    const tick: ipc.LiveTick = { mic: { rmsDbfs: -20, f0Hz: 220, confidence: 0.9, voiced: true, clipped: false }, feedback: null };
    act(() => {
      for (let i = 0; i < 300; i++) onTick(tick);
    });
    expect(screen.getByText(/captando a música/)).toBeInTheDocument();
  });

  it("offers the leak test shortcut when the check is pending (T-004-06)", async () => {
    vi.mocked(ipc.getSettings).mockResolvedValue({ ...settings, leakCheck: null });
    const { container } = render(
      <NavContext.Provider value={{ route: { name: "player", songId: "s1" }, navigate, replace, back: vi.fn() }}>
        <ToastProvider>
          <Player songId="s1" />
        </ToastProvider>
      </NavContext.Provider>,
    );
    await screen.findByText("Carregando vídeo…");
    const video = container.querySelector("video")!;
    Object.defineProperty(video, "duration", { value: 120, configurable: true });
    fireEvent.loadedMetadata(video);
    expect(await screen.findByRole("button", { name: "Começar como treino" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Fazer teste" }));
    expect(navigate).toHaveBeenCalledWith({ name: "mic" });
  });

  it("shows the codec hint and marks the song unplayable on media error", async () => {
    const { container } = render(
      <NavContext.Provider value={{ route: { name: "player", songId: "s1" }, navigate, replace, back: vi.fn() }}>
        <ToastProvider>
          <Player songId="s1" />
        </ToastProvider>
      </NavContext.Provider>,
    );
    await screen.findByText("Carregando vídeo…");
    fireEvent.error(container.querySelector("video")!);
    expect(await screen.findByText(/H\.264 e áudio AAC/)).toBeInTheDocument();
    expect(ipc.updateSong).toHaveBeenCalledWith("s1", { playable: "no" });
  });

  it("a file that is gone (song_file_missing) shows Rust's reason, not the codec hint (T-022-14)", async () => {
    const message = "O arquivo desta música não foi encontrado. Confira se o disco está conectado.";
    vi.mocked(ipc.updateSong).mockRejectedValueOnce({ code: "song_file_missing", message });
    const { container } = render(
      <NavContext.Provider value={{ route: { name: "player", songId: "s1" }, navigate, replace, back: vi.fn() }}>
        <ToastProvider>
          <Player songId="s1" />
        </ToastProvider>
      </NavContext.Provider>,
    );
    await screen.findByText("Carregando vídeo…");
    fireEvent.error(container.querySelector("video")!);
    expect(await screen.findByText(message)).toBeInTheDocument();
    expect(screen.queryByText(/H\.264 e áudio AAC/)).toBeNull();
  });

  it("UX-02: a song without a reference says so before starting, offers 'Preparar referência', and starts as training", async () => {
    vi.mocked(ipc.listSongs).mockResolvedValue([{ ...song, referenceStatus: "none" }]);
    const { container, unmount } = render(
      <NavContext.Provider value={{ route: { name: "player", songId: "s1" }, navigate, replace, back }}>
        <ToastProvider>
          <Player songId="s1" />
        </ToastProvider>
      </NavContext.Provider>,
    );
    await screen.findByText("Carregando vídeo…");
    fireEvent.loadedMetadata(container.querySelector("video")!);
    expect(await screen.findByText("Esta música ainda não tem referência: você canta, mas não ganha nota.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Começar como treino" })).toBeInTheDocument();
    expect(screen.getByText(/Espaço pausa · ← → pulam 5 s/)).toBeInTheDocument(); // UX-15
    fireEvent.click(screen.getByRole("button", { name: "Preparar referência" }));
    expect(navigate).toHaveBeenCalledWith({ name: "reference", songId: "s1" });
    unmount();

    vi.mocked(ipc.listSongs).mockResolvedValue([{ ...song, referenceStatus: "experimental" }]);
    const second = render(
      <NavContext.Provider value={{ route: { name: "player", songId: "s1" }, navigate, replace, back }}>
        <ToastProvider>
          <Player songId="s1" />
        </ToastProvider>
      </NavContext.Provider>,
    );
    await screen.findByText("Carregando vídeo…");
    fireEvent.loadedMetadata(second.container.querySelector("video")!);
    expect(await screen.findByText("A referência ainda não foi conferida: esta vez é treino.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Conferir referência" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Começar como treino" })).toBeInTheDocument();
  });

  it("UX-03: Esc or Sair mid-song pauses and asks; 'Continuar cantando' resumes, 'Sair sem salvar' leaves", async () => {
    const video = await renderToPlaying();
    const esc = fireEvent.keyDown(window, { key: "Escape" });
    expect(esc).toBe(false); // prevented: App's Esc = back does not run
    const dialog = screen.getByRole("dialog", { name: "Sair sem salvar?" });
    expect(dialog).toHaveTextContent("esta apresentação é descartada");
    expect(video.paused).toBe(true);
    expect(back).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Continuar cantando" }));
    expect(video.paused).toBe(false);
    expect(screen.queryByRole("dialog", { name: "Sair sem salvar?" })).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Sair (Esc)" }));
    fireEvent.click(screen.getByRole("button", { name: "Sair sem salvar" }));
    expect(back).toHaveBeenCalledTimes(1);
    expect(video.paused).toBe(true); // the closing dialog does not resume on the way out
  });

  it("aborts an open performance when leaving", async () => {
    const video = await renderToPlaying();
    video.unmountPlayer();
    expect(ipc.abortPerformance).toHaveBeenCalledTimes(1);
  });

  describe("voz guia (SPEC-020 R7/R8)", () => {
    const guideSong = { ...song, guideOffsetMs: 0 };
    const slider = () => screen.getByRole("slider", { name: "Voz guia (G)" });
    const guideSyncs = () => vi.mocked(ipc.syncPerformance).mock.calls.filter((c) => c[3] === true);

    it("starts at 0; the first raise of a competitive run asks; declining keeps it at 0 and competitive", async () => {
      vi.mocked(ipc.listSongs).mockResolvedValue([guideSong]);
      await renderToPlaying();
      expect(await screen.findByRole("slider", { name: "Voz guia (G)" })).toHaveValue("0");
      expect(ipc.getGuideVocal).toHaveBeenCalledWith("s1");
      fireEvent.change(slider(), { target: { value: "0.4" } });
      expect(screen.getByRole("dialog", { name: "Ligar a voz guia?" })).toHaveTextContent(
        "Com a voz guia, esta vez vira treino e não entra no ranking.",
      );
      fireEvent.click(screen.getByRole("button", { name: "Continuar valendo" }));
      expect(slider()).toHaveValue("0");
      expect(guideSyncs()).toHaveLength(0);
      expect(screen.queryByText("Treino — fora do ranking")).toBeNull();

      fireEvent.change(slider(), { target: { value: "0.4" } });
      fireEvent.click(screen.getByRole("button", { name: "Ligar e virar treino" }));
      expect(slider()).toHaveValue("0.4");
      expect(guideSyncs().length).toBeGreaterThan(0); // Rust hears it at once (training + no lyrics analysis)
      expect(screen.getByText("Treino — fora do ranking")).toBeInTheDocument();
      // Turning it back down keeps the run training, and no second question.
      fireEvent.change(slider(), { target: { value: "0" } });
      fireEvent.change(slider(), { target: { value: "0.2" } });
      expect(screen.queryByRole("dialog", { name: "Ligar a voz guia?" })).toBeNull();
      expect(screen.getByText("Treino — fora do ranking")).toBeInTheDocument();
    });

    it("G toggles 50%/0; already training (not competitive) it does not ask", async () => {
      vi.mocked(ipc.listSongs).mockResolvedValue([guideSong]);
      vi.mocked(ipc.startPerformance).mockResolvedValue({ competitive: false, reason: "Treino." });
      await renderToPlaying();
      await screen.findByRole("slider", { name: "Voz guia (G)" });
      fireEvent.keyDown(window, { key: "g" });
      expect(screen.queryByRole("dialog")).toBeNull();
      expect(slider()).toHaveValue("0.5");
      fireEvent.keyDown(window, { key: "G" });
      expect(slider()).toHaveValue("0");
    });

    it("a song without a guide vocal has no slider and loads nothing", async () => {
      await renderToPlaying();
      await screen.findByRole("button", { name: "Pausar (Espaço)" });
      expect(screen.queryByRole("slider", { name: "Voz guia (G)" })).toBeNull();
      expect(ipc.getGuideVocal).not.toHaveBeenCalled();
    });
  });
});
