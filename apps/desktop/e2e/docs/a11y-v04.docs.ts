// T-022-07: accessibility audit of the v0.4.0 screens (TV window, notebook remote bar, guide vocal cards), with and
// without "Texto grande". Measures and logs; it never fails on a finding (the findings live in docs/testing/a11y-v0.4.md).
// Run: pnpm --filter desktop exec playwright test -c e2e/docs/playwright.docs.config.ts a11y-v04 --reporter=list
// Invented titles (Law 19). IPC is answered by the test-only mock and fake (read-only imports).
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Locator, type Page } from "@playwright/test";
import type { Song, TvStatus } from "../../src/lib/ipc";
import { installFakeBackend, installedTools } from "../fake-backend";
import { competitiveSettings, fullSpec, nav, song } from "../fixtures";
import { mockTauri, useSyntheticVideo } from "../tauri-mock";

const TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"];
const log = (tag: string, msg: string) => console.log(`[${tag}] ${msg}`);

async function axe(page: Page, name: string) {
  await page.waitForFunction(() =>
    document.getAnimations().every((a) => a.playState !== "running" || a.effect?.getComputedTiming().iterations === Infinity),
  );
  const { violations } = await new AxeBuilder({ page }).withTags(TAGS).analyze();
  log("axe", `${name}: ${violations.length === 0 ? "0 violações" : ""}`);
  for (const v of violations) log("axe", `${name}: ${v.impact} ${v.id} (${v.nodes.length}×) ${v.help} — ${v.nodes.map((n) => n.target.join(" ")).join(" | ")}`);
}

/** Element under keyboard focus, described. */
const focused = (page: Page) =>
  page.evaluate(() => {
    const e = document.activeElement as HTMLElement | null;
    if (!e || e === document.body) return "BODY";
    const name = e.getAttribute("aria-label") ?? (e.closest("label")?.textContent || e.textContent || "").trim().replace(/\s+/g, " ").slice(0, 40);
    return `${e.tagName.toLowerCase()}${e.getAttribute("role") ? `[${e.getAttribute("role")}]` : ""}:${name}`;
  });

/** Smallest rendered text and interactive targets under 48 px inside `root`. */
const measure = (root: Locator) =>
  root.evaluate((el) => {
    let minFont = Infinity;
    const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
    for (let n = walker.nextNode(); n; n = walker.nextNode()) {
      const p = n.parentElement;
      if (!p || !n.textContent?.trim() || p.closest(".sr-only")) continue;
      minFont = Math.min(minFont, parseFloat(getComputedStyle(p).fontSize));
    }
    const small = [...el.querySelectorAll<HTMLElement>("button, input, a, select")]
      .map((t) => ({ t, r: t.getBoundingClientRect() }))
      .filter(({ r }) => r.width > 0 && (r.height < 47.5 || r.width < 47.5))
      .map(({ t, r }) => `${t.tagName.toLowerCase()}:${(t.getAttribute("aria-label") ?? t.textContent ?? "").trim().slice(0, 20)} ${Math.round(r.width)}×${Math.round(r.height)}`);
    return { minFont, small, height: el.getBoundingClientRect().height };
  });

// ---------- notebook: the remote bar driven by tv://status ----------

const library: Song[] = Array.from({ length: 12 }, (_, i) =>
  song(`s${i}`, `Canção Inventada ${i + 1}`, "Banda Aurora", { referenceStatus: "validated", guideOffsetMs: i === 0 ? 0 : null }),
);
const base: TvStatus = { phase: "playing", songId: "s0", timeMs: 42_000, durationMs: 200_000, score: 81.5, competitive: true, reason: null, videoVolume: 0.8, guideVolume: 0 };
const PHASES: [string, Partial<TvStatus>][] = [
  ["contagem da fila", { phase: "between", songId: null, score: null, countdownS: 7 }],
  ["começando", { phase: "countdown", score: null }],
  ["tocando", {}],
  ["pausado, treino", { phase: "paused", competitive: false, guideVolume: 0.5, reason: "Voz guia ligada: esta vez é treino." }],
  ["analisando a letra", { phase: "analyzing" }],
  ["resultado", { phase: "result" }],
];

async function notebook(page: Page, tvMode: boolean) {
  await installFakeBackend(page, []);
  await mockTauri(page, fullSpec({ list_songs: { ok: library }, get_settings: { ok: { ...competitiveSettings, tvMode } }, tv_window_open: { ok: true } }));
  await page.goto("/");
  await nav(page, "Biblioteca");
  await expect(page.getByRole("heading", { level: 1, name: "Biblioteca" })).toBeVisible();
}
const status = (page: Page, s: Partial<TvStatus>) =>
  page.evaluate((s) => (window as unknown as { __E2E_EMIT__: (e: string, p: unknown) => void }).__E2E_EMIT__("tv://status", s), { ...base, ...s });

