import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import * as ipc from "../lib/ipc";
import type { PerformanceOutcome } from "../lib/ipc";
import { NavContext } from "../nav";
import { Result, trainingAction } from "./Result";

vi.mock("../lib/ipc", () => ({ listSongs: vi.fn(), getSettings: vi.fn() }));

const replace = vi.fn();
const navigate = vi.fn();
const renderResult = (outcome: PerformanceOutcome) =>
  render(
    <NavContext.Provider value={{ route: { name: "home" }, navigate, replace, back: vi.fn() }}>
      <Result songId="s" outcome={outcome} />
    </NavContext.Provider>,
  );

const passed = { deviceId: null, videoVolume: 1, passed: true, atMs: 0 };
const settings = (leakCheck: ipc.LeakCheck | null) => ({ leakCheck, inputDeviceId: null, videoVolume: 0.8 }) as ipc.AppSettings;
const withSong = (referenceStatus: ipc.ReferenceStatus, leakCheck: ipc.LeakCheck | null = passed) => {
  vi.mocked(ipc.listSongs).mockResolvedValue([{ id: "s", referenceStatus } as ipc.Song]);
  vi.mocked(ipc.getSettings).mockResolvedValue(settings(leakCheck));
};
const scored = (over: Partial<PerformanceOutcome>): PerformanceOutcome => ({
  performanceId: 3,
  competitive: false,
  result: { score: 71, pitch: 0.7, rhythm: 0.7, sustain: 0.7, coverage: 0.7, notesTotal: 10, notesHit: 7, algorithmVersion: 3 },
  exploratory: null,
  personalBest: null,
  songRecord: null,
  ...over,
});

beforeEach(() => {
  vi.clearAllMocks();
  withSong("validated");
});

describe("trainingAction (derived from state, not from the reason text)", () => {
  it("points to the fix", () => {
    expect(trainingAction({ id: "s", referenceStatus: "none" }, settings(passed))).toMatchObject({ label: "Preparar referência", to: { name: "reference", songId: "s" } });
    expect(trainingAction({ id: "s", referenceStatus: "experimental" }, settings(passed))).toMatchObject({ label: "Abrir referência" });
    expect(trainingAction({ id: "s", referenceStatus: "validated" }, settings(null))).toMatchObject({ label: "Fazer teste de vazamento", to: { name: "mic" } });
    expect(trainingAction({ id: "s", referenceStatus: "validated" }, settings(passed))).toBeNull(); // seek / dropouts / too short
  });
});

describe("Result", () => {
  it("shows the scored result", () => {
    renderResult({
      performanceId: 1,
      competitive: true,
      result: { score: 82.4, pitch: 0.9, rhythm: 0.8, sustain: 0.7, coverage: 0.6, notesTotal: 50, notesHit: 40, algorithmVersion: 1 },
      exploratory: null,
      personalBest: 82.4,
      songRecord: 95,
    });
    expect(screen.getByLabelText("82,4 pontos")).toBeInTheDocument();
    expect(screen.getByText("Novo recorde pessoal!")).toBeInTheDocument();
    expect(screen.getByText(/40 de 50 notas/)).toBeInTheDocument();
    expect(screen.getByText("Afinação").nextElementSibling).toHaveTextContent("90%"); // 0..1 shown as %
    expect(screen.getByText("Cobertura").nextElementSibling).toHaveTextContent("60%");
    expect(screen.getByText("quanto da melodia você cantou")).toBeInTheDocument(); // UX-14
    expect(screen.getByRole("button", { name: "Cantar de novo" })).toHaveFocus(); // UX-13
    expect(screen.getByRole("button", { name: "Ver ranking" })).toBeInTheDocument();
  });

  it("no reference: reason, import shortcut and exploratory metrics out of the ranking", async () => {
    withSong("none");
    renderResult({
      performanceId: null,
      competitive: false,
      result: null,
      exploratory: { voicedRatio: 0.62, pitchStability: 0.8 },
      reason: "Esta música não tem referência melódica.",
      personalBest: null,
      songRecord: null,
    });
    expect(screen.getByText("Esta música não tem referência melódica.")).toBeInTheDocument();
    expect(await screen.findByRole("button", { name: "Preparar referência" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: /Medidas do treino.*fora do ranking/ })).toBeInTheDocument();
    expect(screen.getByText("62%")).toBeInTheDocument();
    expect(screen.getByText("80%")).toBeInTheDocument();
    expect(screen.queryByText(/pontos/)).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Ver ranking" })).toBeNull(); // UX-13: no score, nothing to rank
  });

  it("practice run: badge, the backend reason and no shortcut when singing again is the fix", async () => {
    renderResult(scored({ reason: "Você pulou trechos da música, então esta apresentação virou treino." }));
    expect(screen.getByText("Treino — fora do ranking")).toBeInTheDocument();
    expect(screen.getByText("Você pulou trechos da música, então esta apresentação virou treino.")).toBeInTheDocument();
    await screen.findByRole("button", { name: "Cantar de novo" });
    await vi.waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());
    expect(screen.queryByRole("button", { name: /Fazer teste|referência/ })).not.toBeInTheDocument();
  });

  it("pending leak test: shortcut to the mic screen", async () => {
    withSong("validated", null);
    renderResult(scored({ reason: "Faça o teste de vazamento do microfone para valer ranking." }));
    await userEvent.click(await screen.findByRole("button", { name: "Fazer teste de vazamento" }));
    expect(navigate).toHaveBeenCalledWith({ name: "mic" });
  });

  it("reference not validated: shortcut to the reference screen", async () => {
    withSong("experimental");
    renderResult(scored({ reason: "A referência ainda não foi validada." }));
    await userEvent.click(await screen.findByRole("button", { name: "Abrir referência" }));
    expect(navigate).toHaveBeenCalledWith({ name: "reference", songId: "s" });
  });

  it("competitive run shows no practice notice", async () => {
    renderResult(scored({ competitive: true, reason: null }));
    expect(screen.queryByText("Treino — fora do ranking")).not.toBeInTheDocument();
  });
});

