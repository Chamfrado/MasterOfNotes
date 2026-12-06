import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { LiveFeedback } from "../lib/ipc";
import { NoteLane, pushTrail, type TrailPoint } from "./NoteLane";

const fb = (tMs: number, sungMidi: number | null): LiveFeedback => ({
  tMs,
  targetMidi: 60,
  sungMidi,
  centsError: sungMidi == null ? null : 0,
  label: sungMidi == null ? "notDetected" : "excellent",
  runningScore: 0,
});

describe("pushTrail", () => {
  it("adds each new sung tick once and keeps the last 2 s", () => {
    let t: TrailPoint[] = [];
    t = pushTrail(t, fb(1000, 60), 1000);
    t = pushTrail(t, fb(1000, 60), 1016); // same tick, next frame
    t = pushTrail(t, fb(1030, null), 1030); // not detected: nothing to draw
    t = pushTrail(t, null, 1040);
    expect(t).toEqual([{ tMs: 1000, midi: 60, label: "excellent" }]);
    expect(pushTrail(t, fb(3100, 61), 3100).map((p) => p.tMs)).toEqual([3100]);
  });
  it("drops points ahead of the playhead after a seek back", () => {
    expect(pushTrail([{ tMs: 9000, midi: 60, label: "good" }], null, 2000)).toEqual([]);
  });
});

describe("NoteLane", () => {
  const props = {
    video: { current: null },
    live: { current: null },
    notes: [{ startMs: 0, durMs: 500, midi: 60, lyric: null }],
    offsetMs: 0,
  };
  it("draws only in the full overlay and with notes", () => {
    const { container, rerender } = render(<NoteLane {...props} overlay="full" />);
    expect(container.querySelector("canvas")).toHaveAttribute("aria-hidden");
    rerender(<NoteLane {...props} overlay="compact" />);
    expect(container).toBeEmptyDOMElement();
    rerender(<NoteLane {...props} notes={[]} overlay="full" />);
    expect(container).toBeEmptyDOMElement();
  });
});
