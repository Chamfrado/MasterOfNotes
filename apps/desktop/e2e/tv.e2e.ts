// T-021-05 (SPEC-021): the TV window and the notebook remote, as two pages of one context (the fake's two windows,
// T-021-04). Invented titles (Law 19).
import { expect, test, type BrowserContext, type Page } from "@playwright/test";
import { expectAccessible } from "./axe";
import { installFakeBackend } from "./fake-backend";
import { competitiveSettings, fullSpec, nav } from "./fixtures";
import { ipcCalls, mockTauri, useSyntheticVideo, withIpc, type MockSpec } from "./tauri-mock";

const tvSpec = (extra: MockSpec = {}) =>
  fullSpec({ get_settings: { ok: competitiveSettings }, open_tv_window: { ok: null }, close_tv_window: { ok: null }, tv_window_open: { ok: false }, ...extra });

/** Notebook + TV with the fake on both (one localStorage db); the TV page is tv.html. */
async function twoWindows(context: BrowserContext, scores: number[], videoMs: number, extra: MockSpec = {}) {
  const main = await context.newPage();
  const tv = await context.newPage();
  // c3's melody, so the TV draws the note lane (R9).
  const references = [{ id: 7, songId: "c3", source: "midi" as const, status: "validated" as const, revision: 1, offsetMs: 0, notes: [{ startMs: 500, durMs: 400, midi: 60, lyric: null }] }];
  await installFakeBackend(main, scores, { references });
  await installFakeBackend(tv, scores, { references });
  const errors = [await mockTauri(main, tvSpec(extra)), await mockTauri(tv, tvSpec(extra), { label: "tv" })];
  await main.goto("/");
  await nav(main, "Ajustes");
  // As in the app: "Abrir na TV" (open_tv_window), then the TV window loads tv.html.
  await main.getByRole("region", { name: "Tela da TV" }).getByRole("button", { name: "Abrir na TV" }).click();
  await expect(main.getByRole("region", { name: "Tela da TV" }).getByRole("button", { name: "Fechar a tela da TV" })).toBeVisible();
  await tv.goto("/tv.html");
  await useSyntheticVideo(tv, videoMs);
  return { main, tv, pageErrors: () => errors.flatMap((e) => e.pageErrors) };
}

const singOnTv = async (main: Page, title: string) => {
  await nav(main, "Biblioteca");
  await main.getByRole("button", { name: `Detalhes de ${title}` }).click();
  await main.getByRole("button", { name: "Cantar", exact: true }).click();
};

test("fluxo completo: Cantar no notebook toca na TV; pausar, continuar, encerrar; resultado na TV; a barra some depois", async ({ context }) => {
  test.setTimeout(90_000);
  const { main, tv, pageErrors } = await twoWindows(context, [77], 20_000);
  await expect(tv.getByText("Adicione músicas pelo notebook ou pelo celular.")).toBeVisible();
  await expectAccessible(tv, "TV entre músicas");

  await singOnTv(main, "Pôr do Sol em Óculos");
  await expect(main.getByRole("heading", { level: 1, name: "Pôr do Sol em Óculos" })).toBeVisible(); // the notebook stays put
  const bar = main.getByRole("region", { name: "Controle da TV" });
  await expect(bar.getByText(/Na TV: Pôr do Sol em Óculos/)).toBeVisible({ timeout: 15_000 });
  await expect(bar.getByRole("button", { name: "Pausar" })).toBeVisible({ timeout: 15_000 });
  await expect(tv.getByRole("button")).toHaveCount(0); // no controls on the TV
  // R9: the note lane spans the screen (a canvas with only left/right set shrank to height × 2).
  const lane = await tv.locator("canvas").first().boundingBox();
  expect(lane?.width ?? 0).toBeGreaterThan(0.8 * (tv.viewportSize()?.width ?? Infinity));
  expect((await ipcCalls(tv, "start_performance")).length).toBe(1); // the TV owns the run
  expect((await ipcCalls(main, "start_performance")).length).toBe(0);
  await expectAccessible(main, "Barra de controle da TV");

  await bar.getByRole("button", { name: "Pausar" }).click();
  await expect(bar.getByRole("button", { name: "Continuar" })).toBeVisible();
  await expect(bar.getByText(/Pausado/)).toBeVisible();
  await bar.getByRole("button", { name: "Continuar" }).click();
  await expect(bar.getByRole("button", { name: "Pausar" })).toBeVisible();

  await bar.getByRole("button", { name: "Encerrar" }).click();
  await expect(tv.getByLabel(/^77 pontos/)).toBeVisible({ timeout: 10_000 });
  await expect(bar.getByText(/Resultado/)).toBeVisible();
  await expect(bar).toHaveCount(0, { timeout: 15_000 }); // 10 s of result, then between songs
  await expect(tv.getByText("Adicione músicas pelo notebook ou pelo celular.")).toBeVisible();
  expect(pageErrors()).toEqual([]);
});

