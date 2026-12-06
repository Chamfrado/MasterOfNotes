import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { LyricsLine, lyricsAt } from "./LyricsLine";

const lines = [
  { startMs: 1000, endMs: 3000, text: "primeira linha" },
  { startMs: 3000, endMs: 5000, text: "segunda linha" },
  { startMs: 8000, endMs: 9000, text: "terceira linha" },
];

describe("lyricsAt", () => {
  it("current line is startMs ≤ t < endMs; next is the next to start", () => {
    expect(lyricsAt(lines, 999)).toEqual({ current: -1, next: 0 });
    expect(lyricsAt(lines, 1000)).toEqual({ current: 0, next: 1 });
    expect(lyricsAt(lines, 2999)).toEqual({ current: 0, next: 1 });
    expect(lyricsAt(lines, 3000)).toEqual({ current: 1, next: 2 }); // end is exclusive
    expect(lyricsAt(lines, 6000)).toEqual({ current: -1, next: 2 }); // gap: only the next
    expect(lyricsAt(lines, 9000)).toEqual({ current: -1, next: -1 });
    expect(lyricsAt([], 0)).toEqual({ current: -1, next: -1 });
  });
  it("does not rely on the order of the lines", () => {
    expect(lyricsAt([lines[2], lines[1], lines[0]], 500)).toEqual({ current: -1, next: 2 });
  });
});

describe("LyricsLine", () => {
  beforeEach(() => vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame"] }));
  afterEach(() => vi.useRealTimers());
  const video = { current: { currentTime: 0 } as HTMLVideoElement };

  it("follows the video clock", () => {
    render(<LyricsLine video={video} lines={lines} overlay="full" />);
    expect(screen.getByTestId("lyrics-current")).toHaveTextContent("");
    expect(screen.getByTestId("lyrics-next")).toHaveTextContent("primeira linha");
    video.current.currentTime = 3.2;
    act(() => void vi.advanceTimersByTime(20));
    expect(screen.getByTestId("lyrics-current")).toHaveTextContent("segunda linha");
    expect(screen.getByTestId("lyrics-next")).toHaveTextContent("terceira linha");
  });
  it("shows in compact, hides in hidden and without lyrics", () => {
    const { rerender, container } = render(<LyricsLine video={video} lines={lines} overlay="compact" />);
    expect(screen.getByTestId("lyrics-next")).toBeInTheDocument();
    rerender(<LyricsLine video={video} lines={lines} overlay="hidden" />);
    expect(container).toBeEmptyDOMElement();
    rerender(<LyricsLine video={video} lines={[]} overlay="full" />);
    expect(container).toBeEmptyDOMElement();
  });
});
