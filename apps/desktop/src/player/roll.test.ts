import { describe, expect, it } from "vitest";
import { rollLayout, rollRange, rollX, rollY } from "./roll";

describe("rollLayout", () => {
  const notes = [
    { startMs: 1000, durMs: 500, midi: 60, lyric: null },
    { startMs: 3000, durMs: 1000, midi: 64, lyric: null },
    { startMs: 20_000, durMs: 100, midi: 62, lyric: null },
  ];
  it("keeps only notes in the window and marks the active one", () => {
    const boxes = rollLayout(notes, 0, 1200); // window 0..5200 ms (span 6000)
    expect(boxes).toHaveLength(2);
    expect(boxes[0]).toMatchObject({ active: true });
    expect(boxes[0].x).toBeCloseTo((1000 - -800) / 6000);
    expect(boxes[0].w).toBeCloseTo(500 / 6000);
    expect(boxes[1].active).toBe(false);
    expect(boxes[1].y).toBeLessThan(boxes[0].y); // higher pitch drawn higher
  });
  it("positive offset delays notes", () => {
    const [b] = rollLayout(notes, 500, 1200);
    expect(b.active).toBe(false); // now starts at 1500
    expect(b.x).toBeCloseTo((1500 - -800) / 6000);
  });
  it("handles no notes", () => {
    expect(rollLayout([], 0, 0)).toEqual([]);
  });
});

describe("roll helpers", () => {
  const notes = [
    { startMs: 0, durMs: 100, midi: 60, lyric: null },
    { startMs: 200, durMs: 100, midi: 64, lyric: null },
  ];
  it("ranges the whole song with 2 semitones of margin", () => {
    expect(rollRange(notes)).toEqual({ lo: 58, hi: 66 });
  });
  it("places a sung pitch on the note rows and clamps it to the lane", () => {
    const range = rollRange(notes);
    expect(rollY(64, range)).toBeCloseTo(rollLayout(notes, 0, 200)[1].y);
    expect(rollY(84, range)).toBe(0);
    expect(rollY(36, range)).toBeCloseTo(1 - 1 / 8);
  });
  it("maps song time to x with the playhead at now", () => {
    expect(rollX(5000, 5000)).toBeCloseTo(2000 / 6000);
    expect(rollX(3000, 5000)).toBe(0);
    expect(rollX(9000, 5000)).toBe(1);
  });
});
