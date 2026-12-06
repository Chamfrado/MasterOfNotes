// T-021-05 (SPEC-021): the TV window and the notebook remote, as two pages of one context (the fake's two windows,
// T-021-04). Invented titles (Law 19).
import { expect, test, type BrowserContext, type Page } from "@playwright/test";
import { expectAccessible } from "./axe";
import { installFakeBackend, installedTools, type FakeOptions } from "./fake-backend";
import { competitiveSettings, fullSpec, nav, song, songs } from "./fixtures";
import { ipcCalls, mockTauri, useSyntheticVideo, withIpc, type MockSpec } from "./tauri-mock";

const tvSpec = (extra: MockSpec = {}) =>
  fullSpec({ get_settings: { ok: competitiveSettings }, open_tv_window: { ok: null }, close_tv_window: { ok: null }, tv_window_open: { ok: false }, ...extra });

/** Notebook + TV with the fake on both (one localStorage db); the TV page is tv.html. */
async function twoWindows(context: BrowserContext, scores: number[], videoMs: number, extra: MockSpec = {}, fake: FakeOptions = {}) {
  const main = await context.newPage();
  const tv = await context.newPage();
  // c3's melody, so the TV draws the note lane (R9).
  const references = [{ id: 7, songId: "c3", source: "midi" as const, status: "validated" as const, revision: 1, offsetMs: 0, notes: [{ startMs: 500, durMs: 400, midi: 60, lyric: null }] }];
  await installFakeBackend(main, scores, { references, ...fake });
  await installFakeBackend(tv, scores, { references, ...fake });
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
  // QA Q4 (Law 16): the live region says song and phase; the running clock is beside it, not inside.
  await expect(bar.getByRole("status")).toHaveText("Na TV: Pôr do Sol em Óculos — Tocando");
  await expect(bar.getByText(/^\d+:\d\d de \d+:\d\d$/)).toBeVisible();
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

  // UX-03: the label says what happens. A11Y-402: by keyboard, the focus stays on the bar when the button goes away…
  await bar.getByRole("button", { name: "Terminar e ver a nota" }).focus();
  await main.keyboard.press("Enter");
  await expect(tv.getByLabel(/^77 pontos/)).toBeVisible({ timeout: 10_000 });
  await expect(bar.getByText(/Resultado/)).toBeVisible();
  await expect(bar.getByRole("button", { name: "Sair" })).toBeFocused();
  await expect(bar).toHaveCount(0, { timeout: 15_000 }); // 10 s of result, then between songs
  await expect(main.locator("main")).toBeFocused(); // …and goes to the page when the bar is gone, never <body>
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

  // UX-03: mid-song, "Sair (sem nota)" pauses and asks, with the safe answer focused.
  await bar.getByRole("button", { name: "Sair (sem nota)" }).click();
  const dialog = main.getByRole("dialog", { name: "Sair sem salvar?" });
  await expect(dialog.getByRole("button", { name: "Continuar cantando" })).toBeFocused();
  await expect(bar.getByRole("button", { name: "Continuar", exact: true })).toBeVisible(); // paused meanwhile
  await expectAccessible(main, "Sair sem salvar? (barra da TV)");
  await dialog.getByRole("button", { name: "Sair sem salvar" }).click();
  await expect(bar).toHaveCount(0);
  await expect(main.locator("main")).toBeFocused(); // A11Y-402
  await expect(tv.getByRole("heading", { name: "Entre músicas" })).toBeAttached();
  expect((await ipcCalls(tv, "abort_performance")).length).toBeGreaterThan(0);
  expect((await ipcCalls(tv, "finish_performance")).length).toBe(0);
  expect(pageErrors()).toEqual([]);
});

test("A11Y-401: com a barra aberta, nenhum foco do Tab fica escondido atrás dela (12 músicas)", async ({ context }) => {
  test.setTimeout(60_000);
  const many = Array.from({ length: 12 }, (_, i) => song(`m${i}`, `Música de Teste ${i + 1}`, null));
  const { main, pageErrors } = await twoWindows(context, [70], 20_000, { list_songs: { ok: [...songs, ...many] } });
  await singOnTv(main, "Pôr do Sol em Óculos");
  const bar = main.getByRole("region", { name: "Controle da TV" });
  await expect(bar.getByRole("button", { name: "Pausar" })).toBeVisible({ timeout: 15_000 });
  await nav(main, "Biblioteca");
  // A11Y-404: one Tab from the top of the screen reaches a skip link to the bar.
  await main.keyboard.press("Tab");
  const skip = main.getByRole("button", { name: "Ir para o controle da TV" });
  await expect(skip).toBeFocused();
  await expect(skip).toBeInViewport();
  await main.keyboard.press("Enter");
  await expect(bar.getByRole("button", { name: "Pausar" })).toBeFocused();
  await main.locator("main").focus();
  const hidden: string[] = [];
  for (let i = 0; i < 120; i++) {
    await main.keyboard.press("Tab");
    const f = await main.evaluate(() => {
      const el = document.activeElement as HTMLElement;
      const barEl = document.querySelector('[aria-label="Controle da TV"]')!;
      const r = el.getBoundingClientRect();
      return { name: el.getAttribute("aria-label") ?? el.textContent?.trim() ?? el.tagName, inBar: barEl.contains(el), bottom: r.bottom, barTop: barEl.getBoundingClientRect().top };
    });
    if (f.inBar) break;
    if (f.bottom > f.barTop + 1) hidden.push(`${f.name} (${Math.round(f.bottom - f.barTop)} px)`);
  }
  expect(hidden).toEqual([]);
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
  // QA Q1: the result already locks the notebook (the TV is about to start the next one by itself)…
  await expect(main.getByRole("button", { name: /Cantar Pôr do Sol em Óculos, Bia/ })).toBeDisabled();
  await expect(tv.getByText("Próximo: Bia — Pôr do Sol em Óculos")).toBeVisible({ timeout: 15_000 });
  await expect(tv.getByText(/Começa em \d+ s/)).toBeVisible();
  // …and so does the countdown, with the bar saying so.
  const bar = main.getByRole("region", { name: "Controle da TV" });
  await expect(bar.getByRole("status")).toHaveText("Na TV: a próxima música da fila vai começar sozinha");
  await expect(bar.getByText(/^Em \d+ s$/)).toBeVisible();
  await expect(main.getByRole("button", { name: /Cantar Pôr do Sol em Óculos, Bia/ })).toBeDisabled();
  await expect.poll(async () => (await ipcCalls(tv, "start_queue_item")).length, { timeout: 15_000 }).toBe(1); // started by the TV
  await expect(tv.getByText("Carregando vídeo…").or(tv.locator("video"))).toBeAttached();
  expect(pageErrors()).toEqual([]);
});

