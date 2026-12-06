// T-021-04: the fake's two windows (SPEC-021). Two pages of one browser context, mocked as "main" and "tv",
// exchange events like the app's windows: emitTo, global emits and the fake's Rust-side emits.
import { expect, test, type Page } from "@playwright/test";
import { fullSpec } from "./fixtures";
import { mockTauri, withIpc } from "./tauri-mock";

type Got = { got?: unknown[] };
const got = (page: Page) => page.evaluate(() => (window as unknown as Got).got ?? []);

test("duas janelas: emitTo('tv') chega à TV, o status volta ao notebook e os eventos do Rust chegam às duas", async ({ context }) => {
  const main = await context.newPage();
  const tv = await context.newPage();
  await mockTauri(main, fullSpec());
  await mockTauri(tv, fullSpec(), { label: "tv" });
  await main.goto("/");
  await tv.goto("/");
  const label = () => (window as unknown as { __TAURI_INTERNALS__: { metadata: { currentWindow: { label: string } } } }).__TAURI_INTERNALS__.metadata.currentWindow.label;
  expect([await main.evaluate(label), await tv.evaluate(label)]).toEqual(["main", "tv"]);

  const record = (page: Page, what: "command" | "status" | "queue") =>
    withIpc(
      page,
      async (ipc, what) => {
        const push = (v: unknown) => ((window as unknown as Got).got ??= []).push(v);
        if (what === "command") await ipc.onTvCommand(push);
        else if (what === "status") await ipc.onTvStatus(push);
        else await ipc.onQueueChanged(() => push("queue"));
        return null;
      },
      what,
    );
  await record(tv, "command");
  await record(main, "status");

  await withIpc(main, (ipc) => ipc.sendTvCommand({ type: "play", songId: "s1" }), null);
  await expect.poll(() => got(tv)).toEqual([{ type: "play", songId: "s1" }]);

  await withIpc(
    tv,
    (ipc) =>
      ipc.sendTvStatus({ phase: "playing", songId: "s1", timeMs: 1000, durationMs: 200_000, score: 50, competitive: true, reason: null, videoVolume: 1, guideVolume: 0 }),
    null,
  );
  await expect.poll(() => got(main)).toMatchObject([{ phase: "playing", timeMs: 1000 }]);

  // A Rust-side app.emit (the fake's queue://changed) reaches the other window too.
  await record(tv, "queue");
  await main.evaluate(() => window.__E2E_EMIT__?.("queue://changed"));
  await expect.poll(() => got(tv)).toContain("queue");
});
