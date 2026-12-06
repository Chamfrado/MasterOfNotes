// T-022-30 (SPEC-022): "Apagar notas de um trecho" in the reference review. A generated reference can pick up an instrument
// with vibrato as false notes; the user marks the stretch on the video's clock and deletes the notes in it.
import type { RefNote } from "../lib/ipc";

/** Fewest notes a reference may keep (the same floor as generation and import). */
export const MIN_REFERENCE_NOTES = 3;

/** A stretch of the video, in video time (ms), in either order. */
export interface Stretch {
  fromMs: number;
  toMs: number;
}

/**
 * The notes whose middle falls in the stretch. Notes are in reference time; on the video a note sits at start + offset,
 * so the stretch is compared in video time (what the user marked while watching).
 */
export function notesInStretch(notes: RefNote[], offsetMs: number, { fromMs, toMs }: Stretch): Set<number> {
  const [lo, hi] = fromMs <= toMs ? [fromMs, toMs] : [toMs, fromMs];
  const hit = new Set<number>();
  notes.forEach((n, i) => {
    const middle = n.startMs + n.durMs / 2 + offsetMs;
    if (middle >= lo && middle <= hi) hit.add(i);
  });
  return hit;
}

/** The notes without the ones in the stretch (a new array: the caller keeps the old one to undo). */
export const deleteStretch = (notes: RefNote[], offsetMs: number, stretch: Stretch): RefNote[] => {
  const hit = notesInStretch(notes, offsetMs, stretch);
  return notes.filter((_, i) => !hit.has(i));
};
