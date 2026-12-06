// SPEC-021 R9: the lyric line being sung and the next one, from the active lyrics (video time).
// Follows video.currentTime by requestAnimationFrame and re-renders only when the line changes (Law 08).
import { memo, useEffect, useState, type RefObject } from "react";
import type { AppSettings, LyricLine } from "../lib/ipc";

/** Index of the line under `tMs` (startMs ≤ t < endMs) and of the next line to start after `tMs`; -1 = none. */
export function lyricsAt(lines: LyricLine[], tMs: number): { current: number; next: number } {
  let current = -1;
  let next = -1;
  lines.forEach((l, i) => {
    if (l.startMs <= tMs && tMs < l.endMs) current = i;
    else if (l.startMs > tMs && (next < 0 || l.startMs < lines[next].startMs)) next = i;
  });
  return { current, next };
}

// memo (QA Q17b): the Stage re-renders at 33 Hz on live ticks; the props are refs and state.
export const LyricsLine = memo(function LyricsLine({
  video,
  lines,
  overlay,
  className = "",
}: {
  video: RefObject<HTMLVideoElement | null>;
  lines: LyricLine[];
  overlay: AppSettings["feedbackOverlay"];
  className?: string;
}) {
  const [current, setCurrent] = useState(-1);
  const [next, setNext] = useState(-1);
  const shown = overlay !== "hidden" && lines.length > 0;

  useEffect(() => {
    if (!shown) return;
    let raf = 0;
    const step = () => {
      const at = lyricsAt(lines, (video.current?.currentTime ?? 0) * 1000);
      setCurrent(at.current); // same value = no re-render
      setNext(at.next);
      raf = requestAnimationFrame(step);
    };
    step();
    return () => cancelAnimationFrame(raf);
  }, [shown, lines, video]);

  if (!shown) return null;
  return (
    <div className={`pointer-events-none flex flex-col items-center gap-1 rounded-lg bg-bg/70 px-6 py-3 text-center backdrop-blur ${className}`}>
      <p className="min-h-[1.25em] text-3xl font-bold" data-testid="lyrics-current">
        {lines[current]?.text ?? ""}
      </p>
      <p className="min-h-[1.25em] text-xl text-muted" data-testid="lyrics-next">
        {lines[next]?.text ?? ""}
      </p>
    </div>
  );
});
