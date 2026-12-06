import { describe, expect, it } from "vitest";
import type { RefNote } from "../lib/ipc";
import { deleteStretch, notesInStretch } from "./stretch";

const note = (startMs: number, durMs = 400, midi = 60): RefNote => ({ startMs, durMs, midi, lyric: null });
// Middles (reference time): 1200, 2200, 3200, 4200.
const notes = [note(1000), note(2000), note(3000), note(4000)];

describe("notesInStretch / deleteStretch (T-022-30)", () => {
  it("takes the notes whose middle falls in the stretch, edges included", () => {
    expect([...notesInStretch(notes, 0, { fromMs: 2200, toMs: 3200 })]).toEqual([1, 2]);
    expect([...notesInStretch(notes, 0, { fromMs: 2201, toMs: 3199 })]).toEqual([]); // a note only partly inside stays
  });

  it("compares in video time: a positive offset (notes later on the video) moves the stretch with it", () => {
    // offset +1000: middles on the video are 2200, 3200, 4200, 5200.
    expect([...notesInStretch(notes, 1000, { fromMs: 2000, toMs: 3500 })]).toEqual([0, 1]);
    expect([...notesInStretch(notes, -1000, { fromMs: 0, toMs: 1500 })]).toEqual([0, 1]);
  });

  it("accepts the marks in either order", () => {
    expect([...notesInStretch(notes, 0, { fromMs: 4300, toMs: 3100 })]).toEqual([2, 3]);
  });

  it("deleting returns a new array without them and leaves the original intact (for undo)", () => {
    const left = deleteStretch(notes, 0, { fromMs: 2000, toMs: 3300 });
    expect(left.map((n) => n.startMs)).toEqual([1000, 4000]);
    expect(notes).toHaveLength(4);
  });
});