describe("Result → letra (SPEC-018 R6/R7)", () => {
  // Lei 19: invented lyrics.
  const lyricsResult = (over: Partial<ipc.LyricsResult> = {}): ipc.LyricsResult => ({
    mode: "combined",
    ratio: 0.75,
    wordsTotal: 8,
    wordsHit: 6,
    pitchScore: 80,
    lines: [
      // 2 extra words = half of 5: within the tolerance, nothing said.
      { startMs: 12_000, endMs: 15_000, expected: "Luz de vela no quintal", recognized: "luz de vela no quintal sol mar", wordsTotal: 5, wordsHit: 5, missed: [], extraWords: 2, voiced: true },
      // 4 extras − 1 miss ("lava" for "leva") = 3 > ceil(3/2): one hit cancelled, so the card says why (net number).
      { startMs: 16_000, endMs: 18_000, expected: "Leva a canção", recognized: "lava a canção sol mar céu", wordsTotal: 3, wordsHit: 1, missed: ["leva"], extraWords: 4, voiced: true },
      // QA N2: 1 right and 3 swapped = 3 extras − 3 misses = 0: nothing extra to say.
      { startMs: 19_000, endMs: 22_000, expected: "Sol na janela aberta", recognized: "sal na panela certa", wordsTotal: 4, wordsHit: 1, missed: ["sol", "janela", "aberta"], extraWords: 3, voiced: true },
    ],
    lyricsId: 7,
    lyricsRevision: 2,
    lyricsAlgorithmVersion: 1,
    speechModelId: "fala-base",
    ...over,
  });
  const withLyrics = (l: ipc.LyricsResult, score: number) =>
    scored({ competitive: true, result: { ...scored({}).result!, score, lyrics: l } });

  it("combined: words hit, composition of the final score, expandable lines with the missed and extra words", async () => {
    renderResult(withLyrics(lyricsResult(), 78.5));
    expect(screen.getByLabelText("78,5 pontos")).toBeInTheDocument(); // the FINAL score of the mode
    expect(screen.getByText("Nota combinada: 70% de 80 (afinação) + 30% de 75% (letra) = 78,5.")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Letra: 6 de 8 palavras (75%)" })).toBeInTheDocument();
    const missed = screen.getByText("Faltou: leva");
    expect(missed).not.toBeVisible(); // collapsed
    await userEvent.click(screen.getByText("Ver linha por linha"));
    expect(missed).toBeVisible();
    expect(screen.getByText("Ouvido: “lava a canção sol mar céu”")).toBeInTheDocument();
    // QA v0.3.0 #3 / N2: only the line whose extras net of misses pass the tolerance explains them.
    expect(screen.getAllByText(/^Palavras a mais:/)).toHaveLength(1);
    expect(screen.getByText("Palavras a mais: 3 (tiram pontos)")).toBeVisible();
    expect(screen.getByText("1 de 3")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Ver ranking" }));
    expect(navigate).toHaveBeenCalledWith({ name: "ranking", songId: "s", lyricsMode: "combined" });
  });

  it("gate: says what pitch alone would have been; silent lines are flagged", () => {
    const l = lyricsResult({ mode: "gate", ratio: 0.1, wordsHit: 1, lines: [{ ...lyricsResult().lines[0], recognized: "", wordsHit: 0, missed: ["luz"], extraWords: 6, voiced: false }] });
    renderResult(withLyrics(l, 12));
    expect(screen.getByText("Afinação só vale com a letra certa: 12 pontos. Só pela afinação, seriam 80.")).toBeInTheDocument();
    expect(screen.getByText("Você não estava cantando nesta linha.")).toBeInTheDocument();
    expect(screen.queryByText(/^Palavras a mais:/)).toBeNull(); // re-QA N3-B: leakage on an unvoiced line costs nothing
  });

  it("unvalidated lyrics: training with the lyrics card; the shared reason is said once", async () => {
    const reason = "A letra desta música ainda não foi validada: a apresentação é só treino.";
    renderResult({ ...withLyrics(lyricsResult(), 78.5), competitive: false, reason, lyricsReason: reason });
    expect(await screen.findAllByText(reason)).toHaveLength(1);
    expect(screen.getByText("Treino — fora do ranking")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Letra: 6 de 8 palavras (75%)" })).toBeInTheDocument();
  });

  it("analysis failed: saved as pitch only, with the reason", () => {
    renderResult(scored({ competitive: true, lyricsReason: "Não deu para analisar a letra; valeu só a afinação." }));
    expect(screen.getByRole("note")).toHaveTextContent("Não deu para analisar a letra; valeu só a afinação.");
    expect(screen.queryByRole("heading", { name: /^Letra:/ })).toBeNull();
  });
});
