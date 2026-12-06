import { act, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../components/ui";
import * as ipc from "../lib/ipc";
import { NavContext } from "../nav";
import { Reference } from "./Reference";
import { TV_BUSY, TV_STOPPED_JOB, TvProvider } from "../tv/remote";

const replace = vi.fn();
const navigate = vi.fn();
vi.mock("../lib/ipc", () => ({
  listSongs: vi.fn(),
  getReference: vi.fn(),
  listMidiTracks: vi.fn(),
  importReference: vi.fn(),
  setReferenceOffset: vi.fn(),
  setReferenceNotes: vi.fn(),
  setReferenceStatus: vi.fn(),
  startPerformance: vi.fn(),
  syncPerformance: vi.fn(),
  finishPerformance: vi.fn(),
  abortPerformance: vi.fn(),
  getSettings: vi.fn(),
  generateReference: vi.fn(),
  cancelGenerateReference: vi.fn(),
  autoAlignReference: vi.fn(),
  getGuideVocal: vi.fn(() => Promise.resolve(new ArrayBuffer(8))),
  prepareGuideVocal: vi.fn(),
  listKnownSeparationModels: vi.fn(() => Promise.resolve([{ id: "ab12", name: "Separador Exemplo", sizeBytes: 52_428_800 }])),
  videoSrc: () => "asset://v.mp4",
  // TvProvider (SPEC-021): the TV's status stops the voice jobs (QA Q10)
  tvWindowOpen: vi.fn(() => Promise.resolve(true)),
  onTvStatus: vi.fn(),
  onTvClosed: vi.fn(() => Promise.resolve(() => {})),
  onAudioError: vi.fn(() => Promise.resolve(() => {})),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
import { open } from "@tauri-apps/plugin-dialog";
// The WebView decode/upload is covered in songAudio.test.ts; here it just hands out a token.
vi.mock("../songAudio", () => ({
  withSongAudio: vi.fn((_song: unknown, fn: (t: string) => unknown, opts?: { onExtract?: () => void }) => {
    opts?.onExtract?.();
    return fn("tok");
  }),
}));

const song = { id: "s1", title: "Aquarela", available: true } as ipc.Song;
const ref = (over: Partial<ipc.MelodyReference> = {}): ipc.MelodyReference => ({
  id: 9,
  songId: "s1",
  source: "midi",
  status: "experimental",
  revision: 1,
  offsetMs: 0,
  notes: [{ startMs: 1000, durMs: 500, midi: 60, lyric: null }],
  ...over,
});

const renderRef = () =>
  render(
    <NavContext.Provider value={{ route: { name: "reference", songId: "s1" }, navigate, replace, back: vi.fn() }}>
      <ToastProvider>
        <TvProvider>
          <Reference songId="s1" />
        </TvProvider>
      </ToastProvider>
    </NavContext.Provider>,
  );

let tvStatus: (s: ipc.TvStatus) => void = () => {};
beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(ipc.onTvStatus).mockImplementation((cb) => {
    tvStatus = cb;
    return Promise.resolve(() => {});
  });
  vi.mocked(ipc.listSongs).mockResolvedValue([song]);
  vi.mocked(ipc.getSettings).mockResolvedValue({ separationModel: null } as ipc.AppSettings);
  vi.mocked(ipc.cancelGenerateReference).mockResolvedValue();
});

describe("Reference", () => {
  it("imports JSON directly", async () => {
    vi.mocked(ipc.getReference).mockResolvedValue(null);
    vi.mocked(open).mockResolvedValue("C:/r/aquarela.json");
    vi.mocked(ipc.importReference).mockResolvedValue(ref({ source: "json" }));
    renderRef();
    expect(await screen.findByText("Sem referência")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Importar arquivo" }));
    expect(ipc.importReference).toHaveBeenCalledWith("s1", "C:/r/aquarela.json", null);
    expect(await screen.findByText("Referência a conferir")).toBeInTheDocument();
  });

  it("imports an UltraStar .txt: badge, duet notice and the auto-align suggestion until used (SPEC-013)", async () => {
    vi.mocked(ipc.getReference).mockResolvedValue(null);
    vi.mocked(open).mockResolvedValue("C:/r/aquarela.txt");
    vi.mocked(ipc.importReference).mockResolvedValue(
      ref({ id: 30, source: "ultrastar", notice: "Arquivo de dueto: importamos a parte do primeiro cantor." }),
    );
    vi.mocked(ipc.autoAlignReference).mockResolvedValue({ offsetMs: 0, confidence: 0.9 });
    renderRef();
    await userEvent.click(await screen.findByRole("button", { name: "Importar arquivo" }));
    expect(open).toHaveBeenCalledWith(
      expect.objectContaining({ filters: [{ name: "MIDI, JSON ou UltraStar (.txt)", extensions: ["mid", "midi", "json", "txt"] }] }),
    );
    expect(ipc.importReference).toHaveBeenCalledWith("s1", "C:/r/aquarela.txt", null);
    expect(await screen.findByText("UltraStar")).toBeInTheDocument();
    expect(screen.getByText("Arquivo de dueto: importamos a parte do primeiro cantor.")).toBeInTheDocument();
    const hint = screen.getByText(/Arquivos UltraStar costumam seguir o tempo da gravação original/);
    expect(hint.closest('[role="status"]')).not.toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Alinhar automaticamente" }));
    expect(ipc.autoAlignReference).toHaveBeenCalledWith(30, "tok");
    expect(screen.queryByText(/Arquivos UltraStar costumam/)).not.toBeInTheDocument();
  });

  it("asks which MIDI track is the voice when several have notes", async () => {
    vi.mocked(ipc.getReference).mockResolvedValue(null);
    vi.mocked(open).mockResolvedValue("C:/r/song.MID");
    vi.mocked(ipc.listMidiTracks).mockResolvedValue([
      { index: 0, name: "Piano", noteCount: 300 },
      { index: 1, name: "Vocal", noteCount: 120 },
      { index: 2, name: "Tempo", noteCount: 0 },
    ]);
    vi.mocked(ipc.importReference).mockResolvedValue(ref());
    renderRef();
    await userEvent.click(await screen.findByRole("button", { name: "Importar arquivo" }));
    expect(screen.getByRole("dialog", { name: "Qual trilha é a voz?" })).toBeInTheDocument();
    expect(screen.queryByText("Tempo")).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: /Vocal/ }));
    expect(ipc.importReference).toHaveBeenCalledWith("s1", "C:/r/song.MID", 1);
  });

  it("imports a single-track MIDI without asking", async () => {
    vi.mocked(ipc.getReference).mockResolvedValue(null);
    vi.mocked(open).mockResolvedValue("C:/r/solo.mid");
    vi.mocked(ipc.listMidiTracks).mockResolvedValue([{ index: 3, name: null, noteCount: 40 }]);
    vi.mocked(ipc.importReference).mockResolvedValue(ref());
    renderRef();
    await userEvent.click(await screen.findByRole("button", { name: "Importar arquivo" }));
    expect(ipc.importReference).toHaveBeenCalledWith("s1", "C:/r/solo.mid", 3);
  });

  it("shows import errors and keeps the previous state", async () => {
    vi.mocked(ipc.getReference).mockResolvedValue(null);
    vi.mocked(open).mockResolvedValue("C:/r/bad.json");
    vi.mocked(ipc.importReference).mockRejectedValue({ code: "invalid_reference", message: "A referência não tem notas." });
    renderRef();
    await userEvent.click(await screen.findByRole("button", { name: "Importar arquivo" }));
    expect(await screen.findByText("A referência não tem notas.")).toBeInTheDocument();
    expect(screen.getByText("Sem referência")).toBeInTheDocument();
  });

  it("UX-05: 'Validar alinhamento' saves a pending delay and validates in one click; the song is reloaded (T-022-06)", async () => {
    vi.mocked(ipc.getReference).mockResolvedValue(ref());
    vi.mocked(ipc.setReferenceOffset).mockResolvedValue(ref({ offsetMs: 110, revision: 2 }));
    vi.mocked(ipc.setReferenceStatus).mockResolvedValue(ref({ offsetMs: 110, revision: 2, status: "validated" }));
    renderRef();
    const validate = await screen.findByRole("button", { name: "Validar alinhamento" });
    expect(screen.getByText("Referência a conferir")).toBeInTheDocument();
    expect(screen.queryByText(/Revisão/)).toBeNull(); // no use to the person
    await userEvent.click(screen.getByRole("button", { name: "+100 ms" }));
    await userEvent.click(screen.getByRole("button", { name: "+10 ms" }));
    expect(screen.getByRole("slider", { name: "Atraso das notas" })).toHaveAttribute("aria-valuetext", "+110 ms");
    expect(validate).toBeEnabled(); // no "save first" step
    const loads = vi.mocked(ipc.listSongs).mock.calls.length;
    await userEvent.click(validate);
    expect(ipc.setReferenceOffset).toHaveBeenCalledWith(9, 110);
    await vi.waitFor(() => expect(ipc.setReferenceStatus).toHaveBeenCalledWith(9, "validated"));
    expect(await screen.findByText("Referência validada")).toBeInTheDocument();
    expect(await screen.findByText("Atraso salvo e referência validada: as apresentações valem ranking.")).toBeInTheDocument();
    expect(vi.mocked(ipc.listSongs).mock.calls.length).toBeGreaterThan(loads); // new guideOffsetMs for the guide vocal
    expect(screen.getByText(/Marcar inválida: a música volta a não ter nota/)).toBeInTheDocument();
  });

  it("clamps the offset slider to ±10 s", async () => {
    vi.mocked(ipc.getReference).mockResolvedValue(ref({ offsetMs: 9_950 }));
    renderRef();
    const slider = await screen.findByRole("slider", { name: "Atraso das notas" });
    expect(slider).toHaveAttribute("min", "-10000");
    expect(slider).toHaveAttribute("max", "10000");
    await userEvent.click(screen.getByRole("button", { name: "+100 ms" }));
    expect(slider).toHaveAttribute("aria-valuetext", "+10000 ms");
    fireEvent.change(slider, { target: { value: "-200" } });
    expect(slider).toHaveAttribute("aria-valuetext", "-200 ms");
  });
});

