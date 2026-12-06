import { describe, expect, it, vi } from "vitest";
import { syncGuide, type GuideAudio } from "./guide";

const audio = (over: Partial<GuideAudio> = {}): GuideAudio => {
  const a: GuideAudio = {
    currentTime: 0,
    paused: true,
    duration: 180,
    playbackRate: 1,
    play: vi.fn(() => {
      a.paused = false;
      return Promise.resolve();
    }),
    pause: vi.fn(() => {
      a.paused = true;
    }),
    ...over,
  };
  return a;
};

describe("syncGuide (SPEC-020 R5)", () => {
  it("drift: an <audio> 120 ms late is repositioned on the next tick; within 50 ms it is left alone", () => {
    const a = audio({ currentTime: 9.88, paused: false });
    syncGuide(a, 10, true, 0);
    expect(a.currentTime).toBe(10);
    a.currentTime = 9.96; // 40 ms late
    syncGuide(a, 10, true, 0);
    expect(a.currentTime).toBe(9.96);
  });

  it("follows the offset: video 12.5 s with the voice starting at 2 s → 10.5 s, playing", () => {
    const a = audio();
    syncGuide(a, 12.5, true, 2000);
    expect(a.currentTime).toBe(10.5);
    expect(a.play).toHaveBeenCalled();
  });

  it("silent before the voice starts (video < guideOffset) and rewound to 0", () => {
    const a = audio({ currentTime: 3, paused: false });
    syncGuide(a, 1, true, 2000);
    expect(a.pause).toHaveBeenCalled();
    expect(a.currentTime).toBe(0);
    expect(a.play).not.toHaveBeenCalled();
  });

  it("mirrors the video's pause, and stays silent past its own end", () => {
    const a = audio({ currentTime: 5, paused: false });
    syncGuide(a, 5, false, 0);
    expect(a.paused).toBe(true);
    syncGuide(a, 200, true, 0); // past duration 180
    expect(a.paused).toBe(true);
    expect(a.play).not.toHaveBeenCalled();
  });

  it("an undecodable file (MediaError) stays silent instead of retrying play every tick", () => {
    const a = audio({ error: { code: 4 } });
    syncGuide(a, 10, true, 0);
    expect(a.play).not.toHaveBeenCalled();
  });

  it("Q6: follows the video's speed (0.5× in the reference adjustment), back to 1× with it", () => {
    const a = audio({ currentTime: 10, paused: false });
    syncGuide(a, 10, true, 0, 0.5);
    expect(a.playbackRate).toBe(0.5);
    syncGuide(a, 10, true, 0, 1);
    expect(a.playbackRate).toBe(1);
  });

  it("Q11: a rejected play() goes to the caller (which stops) instead of the generic retry", async () => {
    const failure = new DOMException("no supported source", "NotSupportedError");
    const a = audio({ play: vi.fn(() => Promise.reject(failure)) });
    const onPlayError = vi.fn();
    syncGuide(a, 10, true, 0, 1, onPlayError);
    await vi.waitFor(() => expect(onPlayError).toHaveBeenCalledWith(failure));
  });
});
