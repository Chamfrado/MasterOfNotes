// SPEC-020 R5: the guide vocal (separated song voice) in a hidden <audio>, slaved to the <video> (the clock).
import { useEffect, useRef, useState, type RefObject } from "react";
import { getGuideVocal, type Song } from "../lib/ipc";
import { SYNC_EVERY_MS, warn } from "./sync";

export const GUIDE_DRIFT_S = 0.05;

/** The parts of an HTMLAudioElement the sync needs (a plain object in tests). */
export interface GuideAudio {
  currentTime: number;
  paused: boolean;
  duration: number;
  playbackRate: number;
  error?: unknown; // MediaError: undecodable file → stay silent instead of retrying every tick
  play(): Promise<void>;
  pause(): void;
}

/**
 * One sync step: the guide's position is the video's minus `offsetMs` (the video time of its first sample).
 * Before that (or past its end) it stays silent; while the video plays it plays at the video's speed (Q6), repositioned
 * when off by > 50 ms. A rejected play() goes to `onPlayError` (the caller stops syncing instead of retrying, Q11).
 */
export function syncGuide(audio: GuideAudio, videoS: number, playing: boolean, offsetMs: number, rate = 1, onPlayError: (e: unknown) => void = warn("guide play")) {
  if (audio.playbackRate !== rate) audio.playbackRate = rate;
  const target = videoS - offsetMs / 1000;
  const inside = target >= 0 && (!Number.isFinite(audio.duration) || target < audio.duration);
  if (!playing || !inside) {
    if (!audio.paused) audio.pause();
    if (!inside && target < 0 && audio.currentTime !== 0) audio.currentTime = 0; // ready for the voice's start
    return;
  }
  if (Math.abs(audio.currentTime - target) > GUIDE_DRIFT_S) audio.currentTime = target;
  if (audio.paused && !audio.error) audio.play().catch(onPlayError);
}

/** Q11: why the guide vocal is off for this song, shown where its slider would be. */
export const GUIDE_FAILED = "A voz guia não pôde tocar neste computador.";

/**
 * Plays the song's guide vocal under `video` at `volume` (0..1). Loaded once per song (Blob URL, revoked on unmount);
 * mirrors play/pause/seek and corrects drift every ~250 ms of video frames. `available` = the song has one and it loaded.
 */
export function useGuideVocal(video: RefObject<HTMLVideoElement | null>, song: Song, volume: number) {
  const audio = useRef<HTMLAudioElement | null>(null);
  const [available, setAvailable] = useState(false);
  const [failed, setFailed] = useState(false);
  const offsetMs = song.guideOffsetMs;
  /** Q11: stop for good (the sync effect ends with `available`): no retry every tick, no slider, no training. */
  const fail = (e: unknown) => {
    warn("guide play")(e);
    audio.current?.pause();
    setAvailable(false);
    setFailed(true);
  };

  useEffect(() => {
    if (offsetMs == null) return;
    let url = "";
    let alive = true;
    setFailed(false);
    getGuideVocal(song.id).then(
      (bytes) => {
        if (!alive) return;
        url = URL.createObjectURL(new Blob([bytes], { type: "audio/mp4" }));
        const a = new Audio(url);
        a.preload = "auto";
        a.onerror = () => audio.current === a && fail(a.error); // not a previous song's late error
        audio.current = a;
        setAvailable(true);
      },
      warn("get_guide_vocal"),
    );
    return () => {
      alive = false;
      audio.current?.pause();
      audio.current = null;
      setAvailable(false);
      if (url) URL.revokeObjectURL(url);
    };
  }, [song.id, offsetMs]);

  useEffect(() => {
    if (audio.current) audio.current.volume = volume;
  }, [volume, available]);

  useEffect(() => {
    const v = video.current;
    const a = audio.current;
    if (!v || !a || offsetMs == null) return;
    const step = () =>
      syncGuide(a, v.currentTime, !v.paused && !v.ended, offsetMs, v.playbackRate, (e: unknown) => {
        // A play() interrupted by pause() (AbortError) is normal; anything else means it can't play here.
        if ((e as { name?: unknown } | null)?.name !== "AbortError") fail(e);
      });
    let handle = 0;
    let last = 0;
    const onFrame: VideoFrameRequestCallback = (now) => {
      if (now - last >= SYNC_EVERY_MS) {
        last = now;
        step();
      }
      handle = v.requestVideoFrameCallback(onFrame);
    };
    handle = v.requestVideoFrameCallback(onFrame);
    const events = ["play", "pause", "seeked", "ended", "ratechange"] as const;
    for (const e of events) v.addEventListener(e, step);
    step();
    return () => {
      v.cancelVideoFrameCallback(handle);
      for (const e of events) v.removeEventListener(e, step);
    };
  }, [video, available, offsetMs]);

  return { available, failed };
}