test("bloqueios: com a TV cantando, o teste de vazamento fica desativado com o motivo; Sair volta ao entre músicas", async ({ context }) => {
  test.setTimeout(60_000);
  const { main, tv, pageErrors } = await twoWindows(context, [70], 20_000);
  await singOnTv(main, "Pôr do Sol em Óculos");
  const bar = main.getByRole("region", { name: "Controle da TV" });
  await expect(bar.getByRole("button", { name: "Pausar" })).toBeVisible({ timeout: 15_000 });
  await nav(main, "Microfone");
  await expect(main.getByText("A TV está cantando agora: espere a música acabar ou encerre pela barra da TV.").first()).toBeVisible();
  await expect(main.getByRole("button", { name: /Fazer teste|Testar de novo/ })).toBeDisabled();

  await bar.getByRole("button", { name: "Sair" }).click();
  await expect(bar).toHaveCount(0);
  await expect(tv.getByRole("heading", { name: "Entre músicas" })).toBeAttached();
  expect((await ipcCalls(tv, "abort_performance")).length).toBeGreaterThan(0);
  expect((await ipcCalls(tv, "finish_performance")).length).toBe(0);
  expect(pageErrors()).toEqual([]);
});

test("TV fechada no meio: o notebook avisa e volta ao normal", async ({ context }) => {
  test.setTimeout(60_000);
  const { main, tv, pageErrors } = await twoWindows(context, [70], 20_000);
  await singOnTv(main, "Pôr do Sol em Óculos");
  const bar = main.getByRole("region", { name: "Controle da TV" });
  await expect(bar.getByRole("button", { name: "Pausar" })).toBeVisible({ timeout: 15_000 });
  await tv.close(); // the window is gone (no more status)…
  await main.evaluate(() => window.__E2E_EMIT__?.("tv://closed")); // …and tv_window.rs says so, after aborting the run
  await expect(main.getByText("A tela da TV foi fechada; a música foi interrompida.")).toBeVisible();
  await expect(bar).toHaveCount(0);
  await expect(main.getByRole("region", { name: "Tela da TV" }).getByRole("button", { name: "Abrir na TV" })).toHaveCount(0); // we're on the song page
  await nav(main, "Ajustes");
  await expect(main.getByRole("region", { name: "Tela da TV" }).getByRole("button", { name: "Abrir na TV" })).toBeVisible();
  expect(pageErrors()).toEqual([]);
});

test("fila: quando o 1º termina, a TV mostra o resultado e o placar, depois o próximo com a contagem, e começa sozinha", async ({ context }) => {
  test.setTimeout(120_000);
  const { main, tv, pageErrors } = await twoWindows(context, [81, 64], 2_500);
  for (const [singer, songId] of [["Ana", "c3"], ["Bia", "c3"]])
    await withIpc(main, (ipc, arg) => ipc.addToQueue(JSON.parse(arg)).then(() => null), JSON.stringify({ singer, songId }));
  await expect(tv.getByText("Próximo: Ana — Pôr do Sol em Óculos")).toBeVisible();
  await nav(main, "Fila");
  await main.getByRole("button", { name: /Cantar Pôr do Sol em Óculos, Ana/ }).click();
  await expect(tv.getByRole("region", { name: "Placar da noite" })).toBeVisible({ timeout: 20_000 }); // the video ends: result + night
  await expect(tv.getByText("Próximo: Bia — Pôr do Sol em Óculos")).toBeVisible({ timeout: 15_000 });
  await expect(tv.getByText(/Começa em \d+ s/)).toBeVisible();
  await expect.poll(async () => (await ipcCalls(tv, "start_queue_item")).length, { timeout: 15_000 }).toBe(1); // started by the TV
  await expect(tv.getByText("Carregando vídeo…").or(tv.locator("video"))).toBeAttached();
  expect(pageErrors()).toEqual([]);
});

test("QR: sem o servidor do celular a TV não mostra; ligado, aparece sem recarregar", async ({ context }) => {
  const { main, tv, pageErrors } = await twoWindows(context, [], 1_000);
  await expect(tv.getByAltText("QR code do acesso pelo celular")).toHaveCount(0);
  await main.evaluate(() => window.__E2E_EMIT__?.("lan://changed", { url: "http://192.168.0.10:7000/?c=1234", qrSvg: "<svg xmlns='http://www.w3.org/2000/svg'/>" }));
  await expect(tv.getByAltText("QR code do acesso pelo celular")).toBeVisible();
  await expect(tv.getByText("http://192.168.0.10:7000/?c=1234")).toBeVisible();
  expect(pageErrors()).toEqual([]);
});

test("um monitor só: Abrir na TV mostra o motivo do Rust", async ({ page }) => {
  await installFakeBackend(page, []);
  const { pageErrors } = await mockTauri(
    page,
    tvSpec({ open_tv_window: { err: { code: "single_monitor", message: "Conecte a TV como tela estendida (Windows + P → Estender)." } } }),
  );
  await page.goto("/");
  await nav(page, "Ajustes");
  const card = page.getByRole("region", { name: "Tela da TV" });
  await card.getByRole("button", { name: "Abrir na TV" }).click();
  await expect(card.getByText("Conecte a TV como tela estendida (Windows + P → Estender).")).toBeVisible();
  await expectAccessible(page, "Ajustes → Tela da TV");
  expect(pageErrors).toEqual([]);
});