/** live.rs (QA Q1): a run belongs to the window that started it; the other window's start gets this `busy`. */
const OTHER_SCREEN = "A outra tela está usando o microfone.";
const holdRun = (page: Page) =>
  withIpc(page, (ipc) => ipc.startPerformance({ songId: "c3", roundId: null, participantId: null }, () => {}).then(() => null), null);

test("corrida: o notebook tem a execução e o start da TV perde; o notebook mostra o busy do Rust (QA Q1/Q9)", async ({ context }) => {
  test.setTimeout(60_000);
  const { main, tv, pageErrors } = await twoWindows(context, [70], 20_000);
  await holdRun(main); // e.g. a leak test that started a moment before
  await singOnTv(main, "Pôr do Sol em Óculos");
  await expect(main.getByText(OTHER_SCREEN)).toBeVisible({ timeout: 15_000 });
  await expect(tv.getByText(OTHER_SCREEN)).toBeVisible();
  await expect(main.getByRole("region", { name: "Controle da TV" })).toHaveCount(0);
  await expect(main.getByRole("button", { name: "Cantar", exact: true })).toBeEnabled(); // free again
  expect(pageErrors()).toEqual([]);
});

test("corrida: a TV tem a execução antes do status chegar; vazamento, latência e captura cantada mostram o busy (QA Q1)", async ({ context }) => {
  test.setTimeout(60_000);
  const { main, tv, pageErrors } = await twoWindows(context, [70], 20_000);
  await holdRun(tv); // the TV started; its status has not reached the notebook yet
  await useSyntheticVideo(main, 3_000); // the leak test and the capture play the song's video
  await nav(main, "Microfone");
  await main.getByRole("button", { name: /Fazer teste|Testar de novo/ }).click();
  await expect(main.getByText(OTHER_SCREEN)).toHaveCount(1);
  await main.getByRole("button", { name: "Medir latência" }).click();
  await expect(main.getByText(OTHER_SCREEN)).toHaveCount(2);

  await nav(main, "Biblioteca");
  await main.getByRole("button", { name: "Referência de Canção da Manhã" }).click();
  await main.getByRole("button", { name: "Gravar cantando" }).click();
  await main.getByRole("region", { name: "Gravar cantando" }).getByRole("button", { name: "Começar" }).click();
  await expect(main.getByText(OTHER_SCREEN)).toBeVisible();
  await expect(main.getByRole("region", { name: "Gravar cantando" }).getByText("Gravando notas")).toHaveCount(0);
  expect((await ipcCalls(tv, "abort_performance")).length).toBe(0); // the TV's run was never touched
  expect(pageErrors()).toEqual([]);
});

test("Preparar voz guia em andamento para quando a TV começa a cantar (QA Q10)", async ({ context }) => {
  test.setTimeout(60_000);
  const youtube = song("y1", "Ponte de Vidro", null, { referenceStatus: "validated", sourceUrl: "https://www.youtube.com/watch?v=pontedevidro1" });
  const { main, tv, pageErrors } = await twoWindows(context, [70], 20_000, { list_songs: { ok: [...songs, youtube] } }, { tools: installedTools, generateStepMs: 2_000 });
  await nav(main, "Biblioteca");
  await main.getByRole("button", { name: "Detalhes de Ponte de Vidro" }).click();
  const card = main.getByRole("region", { name: "Voz guia" });
  await card.getByRole("button", { name: "Preparar voz guia" }).click();
  await expect(card.getByRole("progressbar", { name: "Preparo da voz guia" })).toBeVisible();
  await main.getByRole("button", { name: "Cantar", exact: true }).click(); // plays on the TV; the song page stays
  await expect(card.getByText("A TV começou a cantar, então o preparo foi cancelado para a música não travar. Tente de novo entre as músicas.")).toBeVisible({ timeout: 15_000 });
  await expect(card.getByRole("progressbar", { name: "Preparo da voz guia" })).toHaveCount(0);
  await expect(card.getByRole("button", { name: "Tentar de novo" })).toBeDisabled();
  await expect(card.getByText("A TV está cantando agora: espere a música acabar ou encerre pela barra da TV.")).toBeVisible();
  expect((await ipcCalls(main, "cancel_generate_reference")).length).toBe(1);
  expect((await ipcCalls(tv, "start_performance")).length).toBe(1);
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
