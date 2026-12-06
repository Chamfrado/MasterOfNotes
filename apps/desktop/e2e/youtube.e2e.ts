// T-015-03: YouTube tools in Ajustes, "Adicionar do YouTube" in the library, badge and source links.
// Test-only fake (e2e/fake-backend.ts); invented titles and example.org links (Law 19).
import { expect, test } from "@playwright/test";
import { expectAccessible } from "./axe";
import { installFakeBackend, installedTools, setJob } from "./fake-backend";
import { fullSpec, nav, song, songs } from "./fixtures";
import { ipcCalls, mockTauri } from "./tauri-mock";
import type { YoutubeResult } from "../src/lib/ipc";

const results: YoutubeResult[] = [
  { videoId: "comvozcomv1", url: "https://www.youtube.com/watch?v=comvozcomv1", title: "Manhã Inventada", channel: "Banda Exemplo", durationS: 190, looksKaraoke: false },
  { videoId: "karaokekar2", url: "https://www.youtube.com/watch?v=karaokekar2", title: "Manhã Inventada (Playback)", channel: "Canal Exemplo", durationS: 191, looksKaraoke: true },
];
const clips: YoutubeResult[] = [
  { videoId: "clipoficia2", url: "https://www.youtube.com/watch?v=clipoficia2", title: "Manhã Inventada (Clipe Oficial)", channel: "Banda Exemplo", durationS: 195, looksKaraoke: false },
];

test("ajustes: aviso, aceite, instalação com progresso, atualizar yt-dlp e remover", async ({ page }) => {
  await installFakeBackend(page, [], { toolsStepMs: 250 });
  const { pageErrors } = await mockTauri(page, fullSpec({ "plugin:opener|open_url": { ok: null } }));
  await page.goto("/");
  await nav(page, "Ajustes");
  const card = page.locator("div").filter({ has: page.getByRole("heading", { level: 2, name: "YouTube" }) }).last();
  const tools = card.getByRole("list", { name: "Ferramentas do YouTube" });
  await expect(tools).toContainText("yt-dlp · versão 2026.11.01 · 18 MB");
  await expect(tools).toContainText("ffmpeg · versão 7.1 · 80 MB");
  await expect(card.getByRole("note")).toContainText("A responsabilidade de cada uso é sua.");
  await card.getByRole("link", { name: /Fonte oficial: https:\/\/example.org\/yt-dlp/ }).click();
  expect((await ipcCalls(page, "plugin:opener|open_url")).at(-1)?.args).toMatchObject({ url: "https://example.org/yt-dlp/releases" });
  await expectAccessible(page, "Ajustes → YouTube");

  const install = card.getByRole("button", { name: "Instalar" });
  await expect(install).toBeDisabled();
  await card.getByRole("checkbox", { name: /Entendo que baixar vídeos pode violar os termos do YouTube/ }).check();
  await install.click();
  await expect(card.getByRole("progressbar", { name: "Download do ffmpeg" })).toBeVisible();
  await expect(card.getByText(/Instaladas em/)).toBeVisible();

  await card.getByRole("button", { name: "Atualizar yt-dlp" }).click();
  await expect(page.getByText("yt-dlp atualizado: versão 2026.12.01.")).toBeVisible();
  await expect(tools).toContainText("yt-dlp · versão 2026.12.01");

  await card.getByRole("button", { name: "Remover" }).click();
  await expect(card.getByRole("button", { name: "Instalar" })).toBeDisabled();
  expect(pageErrors).toEqual([]);
});

