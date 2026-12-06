// T-016-06 / T-017-02: the karaoke queue end to end against the stateful test-only fake (e2e/fake-backend.ts).
// Invented titles and names (Law 19). Jobs run in Rust; the spec moves them with setJob, as jobs.rs would.
import { expect, test, type Page } from "@playwright/test";
import { expectAccessible } from "./axe";
import { installFakeBackend, installedTools, setJob } from "./fake-backend";
import { competitiveSettings, fullSpec, nav, song, songs } from "./fixtures";
import { ipcCalls, mockTauri, useSyntheticVideo } from "./tauri-mock";
import type { YoutubeResult } from "../src/lib/ipc";

const karaoke: YoutubeResult = {
  videoId: "karaokekar1",
  url: "https://www.youtube.com/watch?v=karaokekar1",
  title: "Rua Inventada (Karaokê)",
  channel: "Canal Exemplo",
  durationS: 200,
  looksKaraoke: true,
};
const clip: YoutubeResult = {
  videoId: "clipoficia1",
  url: "https://www.youtube.com/watch?v=clipoficia1",
  title: "Rua Inventada (Clipe Oficial)",
  channel: "Banda Exemplo",
  durationS: 205,
  looksKaraoke: false,
};
// The file the karaoke job puts in the library once downloaded.
const ytSong = song("yt1", "Rua Inventada", "Banda Exemplo", { referenceStatus: "experimental", sourceUrl: karaoke.url });

const lineup = (page: Page) => page.getByRole("list", { name: /^Na fila/ }).getByRole("listitem");
const row = (page: Page, singer: string) => lineup(page).filter({ hasText: `${singer} canta` });

