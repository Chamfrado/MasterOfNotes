// Piano-roll geometry shared by the reference alignment (Reference.tsx) and the note lane (NoteLane.tsx).
import type { RefNote } from "../lib/ipc";

export const ROLL_BEFORE_MS = 2_000;
export const ROLL_AFTER_MS = 4_000;
const ROLL_SPAN_MS = ROLL_BEFORE_MS + ROLL_AFTER_MS;
/** Playhead position, 0..1 from the left. */
export const ROLL_PLAYHEAD = ROLL_BEFORE_MS / ROLL_SPAN_MS;

export interface RollBox {
  x: number; // 0..1, left edge
  w: number; // 0..1
  y: number; // 0..1, top edge (high notes on top)
  h: number;
  active: boolean; // under the playhead
}

/** Pitch rows of the whole song (2 semitones of margin), so the lane does not jump as notes scroll. */
export function rollRange(notes: RefNote[]): { lo: number; hi: number } {
  let lo = Infinity;
  let hi = -Infinity;
  for (const n of notes) {
    lo = Math.min(lo, n.midi);
    hi = Math.max(hi, n.midi);
  }
  return { lo: lo - 2, hi: hi + 2 };
}

/** Top edge (0..1) of the row of `midi`, clamped to the lane (a sung note an octave off stays on the edge). */
export const rollY = (midi: number, { lo, hi }: { lo: number; hi: number }) =>
  Math.min(1 - 1 / (hi - lo), Math.max(0, (hi - midi - 0.5) / (hi - lo)));

/** Song time (ms) → x (0..1) in the window [now - before, now + after]. */
export const rollX = (tMs: number, nowMs: number) => (tMs - nowMs + ROLL_BEFORE_MS) / ROLL_SPAN_MS;

/** Piano-roll geometry for the window [now - before, now + after]; positive offset delays notes (start + offset). */
export function rollLayout(notes: RefNote[], offsetMs: number, nowMs: number): RollBox[] {
  if (notes.length === 0) return [];
  const range = rollRange(notes);
  const rows = range.hi - range.lo;
  const out: RollBox[] = [];
  for (const n of notes) {
    const start = n.startMs + offsetMs;
    const end = start + n.durMs;
    const x = rollX(start, nowMs);
    if (x + n.durMs / ROLL_SPAN_MS < 0 || x > 1) continue;
    out.push({
      x,
      w: n.durMs / ROLL_SPAN_MS,
      y: (range.hi - n.midi - 0.5) / rows,
      h: 1 / rows,
      active: start <= nowMs && nowMs < end,
    });
  }
  return out;
}