describe("Gravar cantando (R8)", () => {
  // jsdom has no media pipeline: emulate play/pause state + events, and the frame callback.
  beforeEach(() => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    vi.mocked(ipc.startPerformance).mockResolvedValue({ competitive: false, reason: null });
    vi.mocked(ipc.syncPerformance).mockResolvedValue();
    vi.mocked(ipc.abortPerformance).mockResolvedValue();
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

  const outcome = (over: Partial<ipc.PerformanceOutcome>): ipc.PerformanceOutcome => ({
    performanceId: null,
    competitive: false,
    result: null,
    exploratory: null,
    personalBest: null,
    songRecord: null,
    ...over,
  });

  async function recordFromScratch() {
    renderRef();
    await userEvent.click(await screen.findByRole("button", { name: "Gravar cantando" }));
    expect(screen.getByText(/o app grava só as notas, nunca a sua voz/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Começar" }));
    expect(ipc.startPerformance).toHaveBeenCalledWith(
      { songId: "s1", roundId: null, participantId: null, referenceCapture: true },
      expect.any(Function),
    );
    expect(await screen.findByText("3")).toBeInTheDocument();
    for (let i = 0; i < 3; i++) await act(() => vi.advanceTimersByTimeAsync(1000));
    const badge = await screen.findByText("Gravando notas");
    expect(badge.closest('[role="status"]')).not.toBeNull(); // announced
    expect(screen.getByLabelText("Vídeo de Aquarela").parentElement).not.toContainElement(badge); // never over the picture
    expect(screen.getByLabelText("Vídeo de Aquarela")).toHaveProperty("paused", false);
  }

  it("records without a reference, then shows the sung notes as experimental with the usual actions", async () => {
    vi.mocked(ipc.getReference).mockResolvedValue(null);
    vi.mocked(ipc.finishPerformance).mockResolvedValue(
      outcome({ capturedReference: ref({ id: 12, source: "manual", notes: [{ startMs: 0, durMs: 400, midi: 62, lyric: null }] }) }),
    );
    await recordFromScratch();
    await userEvent.click(screen.getByRole("button", { name: "Parar" }));
    await vi.waitFor(() => expect(ipc.finishPerformance).toHaveBeenCalled());
    expect(ipc.syncPerformance).toHaveBeenLastCalledWith(expect.any(Number), false, false);
    expect(await screen.findByText("Cantada")).toBeInTheDocument();
    expect(screen.getByText("Referência a conferir")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Validar alinhamento" })).toBeEnabled();
    expect(screen.getByRole("slider", { name: "Atraso das notas" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Gravar de novo" })).toBeInTheDocument();
    expect(ipc.abortPerformance).not.toHaveBeenCalled();
  });

  it("explains why nothing was saved when too few notes came back (video ended)", async () => {
    vi.mocked(ipc.getReference).mockResolvedValue(null);
    vi.mocked(ipc.finishPerformance).mockResolvedValue(
      outcome({ capturedReference: null, reason: "Só 2 notas detectadas. Cante mais perto do microfone." }),
    );
    await recordFromScratch();
    fireEvent.ended(screen.getByLabelText("Vídeo de Aquarela"));
    expect(await screen.findByText("Só 2 notas detectadas. Cante mais perto do microfone.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Gravar de novo" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(screen.getByText("Sem referência")).toBeInTheDocument();
  });

  it("cancel while recording aborts the capture and keeps the current reference", async () => {
    vi.mocked(ipc.getReference).mockResolvedValue(ref({ status: "validated" }));
    renderRef();
    await userEvent.click(await screen.findByRole("button", { name: "Gravar cantando" }));
    expect(screen.getByText(/A referência atual fica no histórico/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Começar" }));
    for (let i = 0; i < 3; i++) await act(() => vi.advanceTimersByTimeAsync(1000));
    await userEvent.click(await screen.findByRole("button", { name: "Cancelar" }));
    await vi.waitFor(() => expect(ipc.abortPerformance).toHaveBeenCalledTimes(1));
    expect(ipc.finishPerformance).not.toHaveBeenCalled();
    expect(screen.getByText("Referência validada")).toBeInTheDocument();
  });
});

describe("Gerar automaticamente (SPEC-012 R2-R4)", () => {
  const withModel = () =>
    vi.mocked(ipc.getSettings).mockResolvedValue({ separationModel: { id: "m", name: "X", acceptedMs: 0 } } as ipc.AppSettings);

  it("UX-06: without a model, says what is missing in place (size, once) and 'Instalar o modelo' opens Ajustes there", async () => {
    vi.mocked(ipc.getReference).mockResolvedValue(null);
    renderRef();
    expect(await screen.findByText("Para gerar, o app precisa de um modelo de separação de voz (50 MB, uma vez só).")).toBeInTheDocument();
    expect(navigate).not.toHaveBeenCalled(); // nothing jumps to another screen
    await userEvent.click(screen.getByRole("button", { name: "Instalar o modelo" }));
    expect(navigate).toHaveBeenCalledWith({ name: "settings", section: "autoReference" });
    expect(ipc.generateReference).not.toHaveBeenCalled();
  });

  it("UX-06: with a reference and no model, 'Gerar automaticamente' opens the same card instead of leaving", async () => {
    vi.mocked(ipc.getReference).mockResolvedValue(ref({ status: "validated" }));
    renderRef();
    await userEvent.click(await screen.findByRole("button", { name: "Gerar automaticamente" }));
    expect(await screen.findByRole("button", { name: "Instalar o modelo" })).toBeInTheDocument();
    expect(navigate).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(screen.queryByRole("button", { name: "Instalar o modelo" })).toBeNull();
  });

  it("UX-04: no reference → three choices, the automatic one first and recommended; no file format jargon", async () => {
    withModel();
    vi.mocked(ipc.getReference).mockResolvedValue(null);
    renderRef();
    await screen.findByText("Sem referência");
    const choices = screen.getAllByRole("listitem");
    expect(choices.map((c) => within(c).getAllByRole("button")[0].textContent)).toEqual(["Gerar automaticamente", "Gravar cantando", "Importar arquivo"]);
    expect(within(choices[0]).getByText("Recomendado")).toBeInTheDocument();
    expect(screen.queryByText(/mon-melody/)).toBeNull();
    // The choices come first in the Tab order: no header "Cantar" before them.
    expect(screen.queryByRole("button", { name: "Cantar" })).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Cantar sem nota (treino)" }));
    expect(navigate).toHaveBeenCalledWith({ name: "player", songId: "s1" });
  });

  it("warns about the current reference, shows progress per stage, then the extracted notes as experimental", async () => {
    withModel();
    vi.mocked(ipc.getReference).mockResolvedValue(ref({ status: "validated" }));
    let progress: (p: ipc.AutoReferenceProgress) => void = () => {};
    let finish: (o: ipc.AutoReferenceOutcome) => void = () => {};
    vi.mocked(ipc.generateReference).mockImplementation((_id, _token, onProgress) => {
      progress = onProgress;
      return new Promise((ok) => (finish = ok));
    });
    renderRef();
    await userEvent.click(await screen.findByRole("button", { name: "Gerar automaticamente" }));
    expect(screen.getByText("A referência atual vai para o histórico; a nova nasce “a conferir”.")).toBeInTheDocument();
    expect(screen.getByText("Fique nesta tela até terminar: se sair, a geração será cancelada.")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Começar" }));
    expect(ipc.generateReference).toHaveBeenCalledWith("s1", "tok", expect.any(Function));
    act(() => progress({ stage: "separating", fraction: 0.4 }));
    expect(screen.getByText("Etapa 2 de 4: Separando a voz (40%)")).toBeInTheDocument();
    expect(screen.getByRole("progressbar", { name: "Separando a voz" })).toHaveAttribute("value", "0.4");
    act(() => progress({ stage: "transcribing", fraction: 1 }));
    expect(screen.getByText("Etapa 3 de 4: Transcrevendo (100%)")).toBeInTheDocument();
    await act(async () =>
      finish({ reference: ref({ id: 20, source: "extracted", status: "experimental" }), reason: null, voiceLevelDb: -8, elapsedMs: 151_000 }),
    );
    expect(await screen.findByText("Extraída")).toBeInTheDocument();
    expect(screen.getByText("Referência a conferir")).toBeInTheDocument();
    expect(screen.getByText(/Referência gerada em 2:31/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Validar alinhamento" })).toBeEnabled();
  });

  it.each([
    [-16.8, true],
    [-8, false],
  ])("voice at %d dB: weak-voice warning shown = %s (SPEC-012 R3, QA M2)", async (voiceLevelDb, warned) => {
    withModel();
    vi.mocked(ipc.getReference).mockResolvedValue(null);
    vi.mocked(ipc.generateReference).mockResolvedValue({
      reference: ref({ id: 21, source: "extracted", voiceLevelDb }),
      reason: null,
      voiceLevelDb,
      elapsedMs: 90_000,
    });
    vi.mocked(open).mockResolvedValue("C:/r/aquarela.json");
    vi.mocked(ipc.importReference).mockResolvedValue(ref({ id: 22, source: "json" }));
    renderRef();
    await userEvent.click(await screen.findByRole("button", { name: "Gerar automaticamente" }));
    await userEvent.click(screen.getByRole("button", { name: "Começar" }));
    expect(await screen.findByText("Extraída")).toBeInTheDocument();
    const warning = screen.queryByText(
      "A voz deste vídeo está fraca: a referência pode ter ficado incompleta. Revise as notas com atenção antes de validar.",
    );
    if (!warned) return expect(warning).not.toBeInTheDocument();
    expect(warning?.closest('[role="status"]')).not.toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Importar outra" })); // another reference replaces it
    expect(await screen.findByText("JSON")).toBeInTheDocument();
    expect(screen.queryByText(/A voz deste vídeo está fraca/)).not.toBeInTheDocument();
  });

  it.each([
    ["experimental", true],
    ["validated", false],
  ] as const)("stored weak-voice reference, %s: warning shown on open = %s", async (status, warned) => {
    vi.mocked(ipc.getReference).mockResolvedValue(ref({ source: "extracted", status, voiceLevelDb: -14 }));
    renderRef();
    expect(await screen.findByText("Extraída")).toBeInTheDocument();
    expect(screen.queryByText(/A voz deste vídeo está fraca/) != null).toBe(warned);
  });

  it("shows the reason when nothing was saved (instrumental video)", async () => {
    withModel();
    vi.mocked(ipc.getReference).mockResolvedValue(null);
    vi.mocked(ipc.generateReference).mockResolvedValue({
      reference: null,
      reason: "Este vídeo não tem a voz da melodia (é só instrumental). Use Gravar cantando ou importe um MIDI.",
      voiceLevelDb: -41,
      elapsedMs: 60_000,
    });
    renderRef();
    await userEvent.click(await screen.findByRole("button", { name: "Gerar automaticamente" }));
    await userEvent.click(screen.getByRole("button", { name: "Começar" }));
    expect(await screen.findByText(/Este vídeo não tem a voz da melodia/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Tentar de novo" })).toBeInTheDocument();
  });

  it("a model file that disappeared points back to Ajustes", async () => {
    withModel();
    vi.mocked(ipc.getReference).mockResolvedValue(null);
    vi.mocked(ipc.generateReference).mockRejectedValue({ code: "model_not_installed", message: "O modelo de separação não está instalado." });
    renderRef();
    await userEvent.click(await screen.findByRole("button", { name: "Gerar automaticamente" }));
    await userEvent.click(screen.getByRole("button", { name: "Começar" }));
    expect(await screen.findByText("O modelo de separação não está instalado.")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Abrir Ajustes" }));
    expect(navigate).toHaveBeenCalledWith({ name: "settings", section: "autoReference" });
  });

  /** Like Rust: the job keeps running after cancel_generate_reference until `end` rejects it with `cancelled`. */
  const cancellableJob = () => {
    let end = () => {};
    vi.mocked(ipc.generateReference).mockImplementation(
      () => new Promise((_ok, fail) => (end = () => fail({ code: "cancelled", message: "Geração cancelada." }))),
    );
    return () => act(async () => end());
  };

  it("cancel stops the Rust job, keeps the current reference and keeps the keyboard on the panel", async () => {
    withModel();
    vi.mocked(ipc.getReference).mockResolvedValue(ref({ status: "validated" }));
    const end = cancellableJob();
    renderRef();
    await userEvent.click(await screen.findByRole("button", { name: "Gerar automaticamente" }));
    await userEvent.click(screen.getByRole("button", { name: "Começar" }));
    const cancel = await screen.findByRole("button", { name: "Cancelar" });
    await vi.waitFor(() => expect(cancel).toHaveFocus()); // "Começar" unmounted: focus must not fall to <body>
    await userEvent.click(cancel);
    expect(ipc.cancelGenerateReference).toHaveBeenCalledTimes(1);
    expect(await screen.findByText("Geração cancelada.")).toBeInTheDocument();
    expect(screen.getByText("Referência validada")).toBeInTheDocument();
    await end();
  });

  it("Q10: the TV starts singing mid-generation: the Rust job is cancelled with the reason, and Começar waits for the TV", async () => {
    withModel();
    vi.mocked(ipc.getReference).mockResolvedValue(null);
    const end = cancellableJob();
    renderRef();
    await vi.waitFor(() => expect(ipc.onTvStatus).toHaveBeenCalled());
    await userEvent.click(await screen.findByRole("button", { name: "Gerar automaticamente" }));
    await userEvent.click(screen.getByRole("button", { name: "Começar" }));
    await screen.findByRole("button", { name: "Cancelar" });
    act(() => tvStatus({ phase: "countdown", songId: "s9", timeMs: 0, durationMs: null, score: null, competitive: true, reason: null, videoVolume: 1, guideVolume: 0 }));
    expect(ipc.cancelGenerateReference).toHaveBeenCalledTimes(1);
    expect(screen.getByText(TV_STOPPED_JOB)).toBeInTheDocument();
    expect(screen.getByText(TV_BUSY)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Tentar de novo" })).toBeDisabled();
    await end();
  });

  it("a new start waits until the cancelled job really ended (never `busy`)", async () => {
    withModel();
    vi.mocked(ipc.getReference).mockResolvedValue(null);
    const end = cancellableJob();
    renderRef();
    await userEvent.click(await screen.findByRole("button", { name: "Gerar automaticamente" }));
    await userEvent.click(screen.getByRole("button", { name: "Começar" }));
    await userEvent.click(await screen.findByRole("button", { name: "Cancelar" }));
    await userEvent.click(screen.getByRole("button", { name: "Gerar automaticamente" }));
    expect(screen.getByRole("button", { name: "Começar" })).toBeDisabled();
    expect(screen.getByText("Encerrando a geração anterior…")).toBeInTheDocument();
    await end();
    await vi.waitFor(() => expect(screen.getByRole("button", { name: "Começar" })).toBeEnabled());
    expect(screen.queryByText("Encerrando a geração anterior…")).not.toBeInTheDocument();
  });
});

describe("Alinhar automaticamente (SPEC-012 R5)", () => {
  it("previews the proposed offset unsaved, then applies it", async () => {
    vi.mocked(ipc.getReference).mockResolvedValue(ref({ offsetMs: 100 }));
    vi.mocked(ipc.autoAlignReference).mockResolvedValue({ offsetMs: 1300, confidence: 0.82 });
    vi.mocked(ipc.setReferenceOffset).mockResolvedValue(ref({ offsetMs: 1300, revision: 2 }));
    renderRef();
    await userEvent.click(await screen.findByRole("button", { name: "Alinhar automaticamente" }));
    expect(ipc.autoAlignReference).toHaveBeenCalledWith(9, "tok");
    expect(await screen.findByText(/confiança 82%/)).toHaveTextContent("Proposta: +1300 ms (confiança 82%)");
    expect(screen.getByRole("slider", { name: "Atraso das notas" })).toHaveAttribute("aria-valuetext", "+1300 ms");
    expect(ipc.setReferenceOffset).not.toHaveBeenCalled();
    expect(screen.queryByText(/Confiança baixa/)).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Aplicar" }));
    expect(ipc.setReferenceOffset).toHaveBeenCalledWith(9, 1300);
    expect(await screen.findByText("Atraso aplicado. Confira e valide de novo.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Aplicar" })).not.toBeInTheDocument();
  });

  it("discard restores the previous offset", async () => {
    vi.mocked(ipc.getReference).mockResolvedValue(ref({ offsetMs: 100 }));
    vi.mocked(ipc.autoAlignReference).mockResolvedValue({ offsetMs: -250, confidence: 0.7 });
    renderRef();
    await userEvent.click(await screen.findByRole("button", { name: "Alinhar automaticamente" }));
    expect(await screen.findByText(/confiança 70%/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Descartar" }));
    expect(screen.getByRole("slider", { name: "Atraso das notas" })).toHaveAttribute("aria-valuetext", "+100 ms");
    expect(ipc.setReferenceOffset).not.toHaveBeenCalled();
  });

  it.each([
    ["a far-off guess", { offsetMs: 4537, confidence: 0.19 }],
    ["the backend's 0 (never 'já confere')", { offsetMs: 0, confidence: 0.1 }],
  ])("low confidence (%s): no preview, no Aplicar, the offset stays; says to adjust by the video", async (_case, proposal) => {
    vi.mocked(ipc.getReference).mockResolvedValue(ref({ offsetMs: 0 }));
    vi.mocked(ipc.autoAlignReference).mockResolvedValue(proposal);
    renderRef();
    await userEvent.click(await screen.findByRole("button", { name: "Alinhar automaticamente" }));
    expect(
      await screen.findByText("Não foi possível alinhar com segurança: o áudio desta música não tem a melodia (instrumental ou karaokê). Ajuste pelo vídeo."),
    ).toBeInTheDocument();
    expect(screen.getByRole("slider", { name: "Atraso das notas" })).toHaveAttribute("aria-valuetext", "0 ms");
    expect(screen.queryByText(/Proposta:/)).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Aplicar" })).not.toBeInTheDocument();
    expect(screen.queryByText(/já confere/)).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Alinhar automaticamente" })).toBeEnabled(); // can try again
    expect(ipc.setReferenceOffset).not.toHaveBeenCalled();
  });

  it("YouTube songs (instrumental file, notes already on the video's time): no auto-align, the manual offset stays", async () => {
    vi.mocked(ipc.listSongs).mockResolvedValue([{ ...song, sourceUrl: "https://www.youtube.com/watch?v=karaokekara" }]);
    vi.mocked(ipc.getReference).mockResolvedValue(ref({ offsetMs: 0 }));
    renderRef();
    expect(await screen.findByRole("slider", { name: "Atraso das notas" })).toBeInTheDocument();
    expect(screen.getByRole("group", { name: "Ajuste fino do atraso" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Alinhar automaticamente" })).not.toBeInTheDocument();
    expect(screen.getByText("Músicas do YouTube já vêm alinhadas ao vídeo. Para um ajuste fino, use o atraso das notas.")).toBeInTheDocument(); // UX-10
  });

  it("says so when the current offset already matches", async () => {
    vi.mocked(ipc.getReference).mockResolvedValue(ref({ offsetMs: 100 }));
    vi.mocked(ipc.autoAlignReference).mockResolvedValue({ offsetMs: 100, confidence: 0.9 });
    renderRef();
    await userEvent.click(await screen.findByRole("button", { name: "Alinhar automaticamente" }));
    expect(await screen.findByText("O alinhamento atual já confere (confiança 90%).")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Aplicar" })).not.toBeInTheDocument();
  });
});

describe("Reference → voz guia (SPEC-020 R6)", () => {
  beforeEach(() => {
    const proto = HTMLMediaElement.prototype as unknown as Record<string, unknown>;
    proto.requestVideoFrameCallback = () => 1;
    proto.cancelVideoFrameCallback = () => {};
    proto.pause = () => {};
    URL.createObjectURL = vi.fn(() => "blob:guide");
    URL.revokeObjectURL = vi.fn();
  });

  it("with a guide vocal: the alignment shows 'Voz guia', local, starting at 50%", async () => {
    vi.mocked(ipc.listSongs).mockResolvedValue([{ ...song, guideOffsetMs: 0 }]);
    vi.mocked(ipc.getReference).mockResolvedValue(ref());
    renderRef();
    const slider = await screen.findByRole("slider", { name: "Voz guia" });
    await vi.waitFor(() => expect(slider).toBeEnabled()); // loaded
    expect(slider).toHaveValue("0.5");
    expect(ipc.getGuideVocal).toHaveBeenCalledWith("s1");
  });

  it("without one: 'Preparar voz guia' instead", async () => {
    vi.mocked(ipc.getReference).mockResolvedValue(ref());
    renderRef();
    expect(await screen.findByRole("button", { name: "Preparar voz guia" })).toBeInTheDocument();
    expect(screen.queryByRole("slider", { name: "Voz guia" })).toBeNull();
    expect(ipc.getGuideVocal).not.toHaveBeenCalled();
  });
});

describe("Apagar notas de um trecho (T-022-30)", () => {
  // Middles on the video (offset 0): 1.25 s, 2.25 s, 3.25 s, 4.25 s.
  const four = [1000, 2000, 3000, 4000].map((startMs, i) => ({ startMs, durMs: 500, midi: 60 + i, lyric: null }));
  const at = (seconds: number) => {
    const v = screen.getByLabelText("Vídeo de Aquarela") as HTMLVideoElement;
    Object.defineProperty(v, "currentTime", { value: seconds, configurable: true, writable: true });
  };
  const markStretch = async (from: number, to: number) => {
    at(from);
    await userEvent.click(screen.getByRole("button", { name: "Marcar início" }));
    at(to);
    await userEvent.click(screen.getByRole("button", { name: "Marcar fim" }));
  };

  it("marks a stretch on the video's clock, says how many notes go, deletes them pending, and undoes", async () => {
    vi.mocked(ipc.getReference).mockResolvedValue(ref({ notes: four }));
    renderRef();
    await screen.findByRole("heading", { name: "Apagar notas de um trecho" });
    expect(screen.getByRole("button", { name: "Apagar notas deste trecho" })).toBeDisabled(); // nothing marked
    await markStretch(1.8, 3.6);
    expect(screen.getByText("Início 0:01 · fim 0:03")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Apagar notas deste trecho" }));
    const dialog = screen.getByRole("dialog", { name: "Apagar 2 notas entre 0:01 e 0:03?" });
    await userEvent.click(within(dialog).getByRole("button", { name: "Apagar" }));
    expect(screen.getByText(/2 notas apagadas, ainda não\s+salvas\. Sobram 2\./)).toBeInTheDocument();
    // Fewer than 3 left: neither save nor validate, and it says why.
    expect(screen.getByText(/precisa de pelo menos 3 notas/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Salvar notas" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Validar alinhamento" })).toBeDisabled();
    await userEvent.click(screen.getByRole("button", { name: "Desfazer" }));
    expect(screen.queryByText(/notas apagadas/)).toBeNull();
    expect(ipc.setReferenceNotes).not.toHaveBeenCalled(); // nothing reached Rust
  });

  it("a stretch with no note says so; saving sends the remaining notes and the delay is untouched", async () => {
    vi.mocked(ipc.getReference).mockResolvedValue(ref({ notes: four, offsetMs: 0 }));
    vi.mocked(ipc.setReferenceNotes).mockImplementation((_id, notes) => Promise.resolve(ref({ notes, revision: 2 })));
    renderRef();
    await screen.findByRole("heading", { name: "Apagar notas de um trecho" });
    await markStretch(1.4, 1.6); // no middle in it
    expect(screen.getByText("Nenhuma nota neste trecho.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Apagar notas deste trecho" })).toBeDisabled();
    await markStretch(1.0, 1.5); // the first note only
    await userEvent.click(screen.getByRole("button", { name: "Apagar notas deste trecho" }));
    await userEvent.click(within(screen.getByRole("dialog", { name: "Apagar 1 nota entre 0:01 e 0:01?" })).getByRole("button", { name: "Apagar" }));
    await userEvent.click(screen.getByRole("button", { name: "Salvar notas" }));
    expect(ipc.setReferenceNotes).toHaveBeenCalledWith(9, four.slice(1));
    expect(ipc.setReferenceOffset).not.toHaveBeenCalled();
    expect(await screen.findByText("Notas salvas. Confira e valide de novo.")).toBeInTheDocument();
    expect(screen.queryByText(/notas apagadas|nota apagada/)).toBeNull();
  });

  it("validating with a pending deletion saves the notes first, then validates", async () => {
    vi.mocked(ipc.getReference).mockResolvedValue(ref({ notes: four }));
    vi.mocked(ipc.setReferenceNotes).mockImplementation((_id, notes) => Promise.resolve(ref({ notes, revision: 2 })));
    vi.mocked(ipc.setReferenceStatus).mockResolvedValue(ref({ notes: four.slice(1), revision: 2, status: "validated" }));
    renderRef();
    await screen.findByRole("heading", { name: "Apagar notas de um trecho" });
    await markStretch(1.0, 1.5);
    await userEvent.click(screen.getByRole("button", { name: "Apagar notas deste trecho" }));
    await userEvent.click(within(screen.getByRole("dialog", { name: /^Apagar 1 nota/ })).getByRole("button", { name: "Apagar" }));
    await userEvent.click(screen.getByRole("button", { name: "Validar alinhamento" }));
    await vi.waitFor(() => expect(ipc.setReferenceStatus).toHaveBeenCalledWith(9, "validated"));
    expect(vi.mocked(ipc.setReferenceNotes).mock.invocationCallOrder[0]).toBeLessThan(vi.mocked(ipc.setReferenceStatus).mock.invocationCallOrder[0]);
    expect(await screen.findByText("Notas salvas e referência validada: as apresentações valem ranking.")).toBeInTheDocument();
  });

  it("validation failing after the notes were saved shows what is in the database (no stale badge, nothing pending)", async () => {
    vi.mocked(ipc.getReference).mockResolvedValueOnce(ref({ notes: four, status: "validated" }));
    vi.mocked(ipc.setReferenceNotes).mockImplementation((_id, notes) => Promise.resolve(ref({ notes, revision: 2, status: "experimental" })));
    vi.mocked(ipc.setReferenceStatus).mockRejectedValue({ code: "io", message: "Não foi possível gravar agora." });
    vi.mocked(ipc.getReference).mockResolvedValue(ref({ notes: four.slice(1), revision: 2, status: "experimental" })); // what Rust kept
    renderRef();
    await screen.findByRole("heading", { name: "Apagar notas de um trecho" });
    expect(screen.getByText("Referência validada")).toBeInTheDocument();
    await markStretch(1.0, 1.5);
    await userEvent.click(screen.getByRole("button", { name: "Apagar notas deste trecho" }));
    await userEvent.click(within(screen.getByRole("dialog", { name: /^Apagar 1 nota/ })).getByRole("button", { name: "Apagar" }));
    await userEvent.click(screen.getByRole("button", { name: "Validar alinhamento" }));
    expect(await screen.findByText("Não foi possível gravar agora.")).toBeInTheDocument();
    expect(await screen.findByText("Referência a conferir")).toBeInTheDocument(); // the database's state, not the old badge
    expect(screen.queryByText(/nota apagada/)).toBeNull(); // the notes are saved: nothing pending
  });
});