test("fila: biblioteca + karaokê com clipe, preparo em andamento → pronto, reordenar, cantar, próxima com contagem, placar e encerrar", async ({ page }) => {
  test.setTimeout(120_000);
  await installFakeBackend(page, [85], { tools: installedTools, youtube: { results: [karaoke], clips: [clip] } });
  const { pageErrors } = await mockTauri(page, fullSpec({ get_settings: { ok: competitiveSettings }, list_songs: { ok: [...songs, ytSong] } }));
  await page.goto("/");
  await useSyntheticVideo(page);
  await nav(page, "Fila");
  await expect(page.getByRole("heading", { level: 1, name: "Fila" })).toBeVisible();
  await expect(page.getByText("A fila está vazia. Adicione a primeira música.")).toBeVisible();

  // Ana: a library song.
  await page.getByLabel("Quem vai cantar").fill("Ana");
  await page.getByLabel("Buscar na biblioteca").fill("sol");
  await page.getByRole("button", { name: "Adicionar Pôr do Sol em Óculos" }).click();
  await expect(row(page, "Ana")).toContainText("Pronta");

  // Beto: a karaoke video from YouTube → the official-clip step → added with both links.
  await page.getByLabel("Quem vai cantar").fill("Beto");
  await page.getByRole("radio", { name: "Do YouTube" }).check();
  await page.getByLabel("Buscar no YouTube ou colar um link").fill("rua inventada");
  await page.getByLabel("Buscar no YouTube ou colar um link").press("Enter");
  await page.getByRole("button", { name: "Adicionar: Rua Inventada (Karaokê)" }).click();
  await expect(page.getByLabel("Buscar o clipe oficial ou colar o link")).toHaveValue("Rua Inventada clipe oficial");
  await page.getByRole("button", { name: "Usar este clipe: Rua Inventada (Clipe Oficial)" }).click();
  await expect(row(page, "Beto")).toContainText("Esperando o preparo");
  const added = (await ipcCalls(page, "add_to_queue")).map((c) => (c.args as { args: unknown }).args);
  expect(added).toEqual([
    { singer: "Ana", songId: "c3" },
    { singer: "Beto", url: karaoke.url, title: karaoke.title, originalUrl: clip.url },
  ]);
  const jobId = (await page.evaluate(() => JSON.parse(localStorage.getItem("e2e-fake-db") ?? "{}").jobs[0].id)) as number;

  // The job runs: progress shows and Beto cannot sing yet.
  await setJob(page, jobId, { status: "downloading", stage: "download", fraction: 0.5 });
  await expect(row(page, "Beto")).toContainText("baixando · 50%");
  await expect(row(page, "Beto").getByRole("button", { name: /^Cantar/ })).toBeDisabled();

  // Reorder with the keyboard: Beto goes up, focus stays on his item.
  await row(page, "Beto").getByRole("button", { name: /^Subir/ }).focus();
  await page.keyboard.press("Enter");
  await expect(lineup(page).first()).toContainText("Beto canta");
  await expect(row(page, "Beto").getByRole("button", { name: /^Descer/ })).toBeFocused();

  // Ready: the file is in the library with its reference.
  await setJob(page, jobId, { status: "ready", stage: null, fraction: 1, songId: "yt1" });
  await expect(row(page, "Beto")).toContainText("Pronta");
  await expect(row(page, "Beto").getByRole("button", { name: /^Cantar/ })).toBeEnabled();

  await expectAccessible(page, "Fila");

  // Beto sings → result → back to the queue, which counts down to Ana; Cancelar stops it.
  await row(page, "Beto").getByRole("button", { name: /^Cantar/ }).click();
  await page.getByRole("button", { name: /^Começar/ }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Resultado" })).toBeVisible({ timeout: 15_000 });
  expect((await ipcCalls(page, "start_performance")).at(-1)?.args).toMatchObject({ args: { songId: "yt1", roundId: expect.any(Number), participantId: expect.any(Number) } });
  await page.getByRole("button", { name: "Voltar para a fila" }).click();
  const next = page.getByRole("region", { name: "Próxima música" });
  await expect(next).toContainText("Ana canta Pôr do Sol em Óculos em");
  await expect(next.getByRole("timer")).not.toHaveText("10", { timeout: 3000 }); // it is counting
  await next.getByRole("button", { name: "Cancelar" }).click();
  await expect(next).toHaveCount(0);
  await expect(lineup(page)).toHaveCount(1); // Beto's item is done
  await expect(page.getByRole("table", { name: "Placar da noite" }).getByRole("row").nth(1)).toContainText("Beto85");

  // Encerrar a noite: the queue starts empty; the scoreboard is in the history.
  await page.getByRole("button", { name: "Encerrar a noite" }).click();
  await page.getByRole("dialog", { name: "Encerrar a noite?" }).getByRole("button", { name: "Encerrar a noite" }).click();
  await expect(page.getByText("A fila está vazia. Adicione a primeira música.")).toBeVisible();
  await nav(page, "Jogar");
  await page.getByRole("button", { name: "Histórico" }).click();
  await expect(page.getByRole("main").getByRole("button", { name: /Fila/ })).toContainText("Melhor da noite: Beto (85)");
  expect(pageErrors).toEqual([]);
});

test("fila: o contador começa sozinho a próxima música pronta", async ({ page }) => {
  test.setTimeout(90_000);
  await installFakeBackend(page, [70, 60]);
  await mockTauri(page, fullSpec({ get_settings: { ok: competitiveSettings } }));
  await page.goto("/");
  await useSyntheticVideo(page);
  await nav(page, "Fila");
  for (const [who, title] of [
    ["Ana", "Pôr do Sol em Óculos"],
    ["Bia", "Canção da Manhã"],
  ]) {
    await page.getByLabel("Quem vai cantar").fill(who);
    await page.getByLabel("Buscar na biblioteca").fill(title);
    await page.getByRole("button", { name: `Adicionar ${title}` }).click();
    await expect(row(page, who)).toBeVisible();
  }
  await row(page, "Ana").getByRole("button", { name: /^Cantar/ }).click();
  await page.getByRole("button", { name: /^Começar/ }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Resultado" })).toBeVisible({ timeout: 15_000 });
  await page.getByRole("button", { name: "Voltar para a fila" }).click();
  await expect(page.getByRole("region", { name: "Próxima música" })).toContainText("Bia canta Canção da Manhã");
  // 10 s later the Player opens for Bia's song (no reference: practice).
  await expect(page.getByRole("button", { name: /^Começar/ })).toBeVisible({ timeout: 15_000 });
  expect((await ipcCalls(page, "start_queue_item")).length).toBeGreaterThanOrEqual(2);
});

test("celular: liga, mostra QR como imagem e URL em texto, gera novo código e desliga (Fila e Ajustes)", async ({ page }) => {
  await installFakeBackend(page, []);
  const { pageErrors } = await mockTauri(page, fullSpec());
  await page.goto("/");
  await nav(page, "Fila");
  const card = page.locator("div").filter({ has: page.getByRole("heading", { level: 2, name: "Celular" }) }).last();
  await card.getByRole("button", { name: "Ligar acesso pelo celular" }).click();
  const qr = card.getByRole("img", { name: "QR code do acesso pelo celular" });
  await expect(qr).toBeVisible();
  expect(await qr.getAttribute("src")).toMatch(/^data:image\/svg\+xml;utf8,%3Csvg/);
  expect(await qr.evaluate((img: HTMLImageElement) => img.naturalWidth)).toBeGreaterThan(0); // the SVG renders as an image
  await expect(card.getByText("http://192.168.0.10:41420/?t=00000000000000000000000000000001")).toBeVisible();
  await card.getByRole("button", { name: "Gerar novo código" }).click();
  await expect(card.getByText(/\?t=0+2$/)).toBeVisible();

  // Same server state in Ajustes.
  await nav(page, "Ajustes");
  const settingsCard = page.locator("div").filter({ has: page.getByRole("heading", { level: 2, name: "Celular" }) }).last();
  await expect(settingsCard.getByText(/\?t=0+2$/)).toBeVisible();
  await expectAccessible(page, "Ajustes (celular ligado)");
  await settingsCard.getByRole("button", { name: "Desligar" }).click();
  await expect(settingsCard.getByRole("button", { name: "Ligar acesso pelo celular" })).toBeVisible();
  expect(pageErrors).toEqual([]);
});

// T-022-32 (finding 3): closing the phone keyboard after a search (MOB-12) must not drop the desktop keyboard focus to <body>.
test("fila do notebook: Enter na busca do YouTube deixa o foco no campo", async ({ page }) => {
  await installFakeBackend(page, [], { tools: installedTools, youtube: { results: [karaoke], clips: [clip] } });
  const { pageErrors } = await mockTauri(page, fullSpec());
  await page.goto("/");
  await nav(page, "Fila");
  await page.getByRole("radio", { name: "Do YouTube" }).check();
  const box = page.getByLabel("Buscar no YouTube ou colar um link");
  await box.fill("rua inventada");
  await box.press("Enter");
  await expect(page.getByRole("button", { name: "Adicionar: Rua Inventada (Karaokê)" })).toBeVisible();
  await expect(box).toBeFocused();
  expect(pageErrors).toEqual([]);
});
