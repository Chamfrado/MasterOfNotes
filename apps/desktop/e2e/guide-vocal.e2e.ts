// T-020-05 (SPEC-020): the guide vocal UI end to end against the test-only fake (e2e/fake-backend.ts, "SPEC-020" block).
// Invented titles and example.org-style links (Law 19).
import { expect, test } from "@playwright/test";
import { expectAccessible } from "./axe";
import { installFakeBackend, installedTools } from "./fake-backend";
import { competitiveSettings, fullSpec, nav, song } from "./fixtures";
import { ipcCalls, mockTauri, useSyntheticVideo } from "./tauri-mock";

const library = song("g1", "Varanda Azul", "Banda Aurora", { referenceStatus: "validated" });
const withGuide = song("g2", "Lua de Papel", null, { referenceStatus: "validated", guideOffsetMs: 0 });
const youtube = song("g3", "Ponte de Vidro", null, { sourceUrl: "https://www.youtube.com/watch?v=indisponivel1" });
const list = [library, withGuide, youtube];

const openSong = async (page: import("@playwright/test").Page, title: string) => {
  await nav(page, "Biblioteca");
  await page.getByRole("button", { name: `Detalhes de ${title}` }).click();
  await expect(page.getByRole("heading", { level: 1, name: title })).toBeVisible();
};

test("página da música: preparar (com progresso) e apagar; Ajustes mostra o total e apaga todas", async ({ page }) => {
  test.setTimeout(60_000);
  await installFakeBackend(page, [], { tools: installedTools, lyricsStepMs: 120 });
  const { pageErrors } = await mockTauri(page, fullSpec({ list_songs: { ok: list } }));
  await page.goto("/");
  await useSyntheticVideo(page, 1500, true); // the library path decodes the video's audio
  await openSong(page, "Varanda Azul");
  const card = page.getByRole("region", { name: "Voz guia" });
  await expect(card.getByText("Sem voz guia")).toBeVisible();
  await card.getByRole("button", { name: "Preparar voz guia" }).click();
  await expect(card.getByRole("progressbar", { name: "Preparo da voz guia" })).toBeVisible();
  await expectAccessible(page, "Preparo da voz guia");
  await expect(card.getByText("Pronta")).toBeVisible({ timeout: 10_000 });
  expect((await ipcCalls(page, "prepare_guide_vocal"))[0]?.args).toMatchObject({ songId: "g1", audioToken: expect.stringMatching(/^audio-/) });

  await nav(page, "Ajustes");
  const settings = page.getByRole("region", { name: "Voz guia" });
  await expect(settings.getByText("2 músicas, 6 MB.")).toBeVisible();
  await expectAccessible(page, "Ajustes → Voz guia");
  await settings.getByRole("button", { name: "Apagar todas" }).click();
  await page.getByRole("dialog", { name: "Apagar todas as vozes guia?" }).getByRole("button", { name: "Apagar todas" }).click();
  await expect(settings.getByText("Nenhuma voz guia guardada.")).toBeVisible();

  await openSong(page, "Lua de Papel");
  await expect(page.getByRole("region", { name: "Voz guia" }).getByText("Sem voz guia")).toBeVisible();
  expect(pageErrors).toEqual([]);
});

test("A11Y-403: pelo teclado, o foco segue o cartão da voz guia; Apagar pede confirmação", async ({ page }) => {
  test.setTimeout(60_000);
  await installFakeBackend(page, [], { tools: installedTools });
  const { pageErrors } = await mockTauri(page, fullSpec({ list_songs: { ok: list } }));
  await page.goto("/");
  await useSyntheticVideo(page, 1500, true);
  await openSong(page, "Varanda Azul");
  const card = page.getByRole("region", { name: "Voz guia" });
  await card.getByRole("button", { name: "Preparar voz guia" }).focus();
  await page.keyboard.press("Enter");
  await expect(card.getByText("Pronta")).toBeVisible({ timeout: 10_000 });
  await expect(card.getByRole("button", { name: "Apagar voz guia" })).toBeFocused(); // "Cancelar" became this button

  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog", { name: "Apagar a voz guia?" });
  await expect(dialog.getByRole("button", { name: "Cancelar" })).toBeFocused();
  await expectAccessible(page, "Apagar a voz guia?");
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter"); // "Apagar voz guia" in the dialog
  await expect(card.getByText("Sem voz guia")).toBeVisible();
  await expect(card.getByRole("button", { name: "Preparar voz guia" })).toBeFocused();
  expect((await ipcCalls(page, "delete_guide_vocal")).length).toBe(1);
  expect(pageErrors).toEqual([]);
});

test("música do YouTube sem as ferramentas: oferece instalar", async ({ page }) => {
  await installFakeBackend(page, []);
  const { pageErrors } = await mockTauri(page, fullSpec({ list_songs: { ok: list } }));
  await page.goto("/");
  await openSong(page, "Ponte de Vidro");
  const card = page.getByRole("region", { name: "Voz guia" });
  await card.getByRole("button", { name: "Preparar voz guia" }).click();
  await card.getByRole("button", { name: "Instalar as ferramentas" }).click();
  await expect(page.getByRole("heading", { level: 2, name: "YouTube" })).toBeFocused();
  expect(pageErrors).toEqual([]);
});

