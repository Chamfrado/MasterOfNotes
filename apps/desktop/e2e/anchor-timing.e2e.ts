// T-022-11 (Agent 4): browser half of the sync anchor error, measured in Chromium (the WebView2 engine).
// Measurement only, skipped unless MEASURE_ANCHOR=1:
//   MEASURE_ANCHOR=1 E2E_PORT=1445 pnpm --filter desktop exec playwright test anchor-timing --project chromium
// The page records its own 8 s video (canvas at 60 fps + a 440 Hz tone, so the media clock follows the
// audio like a real song), then plays it TRIALS times from a paused position and records:
//   - at the `play` event: performance.now() and video.currentTime (what Player.tsx anchors on today);
//   - every requestVideoFrameCallback for 2.5 s: now, mediaTime, expectedDisplayTime, currentTime.
// Truth per trial: c = median(expectedDisplayTime − mediaTime·1000) after the first 500 ms, i.e. the
// performance.now() instant at which media time 0 is on screen. Errors are in video ms (+ = the sample
// claims the video is further ahead than it is).
import { test } from "@playwright/test";

declare const process: { env: Record<string, string | undefined> };

test.skip(!process.env.MEASURE_ANCHOR, "measurement: set MEASURE_ANCHOR=1");
test.use({ launchOptions: { args: ["--autoplay-policy=no-user-gesture-required"] } });

const TRIALS = 40;

test("âncora: erro do lado do navegador (play, rVFC, currentTime)", async ({ page }) => {
  test.setTimeout(300_000);
  await page.goto("/");
  await page.setContent("<!doctype html><html><body></body></html>"); // same origin, without the app
  const out = await page.evaluate(async (trials) => {
    // 1) Record a small A/V clip in the page.
    const canvas = document.createElement("canvas");
    [canvas.width, canvas.height] = [320, 180];
    const g = canvas.getContext("2d");
    const ac = new AudioContext();
    const osc = ac.createOscillator();
    const dest = ac.createMediaStreamDestination();
    osc.frequency.value = 440;
    osc.connect(dest);
    osc.start();
    const stream = new MediaStream([...canvas.captureStream(60).getVideoTracks(), ...dest.stream.getAudioTracks()]);
    const rec = new MediaRecorder(stream, { mimeType: "video/webm;codecs=vp8,opus" });
    const chunks: Blob[] = [];
    rec.ondataavailable = (e) => chunks.push(e.data);
    let frame = 0;
    const draw = () => {
      g!.fillStyle = `hsl(${(frame++ * 7) % 360} 80% 50%)`;
      g!.fillRect(0, 0, 320, 180);
      if (rec.state === "recording") requestAnimationFrame(draw);
    };
    rec.start();
    draw();
    await new Promise((r) => setTimeout(r, 8000));
    rec.stop();
    await new Promise((r) => (rec.onstop = r));
    osc.stop();
    const v = document.createElement("video");
    v.src = URL.createObjectURL(new Blob(chunks, { type: "video/webm" }));
    v.muted = false;
    v.volume = 0.01;
    document.body.append(v);
    await new Promise((r) => (v.onloadeddata = r));

    const median = (xs: number[]) => {
      const s = [...xs].sort((a, b) => a - b);
      return s.length ? s[Math.floor(s.length / 2)] : NaN;
    };
    const rows: { play: number; firstRvfc: number; rvfcDelay: number[]; currentVsMedia: number[]; c: number; startMs: number }[] = [];
    for (let k = 0; k < trials; k++) {
      v.pause();
      v.currentTime = 1 + (k % 4); // a paused position, like a countdown before the song
      await new Promise((r) => (v.onseeked = r));
      await new Promise((r) => setTimeout(r, 150));
      const samples: { now: number; media: number; expected: number; current: number }[] = [];
      let atPlay = { t: 0, ct: 0 };
      v.onplay = () => (atPlay = { t: performance.now(), ct: v.currentTime });
      const done = new Promise<void>((resolve) => {
        const cb: VideoFrameRequestCallback = (now, meta) => {
          samples.push({ now, media: meta.mediaTime, expected: meta.expectedDisplayTime, current: v.currentTime });
          if (now - atPlay.t < 2500) v.requestVideoFrameCallback(cb);
          else resolve();
        };
        v.requestVideoFrameCallback(cb);
      });
      await v.play();
      await done;
      const settled = samples.filter((s) => s.now - atPlay.t > 500);
      const c = median(settled.map((s) => s.expected - s.media * 1000));
      const err = (t: number, mediaS: number) => mediaS * 1000 - (t - c); // + = claims ahead
      rows.push({
        play: err(atPlay.t, atPlay.ct),
        firstRvfc: err(samples[0].now, samples[0].media),
        rvfcDelay: settled.map((s) => err(s.now, s.media)),
        currentVsMedia: settled.map((s) => (s.current - s.media) * 1000),
        c,
        startMs: samples[0].expected - atPlay.t,
      });
    }
    return rows;
  }, TRIALS);

  const pct = (xs: number[], p: number) => {
    const s = [...xs].sort((a, b) => a - b);
    return s[Math.min(s.length - 1, Math.floor(p * s.length))];
  };
  const line = (name: string, xs: number[]) =>
    console.log(
      `| ${name} | ${xs.length} | ${pct(xs, 0.05).toFixed(1)} | ${pct(xs, 0.5).toFixed(1)} | ${pct(xs, 0.95).toFixed(1)} | ${(Math.max(...xs) - Math.min(...xs)).toFixed(1)} |`,
    );
  console.log("| Amostra | n | p5 | p50 | p95 | faixa |\n|---|---|---|---|---|---|");
  line("play: currentTime no evento (âncora atual)", out.map((r) => r.play));
  line("1º rVFC: mediaTime no callback", out.map((r) => r.firstRvfc));
  line("rVFC estável: mediaTime no callback", out.flatMap((r) => r.rvfcDelay));
  line("currentTime − mediaTime no rVFC", out.flatMap((r) => r.currentVsMedia));
  line("play → 1º quadro exibido (ms)", out.map((r) => r.startMs));
  console.log(`JSON ${JSON.stringify(out.map((r) => ({ play: r.play, first: r.firstRvfc, start: r.startMs })))}`);
});