for (const tvMode of [false, true]) {
  const label = tvMode ? "Texto grande" : "texto normal";
  test(`barra remota em cada fase (${label})`, async ({ page }) => {
    await notebook(page, tvMode);
    const bar = page.getByRole("region", { name: "Controle da TV" });
    for (const [name, s] of PHASES) {
      await status(page, s);
      await expect(bar).toBeVisible();
      await axe(page, `Barra: ${name} (${label})`);
      const m = await measure(bar);
      log("medida", `Barra: ${name} (${label}): altura ${Math.round(m.height)} px, menor texto ${m.minFont} px, alvos < 48 px: ${m.small.join(", ") || "nenhum"}`);
      log("live", `Barra: ${name}: status = "${(await bar.getByRole("status").innerText()).replace(/\n/g, " / ")}"`);
    }
    // Is the end of the page reachable above the fixed bar? (main has pb-40)
    await status(page, PHASES[2][1]);
    const cover = await page.evaluate(() => {
      window.scrollTo(0, document.body.scrollHeight);
      const items = [...document.querySelectorAll("main li")];
      const last = items[items.length - 1]?.getBoundingClientRect();
      const barTop = document.querySelector('section[aria-label="Controle da TV"]')?.getBoundingClientRect().top ?? 0;
      return { lastBottom: Math.round(last?.bottom ?? 0), barTop: Math.round(barTop), pad: getComputedStyle(document.querySelector("main")!).paddingBottom };
    });
    log("medida", `Fim da página (${label}): último item termina em ${cover.lastBottom}, barra começa em ${cover.barTop}, padding-bottom do main ${cover.pad}`);
    await page.screenshot({ path: `test-results/a11y/barra-${tvMode ? "grande" : "normal"}.png` });
  });
}

test("barra remota: teclado (quantos Tabs até Pausar; para onde vai o foco quando a fase muda)", async ({ page }) => {
  await notebook(page, false);
  await status(page, {});
  const bar = page.getByRole("region", { name: "Controle da TV" });
  await expect(bar.getByRole("button", { name: "Pausar" })).toBeVisible();
  await page.locator("main").focus();
  let tabs = 0;
  const hidden: string[] = []; // WCAG 2.4.11: the focused element (outside the bar) under the fixed bar
  while (tabs < 80 && !(await focused(page)).startsWith("button:Pausar")) {
    await page.keyboard.press("Tab");
    tabs++;
    const under = await page.evaluate(() => {
      const e = document.activeElement as HTMLElement | null;
      const bar = document.querySelector('section[aria-label="Controle da TV"]');
      if (!e || !bar || bar.contains(e)) return null;
      const r = e.getBoundingClientRect();
      const top = bar.getBoundingClientRect().top;
      return r.bottom > top ? `${(e.getAttribute("aria-label") ?? e.textContent ?? "").trim().slice(0, 30)} (${Math.round(Math.min(r.bottom, innerHeight) - Math.max(r.top, top))} de ${Math.round(r.height)} px cobertos)` : null;
    });
    if (under) hidden.push(under);
  }
  log("teclado", `Biblioteca com 12 músicas: ${tabs} Tabs do topo da tela até "Pausar" da barra`);
  log("teclado", `Foco encoberto pela barra (2.4.11): ${hidden.length} de ${tabs} paradas${hidden.length ? ` — ${hidden.slice(0, 6).join("; ")}` : ""}`);
  // The suggested fix (A11Y-401), injected only here: scroll-padding-bottom = the bar's height.
  const barH = await bar.evaluate((b) => Math.ceil(b.getBoundingClientRect().height));
  await page.addStyleTag({ content: `html { scroll-padding-bottom: ${barH}px }` });
  await page.locator("main").focus();
  const stillHidden: string[] = [];
  for (let i = 0; i < tabs; i++) {
    await page.keyboard.press("Tab");
    const under = await page.evaluate(() => {
      const e = document.activeElement as HTMLElement | null;
      const b = document.querySelector('section[aria-label="Controle da TV"]');
      if (!e || !b || b.contains(e)) return null;
      const r = e.getBoundingClientRect();
      const top = b.getBoundingClientRect().top;
      return r.bottom > top ? `${(e.getAttribute("aria-label") ?? e.textContent ?? "").trim().slice(0, 30)} (${Math.round(r.bottom - top)} de ${Math.round(r.height)} px)` : null;
    });
    if (under) stillHidden.push(under);
  }
  log("teclado", `Com scroll-padding-bottom: ${barH}px (sugestão do A11Y-401): ${stillHidden.length} de ${tabs} paradas encobertas ${stillHidden.join("; ")}`);
  await page.reload();
  await nav(page, "Biblioteca");
  await status(page, {});
  await bar.getByRole("button", { name: "Pausar" }).focus();
  const order: string[] = [];
  for (let i = 0; i < 8; i++) {
    order.push(await focused(page));
    await page.keyboard.press("Tab");
  }
  log("teclado", `Ordem dentro da barra: ${order.join(" → ")}`);

  // Pausar → (TV pauses) → is focus kept on the same button, now "Continuar"?
  await bar.getByRole("button", { name: "Pausar" }).focus();
  await page.keyboard.press("Enter");
  await status(page, { phase: "paused" });
  log("teclado", `Depois de Pausar (fase pausado): foco em ${await focused(page)}`);
  // Encerrar → result: the button disappears.
  await status(page, {});
  await bar.getByRole("button", { name: "Encerrar" }).focus();
  await page.keyboard.press("Enter");
  await status(page, { phase: "result" });
  log("teclado", `Depois de Encerrar (fase resultado): foco em ${await focused(page)}`);
  // Sair → between: the whole bar disappears.
  await bar.getByRole("button", { name: "Sair" }).focus();
  await page.keyboard.press("Enter");
  await status(page, { phase: "between", songId: null, countdownS: null });
  await expect(bar).toHaveCount(0);
  log("teclado", `Depois de Sair (entre músicas, barra some): foco em ${await focused(page)}`);
  await page.keyboard.press("Tab");
  log("teclado", `Tab seguinte: ${await focused(page)}`);

  // Guide slider on the remote: the confirmation dialog, then where focus lands.
  await status(page, {});
  const guide = bar.getByRole("slider", { name: "Voz guia" });
  await guide.focus();
  await page.keyboard.press("ArrowRight");
  const dialog = page.getByRole("dialog", { name: "Ligar a voz guia?" });
  await expect(dialog).toBeVisible();
  log("teclado", `Voz guia → diálogo aberto, foco em ${await focused(page)}`);
  await axe(page, "Barra: diálogo da voz guia");
  await page.keyboard.press("Escape");
  log("teclado", `Esc no diálogo: foco em ${await focused(page)}; tela = ${await page.locator("h1").first().innerText()}`);
});