test("biblioteca: adicionar do YouTube (com voz e karaokê com clipe), progresso, falha com Tentar de novo, selo e links", async ({ page }) => {
  const ready = song("yt1", "Manhã Inventada", "Banda Exemplo", {
    referenceStatus: "experimental",
    sourceUrl: "https://www.youtube.com/watch?v=karaokekar2",
    referenceSourceUrl: "https://www.youtube.com/watch?v=clipoficia2",
  });
  await installFakeBackend(page, [], { tools: installedTools, youtube: { results, clips } });
  const { pageErrors } = await mockTauri(page, fullSpec({ list_songs: { ok: [...songs, ready] }, "plugin:opener|open_url": { ok: null } }));
  await page.goto("/");
  await nav(page, "Biblioteca");

  // A video with voice is saved right away.
  await page.getByRole("button", { name: "Adicionar do YouTube" }).click();
  let dialog = page.getByRole("dialog", { name: "Adicionar do YouTube" });
  await dialog.getByLabel("Buscar no YouTube ou colar um link").fill("manhã inventada");
  await dialog.getByRole("button", { name: "Buscar" }).click();
  await expect(dialog.getByRole("list", { name: "Resultados do YouTube" })).toContainText("Canal Exemplo · 3:11 · karaokê");
  await expectAccessible(page, "Adicionar do YouTube");
  await dialog.getByRole("button", { name: "Salvar: Manhã Inventada", exact: true }).click();
  await expect(page.getByText("Preparando “Manhã Inventada”. Acompanhe na Biblioteca.")).toBeVisible();

  // A karaoke result asks for the official clip (suggested by the cleaned title).
  await page.getByRole("button", { name: "Adicionar do YouTube" }).click();
  dialog = page.getByRole("dialog", { name: "Adicionar do YouTube" });
  await dialog.getByLabel("Buscar no YouTube ou colar um link").fill("manhã inventada");
  await dialog.getByLabel("Buscar no YouTube ou colar um link").press("Enter");
  await dialog.getByRole("button", { name: "Salvar: Manhã Inventada (Playback)" }).click();
  dialog = page.getByRole("dialog", { name: "Escolha o videoclipe oficial" });
  await expect(dialog.getByLabel("Buscar o clipe oficial ou colar o link")).toHaveValue("Manhã Inventada clipe oficial");
  await expectAccessible(page, "Escolha o videoclipe oficial");
  await dialog.getByRole("button", { name: "Usar este clipe: Manhã Inventada (Clipe Oficial)" }).click();
  await expect(dialog).toBeHidden();
  expect((await ipcCalls(page, "add_youtube_song")).map((c) => c.args)).toEqual([
    { url: results[0].url, originalUrl: null, title: results[0].title },
    { url: results[1].url, originalUrl: clips[0].url, title: results[1].title },
  ]);

  // Jobs: progress, then a failure with its message and Tentar de novo.
  const jobs = page.getByRole("region", { name: "Do YouTube" });
  await expect(jobs.getByRole("listitem")).toHaveCount(2);
  const [first] = (await page.evaluate(() => JSON.parse(localStorage.getItem("e2e-fake-db") ?? "{}").jobs.map((j: { id: number }) => j.id))) as number[];
  await setJob(page, first, { status: "preparing", stage: "separate", fraction: 0.3 });
  await expect(jobs).toContainText("separando a voz · 30%");
  await expect(jobs.getByRole("progressbar", { name: "Preparo de Manhã Inventada" })).toHaveAttribute("value", "0.3");
  await setJob(page, first, { status: "failed", stage: null, message: "Não foi possível baixar o vídeo. Se o YouTube mudou, use Atualizar yt-dlp em Ajustes." });
  await expect(jobs).toContainText("Use Atualizar yt-dlp em Ajustes.", { ignoreCase: true });
  await jobs.getByRole("button", { name: "Tentar de novo: Manhã Inventada" }).click();
  await expect(jobs).toContainText("Esperando o preparo");
  await expectAccessible(page, "Biblioteca com preparos");

  // A ready YouTube song: badge in the library, source and clip links on its page (opened by the opener).
  await setJob(page, first, { status: "ready", songId: "yt1" });
  await expect(jobs.getByRole("listitem")).toHaveCount(1);
  const item = page.getByRole("listitem").filter({ has: page.getByRole("button", { name: "Detalhes de Manhã Inventada" }) });
  await expect(item.getByText("YouTube", { exact: true })).toBeVisible();
  await item.getByRole("button", { name: "Detalhes de Manhã Inventada" }).click();
  await page.getByRole("link", { name: "https://www.youtube.com/watch?v=clipoficia2" }).click();
  expect((await ipcCalls(page, "plugin:opener|open_url")).at(-1)?.args).toMatchObject({ url: "https://www.youtube.com/watch?v=clipoficia2" });
  await expect(page.getByRole("link", { name: "https://www.youtube.com/watch?v=karaokekar2" })).toBeVisible();
  expect(pageErrors).toEqual([]);
});

test("biblioteca: sem as ferramentas, o diálogo leva a Ajustes → YouTube com foco na seção", async ({ page }) => {
  await installFakeBackend(page, []);
  await mockTauri(page, fullSpec());
  await page.goto("/");
  await nav(page, "Biblioteca");
  await page.getByRole("button", { name: "Adicionar do YouTube" }).click();
  await page.getByRole("button", { name: "Abrir Ajustes → YouTube" }).click();
  await expect(page.getByRole("heading", { level: 2, name: "YouTube" })).toBeFocused();
});