test("música do YouTube fora do ar: sem token, e o motivo na tela", async ({ page }) => {
  await installFakeBackend(page, [], { tools: installedTools });
  const { pageErrors } = await mockTauri(page, fullSpec({ list_songs: { ok: list } }));
  await page.goto("/");
  await openSong(page, "Ponte de Vidro");
  const card = page.getByRole("region", { name: "Voz guia" });
  await card.getByRole("button", { name: "Preparar voz guia" }).click();
  await expect(card.getByText("O vídeo de origem não está mais disponível no YouTube.")).toBeVisible();
  expect((await ipcCalls(page, "prepare_guide_vocal")).at(-1)?.args).toMatchObject({ songId: "g3", audioToken: null });
  expect(pageErrors).toEqual([]);
});

test("Player: a voz guia começa em 0; a 1ª subida pede confirmação e a vez vira treino (sync com guide)", async ({ page }) => {
  test.setTimeout(60_000);
  await installFakeBackend(page, [80]);
  const { pageErrors } = await mockTauri(page, fullSpec({ list_songs: { ok: list }, get_settings: { ok: competitiveSettings } }));
  await page.goto("/");
  await useSyntheticVideo(page, 10_000);
  await openSong(page, "Lua de Papel");
  await page.getByRole("button", { name: "Cantar", exact: true }).click();
  await page.getByRole("button", { name: "Começar", exact: true }).click();
  const slider = page.getByRole("slider", { name: "Voz guia (G)" });
  await expect(slider).toHaveValue("0", { timeout: 10_000 });
  await page.keyboard.press("g");
  const dialog = page.getByRole("dialog", { name: "Ligar a voz guia?" });
  await expect(dialog).toContainText("Com a voz guia, esta vez vira treino e não entra no ranking.");
  await expectAccessible(page, "Confirmação da voz guia");
  await dialog.getByRole("button", { name: "Ligar e virar treino" }).click();
  await expect(slider).toHaveValue("0.5");
  await expect(page.getByText("Treino — fora do ranking")).toBeVisible();
  await expect.poll(async () => (await ipcCalls(page, "sync_performance")).some((c) => (c.args as { guide?: boolean } | undefined)?.guide === true)).toBe(true);
  expect((await ipcCalls(page, "get_guide_vocal"))[0]?.args).toMatchObject({ songId: "g2" });
  expect(pageErrors).toEqual([]);
});

test("voz guia que não toca (arquivo corrompido): aviso, sem slider, a vez continua valendo (QA Q11)", async ({ page }) => {
  test.setTimeout(60_000);
  await installFakeBackend(page, [80]);
  const { pageErrors } = await mockTauri(page, fullSpec({ list_songs: { ok: list }, get_settings: { ok: competitiveSettings } }));
  await page.goto("/");
  await page.evaluate(() => void (window.__E2E_HANDLERS__!.get_guide_vocal = () => new ArrayBuffer(64))); // not decodable
  await useSyntheticVideo(page, 10_000);
  await openSong(page, "Lua de Papel");
  await page.getByRole("button", { name: "Cantar", exact: true }).click();
  await page.getByRole("button", { name: "Começar", exact: true }).click();
  await expect(page.getByText("A voz guia não pôde tocar neste computador.")).toBeVisible({ timeout: 10_000 });
  await expect(page.getByRole("slider", { name: "Voz guia (G)" })).toHaveCount(0);
  await page.keyboard.press("g"); // nothing to turn on
  await expect(page.getByRole("dialog", { name: "Ligar a voz guia?" })).toHaveCount(0);
  await expect(page.getByText("Treino — fora do ranking")).toHaveCount(0);
  expect((await ipcCalls(page, "sync_performance")).some((c) => (c.args as { guide?: boolean } | undefined)?.guide === true)).toBe(false);
  expect(pageErrors).toEqual([]);
});

test("ajuste da referência: 'Voz guia' a 50% no alinhamento", async ({ page }) => {
  const ref = { id: 5, songId: "g2", source: "midi" as const, status: "experimental" as const, revision: 1, offsetMs: 0, notes: [{ startMs: 500, durMs: 400, midi: 60, lyric: null }] };
  await installFakeBackend(page, [], { references: [ref] });
  const { pageErrors } = await mockTauri(page, fullSpec({ list_songs: { ok: list } }));
  await page.goto("/");
  await openSong(page, "Lua de Papel");
  await page.getByRole("button", { name: "Abrir referência" }).click();
  await expect(page.getByRole("slider", { name: "Voz guia" })).toHaveValue("0.5");
  await expect(page.getByRole("slider", { name: "Voz guia" })).toBeEnabled();
  expect(pageErrors).toEqual([]);
});
