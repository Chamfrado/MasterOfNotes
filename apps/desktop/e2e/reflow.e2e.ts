// T-022-26 (SPEC-022): reflow and zoom (WCAG 1.4.10 / 1.4.4) on the notebook's most used screens, against the test-only
// fake. 640×360 CSS px = a 1280×720 window at 200% zoom; "Texto grande" (data-tv) on top of it. Invented titles (Law 19).
import { expect, test, type Page } from "@playwright/test";
import { installFakeBackend } from "./fake-backend";
import { competitiveSettings, fullSpec, nav } from "./fixtures";
import { mockTauri, useSyntheticVideo } from "./tauri-mock";
import type { SongLyrics } from "../src/lib/ipc";

const NARROW = [
  { name: "1024×640", width: 1024, height: 640, big: false },
  { name: "1024×640 + Texto grande", width: 1024, height: 640, big: true },
  { name: "640×360 (zoom 200%)", width: 640, height: 360, big: false },
  { name: "640×360 + Texto grande", width: 640, height: 360, big: true },
];
const references = [
  { id: 7, songId: "c3", source: "midi" as const, status: "validated" as const, revision: 1, offsetMs: 0, notes: [0, 1, 2, 3, 4, 5].map((i) => ({ startMs: 300 + i * 900, durMs: 600, midi: 60 + i, lyric: null })) },
];
const lyrics: SongLyrics = {
  id: 1, songId: "c3", source: "manual", language: "pt", status: "validated", revision: 1, active: true, offsetConfidence: null, sourceRef: null, createdMs: 0,
  lines: [
    { startMs: 0, endMs: 30_000, text: "Luz de vela no quintal, o vento leva a canção" },
    { startMs: 30_000, endMs: 60_000, text: "Pôr do sol em óculos escuros na beira do mar" },
  ],
};

async function open(page: Page) {
  await installFakeBackend(page, [80], { references, lyrics: [lyrics] });
  const { pageErrors } = await mockTauri(page, fullSpec({ get_settings: { ok: competitiveSettings } }));
  await page.goto("/");
  return pageErrors;
}

/** Each viewport (and Texto grande) in turn, then `check`. */
async function forEachNarrow(page: Page, check: (label: string) => Promise<void>) {
  for (const v of NARROW) {
    await page.setViewportSize({ width: v.width, height: v.height });
    await page.evaluate((big) => (big ? (document.documentElement.dataset.tv = "on") : delete document.documentElement.dataset.tv), v.big);
    await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))); // layout settled
    await check(v.name);
  }
}

/** No sideways scrolling, no control cut at the edges or on top of another, a button's label inside it, dialogs on screen. */
const layoutProblems = (page: Page) =>
  page.evaluate(() => {
    const vw = innerWidth;
    const vh = innerHeight;
    const out: string[] = [];
    if (document.documentElement.scrollWidth > vw + 1) out.push(`rolagem horizontal (${document.documentElement.scrollWidth} > ${vw})`);
    const name = (el: Element) => (el.getAttribute("aria-label") ?? (el as HTMLElement).innerText ?? el.tagName).trim().replace(/\s+/g, " ").slice(0, 40);
    const shown = (el: Element) => {
      const r = el.getBoundingClientRect();
      return r.width > 1 && r.height > 1 && getComputedStyle(el).visibility !== "hidden" && !el.closest(".sr-only") && !el.closest("dialog:not([open])");
    };
    const modal = document.querySelector("dialog:modal");
    const controls = [...(modal ?? document).querySelectorAll("button, input:not([type=hidden]), select, textarea, a[href]")].filter(shown);
    for (const el of controls) {
      const r = el.getBoundingClientRect();
      if (r.right > vw + 1 || r.left < -1) out.push(`cortado na lateral: ${name(el)}`);
      if (el.tagName === "BUTTON" && el.scrollWidth > el.clientWidth + 2) out.push(`texto vaza do botão: ${name(el)}`);
    }
    for (let i = 0; i < controls.length; i++)
      for (let j = i + 1; j < controls.length; j++) {
        const [a, b] = [controls[i], controls[j]];
        if (a.contains(b) || b.contains(a)) continue;
        const [x, y] = [a.getBoundingClientRect(), b.getBoundingClientRect()];
        if (Math.min(x.right, y.right) - Math.max(x.left, y.left) > 2 && Math.min(x.bottom, y.bottom) - Math.max(x.top, y.top) > 2)
          out.push(`sobrepostos: ${name(a)} × ${name(b)}`);
      }
    if (modal) {
      const r = modal.getBoundingClientRect();
      if (r.top < -1 || r.bottom > vh + 1 || r.left < -1 || r.right > vw + 1) out.push("diálogo sai da tela");
    }
    return out;
  });

