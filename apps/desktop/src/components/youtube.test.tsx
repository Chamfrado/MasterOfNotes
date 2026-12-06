import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { QueueItem, SongJob, YoutubeResult } from "../lib/ipc";
import { ClipChooser, YoutubeFinder, clipQuery, isYoutubeLink, queueItemLabel, wantsClip } from "./youtube";

const result = (over: Partial<YoutubeResult> = {}): YoutubeResult => ({
  videoId: "abcdefghijk",
  url: "https://www.youtube.com/watch?v=abcdefghijk",
  title: "Canção Inventada",
  channel: "Canal Exemplo",
  durationS: 185,
  looksKaraoke: false,
  ...over,
});
const job = (over: Partial<SongJob> = {}): SongJob => ({
  id: 1,
  sourceUrl: "https://www.youtube.com/watch?v=abcdefghijk",
  originalUrl: null,
  title: "Canção",
  status: "ready",
  stage: null,
  fraction: 0,
  songId: "s1",
  message: null,
  ...over,
});
const item = (over: Partial<QueueItem> = {}): QueueItem => ({
  id: 1,
  position: 1,
  singerName: "Ana",
  participantId: null,
  songId: "s1",
  title: "Canção",
  status: "queued",
  job: null,
  playable: true,
  referenceStatus: "validated",
  roundId: null,
  score: null,
  ...over,
});

describe("helpers", () => {
  it("tells a YouTube link from a search", () => {
    for (const s of ["https://youtu.be/abcdefghijk?t=3", "youtube.com/watch?v=abcdefghijk", "https://m.youtube.com/shorts/abcdefghijk", " https://music.youtube.com/watch?v=x "])
      expect(isYoutubeLink(s), s).toBe(true);
    for (const s of ["canção do verão", "https://evil.com/watch?v=abcdefghijk", "youtube"]) expect(isYoutubeLink(s), s).toBe(false);
  });

  it("builds the official-clip query without the karaoke words (SPEC-016 R4)", () => {
    expect(clipQuery("Canção Inventada (Karaokê) - Playback")).toBe("Canção Inventada clipe oficial");
    expect(clipQuery("Rua da Chuva | instrumental sem voz")).toBe("Rua da Chuva clipe oficial");
  });

  it("labels queue items by playing, job, then reference", () => {
    expect(queueItemLabel(item({ status: "playing" })).text).toBe("Cantando agora");
    expect(queueItemLabel(item({ job: job({ status: "downloading" }), playable: false })).text).toBe("Baixando");
    expect(queueItemLabel(item({ job: job({ status: "needsOriginal" }) })).text).toBe("Precisa do clipe oficial");
    expect(queueItemLabel(item({ job: job() })).text).toBe("Pronta");
    expect(queueItemLabel(item({ referenceStatus: "none" })).text).toBe("Pronta, sem nota (treino)");
  });

  it("asks for a clip for karaoke jobs and for a clip that did not match", () => {
    expect(wantsClip(job({ status: "needsOriginal" }))).toBe(true);
    expect(wantsClip(job({ status: "noReference", originalUrl: "https://www.youtube.com/watch?v=zzzzzzzzzzz" }))).toBe(true);
    expect(wantsClip(job({ status: "noReference" }))).toBe(false); // no separation model: retry, not a clip
    expect(wantsClip(job({ status: "failed" }))).toBe(false);
  });
});

describe("YoutubeFinder", () => {
  it("searches text and hands a pasted link over without searching", async () => {
    const search = vi.fn().mockResolvedValue([result({ looksKaraoke: true })]);
    const onPick = vi.fn();
    render(<YoutubeFinder search={search} onPick={onPick} />);
    const box = screen.getByLabelText("Buscar no YouTube ou colar um link");

    await userEvent.type(box, "canção{Enter}");
    expect(search).toHaveBeenCalledWith("canção");
    expect(await screen.findByText(/Canal Exemplo · 3:05 · karaokê/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Escolher: Canção Inventada" }));
    expect(onPick).toHaveBeenLastCalledWith(expect.objectContaining({ videoId: "abcdefghijk", looksKaraoke: true }));

    await userEvent.clear(box);
    await userEvent.type(box, "https://youtu.be/abcdefghijk");
    await userEvent.click(screen.getByRole("button", { name: "Usar link" }));
    expect(onPick).toHaveBeenLastCalledWith({ url: "https://youtu.be/abcdefghijk" });
    expect(search).toHaveBeenCalledTimes(1);
  });

  it("T-022-32: a search keeps the keyboard focus on a desktop; only a touch screen lets go of it (MOB-12)", async () => {
    const search = vi.fn().mockResolvedValue([]);
    const { unmount } = render(<YoutubeFinder search={search} onPick={vi.fn()} />);
    const box = screen.getByLabelText("Buscar no YouTube ou colar um link");
    await userEvent.type(box, "canção{Enter}");
    expect(box).toHaveFocus(); // mouse + keyboard: nothing to close
    unmount();

    vi.stubGlobal("matchMedia", (q: string) => ({ matches: q === "(pointer: coarse)" }));
    render(<YoutubeFinder search={search} onPick={vi.fn()} />);
    const touch = screen.getByLabelText("Buscar no YouTube ou colar um link");
    await userEvent.type(touch, "canção{Enter}");
    expect(touch).not.toHaveFocus(); // the phone's keyboard closes
    vi.unstubAllGlobals();
  });

  it("shows the backend error as an alert", async () => {
    const search = vi.fn().mockRejectedValue({ code: "download_failed", message: "O YouTube mudou. Atualize o yt-dlp em Ajustes." });
    render(<YoutubeFinder search={search} onPick={vi.fn()} />);
    await userEvent.type(screen.getByLabelText("Buscar no YouTube ou colar um link"), "x{Enter}");
    expect(await screen.findByRole("alert")).toHaveTextContent("Atualize o yt-dlp");
  });
});

describe("ClipChooser", () => {
  it("MOB-05: it replaces the tapped list, so it takes the focus to its explanation (the user was nowhere)", () => {
    render(<ClipChooser karaokeTitle="Rua da Chuva Karaokê" search={vi.fn(() => Promise.resolve([]))} onChoose={vi.fn()} />);
    expect(screen.getByText(/parece ser um karaokê/)).toHaveFocus();
  });

  it("starts with the suggestion and can be skipped", async () => {
    const search = vi.fn();
    const suggest = vi.fn().mockResolvedValue([result({ title: "Canção Inventada (Clipe Oficial)", url: "https://www.youtube.com/watch?v=clipclipcli" })]);
    const onChoose = vi.fn();
    const onSkip = vi.fn();
    render(<ClipChooser karaokeTitle="Canção Inventada Karaokê" search={search} suggest={suggest} onChoose={onChoose} onSkip={onSkip} />);
    expect(screen.getByLabelText("Buscar o clipe oficial ou colar o link")).toHaveValue("Canção Inventada clipe oficial");
    await userEvent.click(await screen.findByRole("button", { name: "Usar este clipe: Canção Inventada (Clipe Oficial)" }));
    expect(onChoose).toHaveBeenCalledWith("https://www.youtube.com/watch?v=clipclipcli");
    expect(search).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole("button", { name: "Pular" }));
    expect(onSkip).toHaveBeenCalled();
  });
});