// ---------- TV window ----------


test("TV: entre músicas (com fila e QR), cantando e resultado", async ({ page }) => {
  test.setTimeout(90_000);
  const references = [{ id: 7, songId: "s0", source: "midi" as const, status: "validated" as const, revision: 1, offsetMs: 0, notes: [{ startMs: 500, durMs: 900, midi: 60, lyric: null }, { startMs: 1600, durMs: 900, midi: 62, lyric: null }] }];
  await installFakeBackend(page, [77], { references, tools: installedTools });
  await mockTauri(
    page,
    fullSpec({
      list_songs: { ok: library },
      get_settings: { ok: competitiveSettings },
      get_lyrics: { ok: [{ id: 1, songId: "s0", source: "manual", language: "pt", lines: [{ startMs: 400, endMs: 2600, text: "lá lá lá do teste" }], status: "validated", revision: 1, active: true, offsetConfidence: null, sourceRef: null, createdMs: 0 }] },
    }),
    { label: "tv" },
  );
  await page.goto("/tv.html");
  await useSyntheticVideo(page, 6000);
  // The fake owns the queue and the phone server: fill them as the notebook would.
  await page.evaluate(async () => {
    const { invoke } = (window as unknown as { __TAURI_INTERNALS__: { invoke: (c: string, a?: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__;
    await invoke("add_to_queue", { args: { singer: "Lia", songId: "s1" } });
    await invoke("add_to_queue", { args: { singer: "Rui", songId: "s2" } });
    await invoke("start_lan_server");
  });
  await page.reload(); // the TV reads the phone server once, on mount (the fake keeps its state in localStorage)
  await useSyntheticVideo(page, 6000);
  await expect(page.getByText(/Próximo: Lia/)).toBeVisible();
  await expect(page.getByAltText("QR code do acesso pelo celular")).toBeVisible();
  await axe(page, "TV entre músicas (fila, QR)");
  const m = await measure(page.locator("body"));
  log("medida", `TV entre músicas: menor texto ${m.minFont} px; html font-size ${await page.evaluate(() => getComputedStyle(document.documentElement).fontSize)}`);
  log("live", `TV entre músicas: regiões vivas = ${JSON.stringify(await page.locator('[role="status"], [aria-live]').allInnerTexts())}`);
  await page.screenshot({ path: "test-results/a11y/tv-entre.png" });

  await page.evaluate(() => (window as unknown as { __E2E_EMIT__: (e: string, p: unknown) => void }).__E2E_EMIT__("tv://command", { type: "play", songId: "s0" }));
  await expect(page.locator("canvas").first()).toBeVisible({ timeout: 15_000 });
  await page.waitForTimeout(1500);
  await axe(page, "TV cantando");
  log("tv", `TV cantando: botões = ${await page.getByRole("button").count()}; h1 = "${await page.locator("h1").first().innerText()}"`);
  log("live", `TV cantando: regiões vivas = ${JSON.stringify(await page.locator('[role="status"], [aria-live]').allInnerTexts())}`);
  await page.screenshot({ path: "test-results/a11y/tv-cantando.png" });

  await expect(page.getByRole("heading", { level: 1, name: "Canção Inventada 1", exact: true })).toBeVisible({ timeout: 20_000 });
  await axe(page, "TV resultado");
  log("tv", `TV resultado: h1 = "${await page.locator("h1").first().innerText()}"; selo = "${await page.getByLabel(/pontos/).first().getAttribute("aria-label")}"`);
  await page.screenshot({ path: "test-results/a11y/tv-resultado.png" });
});

// ---------- guide vocal cards ----------

for (const tvMode of [false, true]) {
  const label = tvMode ? "Texto grande" : "texto normal";
  test(`voz guia: página da música, referência e Ajustes (${label})`, async ({ page }) => {
    test.setTimeout(60_000);
    const references = [{ id: 7, songId: "s0", source: "midi" as const, status: "validated" as const, revision: 1, offsetMs: 0, notes: [{ startMs: 500, durMs: 400, midi: 60, lyric: null }] }];
    await installFakeBackend(page, [], { references, tools: installedTools });
    await mockTauri(page, fullSpec({ list_songs: { ok: library }, get_settings: { ok: { ...competitiveSettings, tvMode } } }));
    await page.goto("/");
    await useSyntheticVideo(page, 1500, true);
    await nav(page, "Biblioteca");
    await page.getByRole("button", { name: "Detalhes de Canção Inventada 2" }).click();
    const card = page.getByRole("region", { name: "Voz guia" });
    await expect(card.getByText("Sem voz guia")).toBeVisible();
    await axe(page, `Página da música, sem voz guia (${label})`);
    const m = await measure(card);
    log("medida", `Cartão Voz guia (${label}): menor texto ${m.minFont} px, alvos < 48 px: ${m.small.join(", ") || "nenhum"}`);

    // Keyboard: prepare, then where focus lands when the card swaps its content.
    await card.getByRole("button", { name: "Preparar voz guia" }).focus();
    await page.keyboard.press("Enter");
    log("teclado", `Preparar → foco em ${await focused(page)}`);
    log("live", `Preparo: status = "${(await card.getByRole("status").innerText()).replace(/\n/g, " / ")}"`);
    await expect(card.getByText("Pronta")).toBeVisible({ timeout: 10_000 });
    log("teclado", `Preparo terminou → foco em ${await focused(page)}`);
    await card.getByRole("button", { name: "Apagar voz guia" }).focus();
    await page.keyboard.press("Enter");
    await expect(card.getByText("Sem voz guia")).toBeVisible();
    log("teclado", `Apagar voz guia (sem confirmação) → foco em ${await focused(page)}`);
    log("live", `Depois de apagar: toasts = ${JSON.stringify(await page.locator('[role="status"], [role="alert"], [aria-live]').allInnerTexts())}`);

    // Reference screen: the guide slider under the video.
    await nav(page, "Biblioteca");
    await page.getByRole("button", { name: "Referência de Canção Inventada 1", exact: true }).click();
    const slider = page.getByRole("slider", { name: "Voz guia" });
    await expect(slider).toBeVisible({ timeout: 10_000 });
    await axe(page, `Referência com voz guia (${label})`);
    log("medida", `Referência: slider Voz guia ${JSON.stringify(await slider.boundingBox())}`);

    await nav(page, "Ajustes");
    await axe(page, `Ajustes (cartões Tela da TV e Voz guia) (${label})`);
    const tvCard = await measure(page.getByRole("region", { name: "Tela da TV" }));
    const guideCard = await measure(page.getByRole("region", { name: "Voz guia" }));
    log("medida", `Ajustes (${label}): Tela da TV menor texto ${tvCard.minFont} px; Voz guia menor texto ${guideCard.minFont} px; alvos < 48 px: ${[...tvCard.small, ...guideCard.small].join(", ") || "nenhum"}`);
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
    log("medida", `Ajustes (${label}): overflow horizontal ${overflow} px`);
  });
}