test("Player: a faixa de notas, a letra e o painel de cima não se cobrem, nem no zoom de 200% com Texto grande", async ({ page }) => {
  test.setTimeout(90_000);
  const pageErrors = await open(page);
  await useSyntheticVideo(page, 60_000);
  await nav(page, "Biblioteca");
  await page.getByRole("button", { name: "Detalhes de Pôr do Sol em Óculos" }).click();
  await page.getByRole("button", { name: "Cantar", exact: true }).click();
  await page.getByRole("button", { name: /^Começar/ }).click();
  await expect(page.getByTestId("lyrics-current")).toHaveText(/Luz de vela/, { timeout: 10_000 });
  await forEachNarrow(page, async (label) => {
    const boxes = await page.evaluate(() => {
      const rect = (el: Element | null | undefined) => {
        const r = el?.getBoundingClientRect();
        return r ? { top: r.top, bottom: r.bottom, left: r.left, right: r.right } : null;
      };
      const lyricsBox = document.querySelector('[data-testid="lyrics-current"]')?.parentElement;
      return {
        lane: rect(document.querySelector("canvas")),
        lyrics: rect(lyricsBox),
        current: rect(document.querySelector('[data-testid="lyrics-current"]')),
        score: rect(document.querySelector('[aria-label$="pontos"]')),
        vh: innerHeight,
      };
    });
    const apart = (a: { top: number; bottom: number } | null, b: { top: number; bottom: number } | null) => !a || !b || a.bottom <= b.top + 1 || b.bottom <= a.top + 1;
    expect(boxes.lane, label).not.toBeNull();
    expect(apart(boxes.lane, boxes.lyrics), `${label}: faixa × letra ${JSON.stringify(boxes)}`).toBe(true);
    expect(apart(boxes.score, boxes.lyrics), `${label}: placar × letra`).toBe(true);
    expect(boxes.current!.bottom, `${label}: a letra cabe na tela`).toBeLessThanOrEqual(boxes.vh + 1);
    expect(await layoutProblems(page), label).toEqual([]);
  });

  // T-022-32: with the controls bar up (mouse moved) on a short window, the lyrics are not left under it.
  await page.setViewportSize({ width: 640, height: 360 });
  await page.mouse.move(300, 200);
  await expect(page.getByRole("button", { name: /Pausar/ })).toBeVisible();
  const underBar = await page.evaluate(() => {
    const lyricsBox = document.querySelector('[data-testid="lyrics-current"]')?.parentElement;
    const bar = [...document.querySelectorAll("button")].find((b) => /Pausar/.test(b.textContent ?? ""))?.closest("div.absolute.bottom-0");
    if (!lyricsBox || !bar || getComputedStyle(lyricsBox).visibility === "hidden") return false;
    const [l, b] = [lyricsBox.getBoundingClientRect(), bar.getBoundingClientRect()];
    return l.bottom > b.top + 1 && l.top < b.bottom - 1;
  });
  expect(underBar, "letra embaixo da barra de controles").toBe(false);
  expect(pageErrors).toEqual([]);
});

test("Início, Referência, Resultado e Ajustes: sem rolagem lateral nem controles cortados ou sobrepostos em janela estreita e zoom", async ({ page }) => {
  test.setTimeout(120_000);
  const pageErrors = await open(page);
  await useSyntheticVideo(page, 1_500);

  await expect(page.getByRole("heading", { name: "Preparação" })).toBeVisible();
  await forEachNarrow(page, async (label) => expect(await layoutProblems(page), `Início ${label}`).toEqual([]));
  await page.setViewportSize({ width: 1280, height: 720 });

  await nav(page, "Biblioteca");
  await page.getByRole("button", { name: "Referência de Pôr do Sol em Óculos" }).click();
  await expect(page.getByRole("slider", { name: "Atraso das notas" })).toBeVisible();
  await forEachNarrow(page, async (label) => expect(await layoutProblems(page), `Referência ${label}`).toEqual([]));
  await page.setViewportSize({ width: 1280, height: 720 });

  await nav(page, "Biblioteca");
  await page.getByRole("button", { name: "Referência de Canção da Manhã" }).click(); // the empty reference: three choices
  await expect(page.getByRole("heading", { name: "Sem referência" })).toBeVisible();
  await forEachNarrow(page, async (label) => expect(await layoutProblems(page), `Referência vazia ${label}`).toEqual([]));
  await page.setViewportSize({ width: 1280, height: 720 });

  await nav(page, "Biblioteca");
  await page.getByRole("button", { name: "Detalhes de Pôr do Sol em Óculos" }).click();
  await page.getByRole("button", { name: "Cantar", exact: true }).click();
  await page.getByRole("button", { name: /^Começar/ }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Resultado" })).toBeVisible({ timeout: 20_000 });
  await forEachNarrow(page, async (label) => expect(await layoutProblems(page), `Resultado ${label}`).toEqual([]));
  await page.setViewportSize({ width: 1280, height: 720 });

  await nav(page, "Ajustes");
  await expect(page.getByRole("navigation", { name: "Seções dos ajustes" }).getByRole("button").first()).toBeVisible();
  await forEachNarrow(page, async (label) => expect(await layoutProblems(page), `Ajustes ${label}`).toEqual([]));
  expect(pageErrors).toEqual([]);
});
