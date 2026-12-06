// SPEC-021 R9: the reference notes scrolling past a playhead, with the sung pitch as a trail.
// Drawn by requestAnimationFrame from video.currentTime (the music clock); live ticks are read from a ref,
// so they never re-render this component (Law 08).
import { memo, useEffect, useRef, type RefObject } from "react";
import type { AppSettings, FeedbackLabel, LiveFeedback, LiveTick, RefNote } from "../lib/ipc";
import { ROLL_BEFORE_MS, ROLL_PLAYHEAD, rollLayout, rollRange, rollX, rollY } from "../player/roll";

export interface TrailPoint {
  tMs: number;
  midi: number;
  label: FeedbackLabel;
}

/** Keeps the sung pitch of the last ROLL_BEFORE_MS (song time). A seek back drops what is now in the future. */
export function pushTrail(trail: TrailPoint[], f: LiveFeedback | null, nowMs: number): TrailPoint[] {
  const last = trail[trail.length - 1];
  if (f && f.sungMidi != null && f.tMs !== last?.tMs) trail.push({ tMs: f.tMs, midi: f.sungMidi, label: f.label });
  // ponytail: O(n) filter per frame over ≤ ~70 points (33 Hz × 2 s); a ring buffer if the tick rate grows.
  return trail.filter((p) => p.tMs >= nowMs - ROLL_BEFORE_MS && p.tMs <= nowMs + 500);
}

const toneVar: Record<FeedbackLabel, string> = {
  excellent: "--color-success",
  veryGood: "--color-success",
  good: "--color-info",
  needsWork: "--color-warning",
  notDetected: "--color-muted",
};

// memo (QA Q17b): the Stage re-renders at 33 Hz on live ticks; the props are refs and state.
export const NoteLane = memo(function NoteLane({
  video,
  notes,
  offsetMs,
  live,
  overlay,
  className = "",
}: {
  video: RefObject<HTMLVideoElement | null>;
  notes: RefNote[];
  offsetMs: number;
  live: RefObject<LiveTick | null>;
  overlay: AppSettings["feedbackOverlay"];
  className?: string;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const shown = overlay === "full" && notes.length > 0;

  useEffect(() => {
    const c = canvas.current;
    const ctx = c?.getContext("2d");
    if (!shown || !c || !ctx) return; // hidden, or jsdom (no canvas)
    const css = getComputedStyle(document.documentElement);
    const color = (name: string, fallback: string) => css.getPropertyValue(name).trim() || fallback;
    const accent = color("--color-accent", "#ff4f8b");
    const focus = color("--color-focus", "#ffe066");
    const tones = Object.fromEntries(Object.entries(toneVar).map(([k, v]) => [k, color(v, "#ffffff")])) as Record<FeedbackLabel, string>;
    const range = rollRange(notes);
    let trail: TrailPoint[] = [];
    let raf = 0;
    const draw = () => {
      raf = requestAnimationFrame(draw);
      const w = c.clientWidth * devicePixelRatio;
      const h = c.clientHeight * devicePixelRatio;
      if (c.width !== w || c.height !== h) [c.width, c.height] = [w, h];
      ctx.clearRect(0, 0, w, h);
      const now = (video.current?.currentTime ?? 0) * 1000;
      const row = Math.max(2, h / (range.hi - range.lo));
      for (const b of rollLayout(notes, offsetMs, now)) {
        ctx.fillStyle = b.active ? focus : accent;
        ctx.globalAlpha = b.active ? 1 : 0.7;
        ctx.fillRect(b.x * w, b.y * h, Math.max(2, b.w * w), row - 2);
      }
      ctx.globalAlpha = 1;
      trail = pushTrail(trail, live.current?.feedback ?? null, now);
      for (const p of trail) {
        ctx.fillStyle = tones[p.label];
        ctx.beginPath();
        ctx.arc(rollX(p.tMs, now) * w, rollY(p.midi, range) * h + row / 2, Math.max(3, row / 3), 0, 2 * Math.PI);
        ctx.fill();
      }
      ctx.fillStyle = "#ffffff";
      ctx.fillRect(ROLL_PLAYHEAD * w - 1, 0, 2, h);
    };
    raf = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(raf);
  }, [shown, notes, offsetMs, video, live]);

  if (!shown) return null;
  return <canvas ref={canvas} aria-hidden className={`pointer-events-none rounded-lg bg-bg/60 ${className}`} />;
});
