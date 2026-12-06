// T-018-13 (SPEC-018/019): lyrics scoring UI end to end against the stateful test-only fake (e2e/fake-backend.ts).
// Invented lyrics, titles and example.org links (Law 19).
import { expect, test, type Page } from "@playwright/test";
import type { LyricLine, SongLyrics } from "../src/lib/ipc";
import { expectAccessible } from "./axe";
import { installFakeBackend, knownModel, knownSpeechModel, releaseLyricsAnalysis } from "./fake-backend";
import { competitiveSettings, fullSpec, nav, song, songs } from "./fixtures";
import { ipcCalls, mockTauri, useSyntheticVideo, withIpc } from "./tauri-mock";

const lines: LyricLine[] = [
  { startMs: 12_000, endMs: 15_000, text: "Luz de vela no quintal" },
  { startMs: 75_500, endMs: 78_000, text: "O vento leva a canção" },
];
const speechModel = { id: knownSpeechModel.id, name: knownSpeechModel.name, acceptedMs: Date.UTC(2026, 11, 5, 12) };
const separationModel = { id: knownModel.id, name: knownModel.name, acceptedMs: 0 };
const validated = (songId: string): SongLyrics => ({
  id: 1,
  songId,
  source: "manual",
  language: "pt",
  lines,
  status: "validated",
  revision: 1,
  active: true,
  offsetConfidence: null,
  sourceRef: null,
  createdMs: 0,
});

const card = (page: Page, title: string) => page.locator("div").filter({ has: page.getByRole("heading", { level: 2, name: title, exact: true }) }).last();
const openSong = async (page: Page, title: string) => {
  await nav(page, "Biblioteca");
  await page.getByRole("button", { name: `Detalhes de ${title}` }).click();
  await expect(page.getByRole("heading", { level: 1, name: title })).toBeVisible();
};

test("ajustes: modo, aceite do LRCLIB, privacidade, modelo de fala com progresso; tudo persiste", async ({ page }) => {
  await installFakeBackend(page, [], { lyricsStepMs: 300 });
  const { pageErrors } = await mockTauri(page, fullSpec({ "plugin:opener|open_url": { ok: null } }));
  await page.goto("/");
  await nav(page, "Ajustes");
  const lyrics = card(page, "Pontuação pela letra");
  await expect(lyrics.getByRole("radio", { name: /Desligado/ })).toBeChecked();
  await expect(lyrics.getByText("Exige o teste de vazamento aprovado.")).toBeVisible();
  await lyrics.getByRole("radio", { name: /Nota combinada/ }).check();
  await expect(lyrics.getByText("Sem o modelo de fala, as músicas continuam valendo só pela afinação.", { exact: false })).toBeVisible();
  await lyrics.getByRole("switch", { name: /Buscar letras na internet/ }).check();
  await expect(lyrics.getByText(/Só o título, o artista e a duração da música saem do seu PC/)).toBeVisible();
  await expect(lyrics.getByText(/sua voz fica só na memória do PC até o fim da música/)).toContainText("A voz não é gravada");
  expect((await ipcCalls(page, "update_settings")).map((c) => c.args)).toEqual([{ patch: { lyricsScoring: "combined" } }, { patch: { lyricsOnline: true } }]);

  const models = lyrics.getByRole("list", { name: "Modelos de fala" });
  await expect(models).toContainText("Fala Exemplo Base · 144 MB");
  await expect(models).toContainText("Licença: MIT");
  await models.getByRole("link", { name: /example.org\/fala-exemplo/ }).click();
  expect((await ipcCalls(page, "plugin:opener|open_url")).at(-1)?.args).toMatchObject({ url: "https://example.org/fala-exemplo" });
  await expectAccessible(page, "Ajustes → Pontuação da letra");

  const install = lyrics.getByRole("button", { name: "Instalar modelo de fala" });
  await expect(install).toBeDisabled();
  await lyrics.getByRole("checkbox", { name: /Aceito a licença do modelo de fala/ }).check();
  await install.click();
  await expect(lyrics.getByRole("progressbar", { name: "Download do modelo de fala" })).toBeVisible();
  await expect(lyrics.getByText("· instalado em 05/12/2026")).toBeVisible();
  await expect(lyrics.getByText(/Sem o modelo de fala/)).toHaveCount(0);

  // Reopening the app keeps everything (Rust persists settings).
  await page.reload();
  await nav(page, "Ajustes");
  await expect(lyrics.getByRole("radio", { name: /Nota combinada/ })).toBeChecked();
  await expect(lyrics.getByRole("switch", { name: /Buscar letras na internet/ })).toBeChecked();
  await lyrics.getByRole("button", { name: "Remover modelo de fala" }).click();
  await expect(lyrics.getByRole("button", { name: "Instalar modelo de fala" })).toBeDisabled();
  expect(pageErrors).toEqual([]);
});

test("página da música: buscar (pede o aceite), música errada?, aviso de tempo, ajustar, validar, editar, trocar a ativa e gerar da voz", async ({ page }) => {
  test.setTimeout(60_000);
  await installFakeBackend(page, [], {
    lrclib: [{ title: "Pôr do Sol em Óculos", lines, confidence: 0.3 }],
    speechModel,
    separationModel,
    lyricsStepMs: 400,
  });
  const { pageErrors } = await mockTauri(page, fullSpec());
  await page.goto("/");
  await useSyntheticVideo(page, 800, true); // "Gerar da voz" decodes the video's audio, like the automatic reference
  await openSong(page, "Pôr do Sol em Óculos");
  const letra = page.getByRole("region", { name: "Letra", exact: true });
  await expect(letra.getByText(/Esta música ainda não tem letra/)).toBeVisible();
  await expect(letra.getByRole("button", { name: "Legendas do YouTube" })).toHaveCount(0); // local song

  // Without the consent, the search sends to Ajustes.
  await letra.getByRole("button", { name: "Buscar letra" }).click();
  let dialog = page.getByRole("dialog", { name: "Buscar letra" });
  await expect(dialog).toContainText('ligue "Buscar letras na internet" em Ajustes');
  await expectAccessible(page, "Buscar letra sem aceite");
  await dialog.getByRole("button", { name: "Abrir Ajustes" }).click();
  await expect(page.getByRole("heading", { name: "Pontuação pela letra" })).toBeFocused();
  await card(page, "Pontuação pela letra").getByRole("switch", { name: /Buscar letras na internet/ }).check();
  await page.keyboard.press("Escape"); // back to the song

  // A wrong title finds nothing; the corrected one finds the lyrics (timing to check).
  await letra.getByRole("button", { name: "Buscar letra" }).click();
  dialog = page.getByRole("dialog", { name: "Buscar letra" });
  await dialog.getByRole("textbox", { name: "Título" }).fill("Pôr do Sol");
  await dialog.getByRole("button", { name: "Buscar" }).click();
  await expect(page.getByText("Nenhuma letra encontrada. Confira o título e o artista.")).toBeVisible();
  await letra.getByRole("button", { name: "Buscar letra" }).click();
  await dialog.getByRole("textbox", { name: "Título" }).fill("Pôr do Sol em Óculos");
  await expect(dialog.getByRole("textbox", { name: "Artista" })).toHaveValue("Zé Mirante");
  await dialog.getByRole("button", { name: "Buscar" }).click();
  await expect(dialog).toBeHidden();
  expect((await ipcCalls(page, "find_lyrics")).at(-1)?.args).toEqual({ songId: "c3", title: "Pôr do Sol em Óculos", artist: "Zé Mirante" });
  const shown = letra.getByRole("list", { name: "Letra de Pôr do Sol em Óculos" });
  await expect(shown.getByRole("listitem")).toHaveText(["0:12Luz de vela no quintal", "1:15O vento leva a canção"]);
  await expect(letra.getByText(/Fonte: LRCLIB \(internet\)/)).toBeVisible();
  await expect(letra.getByText("Experimental", { exact: true })).toBeVisible();
  await expect(letra.getByRole("note")).toContainText("Confira o tempo da letra.");
  await expect(letra.getByRole("button", { name: "Música errada?" })).toBeVisible();
  await expectAccessible(page, "Página da música → Letra");

  // Ajustar tempo ± ms.
  await letra.getByRole("spinbutton", { name: "Ajustar tempo (ms)" }).fill("500");
  await letra.getByRole("button", { name: "Atrasar a letra" }).click();
  await expect(shown.getByRole("listitem").last()).toHaveText("1:16O vento leva a canção");
  expect((await ipcCalls(page, "shift_lyrics")).at(-1)?.args).toMatchObject({ deltaMs: 500 });

  // Validar.
  await letra.getByRole("button", { name: "Validar letra" }).click();
  await expect(letra.getByText("Validada", { exact: true })).toBeVisible();
  await expect(letra.getByRole("note")).toHaveCount(0); // checked by the user: no more timing warning
  await expect(letra.getByRole("button", { name: "Validar letra" })).toHaveCount(0);

  // Editar: a new version (manual), the previous one stays in the list and can be made active again.
  await letra.getByRole("button", { name: "Editar" }).click();
  dialog = page.getByRole("dialog", { name: "Editar letra" });
  await expect(dialog.getByRole("textbox", { name: "Letra" })).toHaveValue("Luz de vela no quintal\nO vento leva a canção");
  await expectAccessible(page, "Editar letra");
  await dialog.getByRole("textbox", { name: "Letra" }).press("End");
  await dialog.getByRole("textbox", { name: "Letra" }).pressSequentially("\nChuva fina no portão");
  await dialog.getByRole("button", { name: "Salvar" }).click();
  await expect(shown.getByRole("listitem")).toHaveCount(3);
  await expect(letra.getByText(/Fonte: Colada ou editada por você/)).toBeVisible();
  await letra.getByText("Outras versões (1)").click();
  await letra.getByRole("button", { name: "Usar esta" }).click();
  await expect(letra.getByText(/Fonte: LRCLIB/)).toBeVisible();

  // Gerar da voz: same audio upload as the automatic reference; with other sources, it is kept as another version.
  await letra.getByRole("button", { name: "Gerar da voz" }).click();
  await expect(letra.getByText("Reconhecendo as palavras…")).toBeVisible();
  await expect(page.getByText("Letra gerada da voz da música. Confira o texto e o tempo.")).toBeVisible({ timeout: 15_000 });
  expect((await ipcCalls(page, "upload_song_audio")).at(-1)?.options).toEqual({ headers: { "song-id": "c3" } });
  await expect(letra.getByText("Outras versões (2)")).toBeVisible();
  expect(pageErrors).toEqual([]);
});

test("música do YouTube: legendas do vídeo viram a letra", async ({ page }) => {
  const yt = song("yt1", "Rua Inventada", "Banda Exemplo", { referenceStatus: "validated", sourceUrl: "https://www.youtube.com/watch?v=karaokekar1" });
  await installFakeBackend(page, [], { captions: lines });
  const { pageErrors } = await mockTauri(page, fullSpec({ list_songs: { ok: [...songs, yt] } }));
  await page.goto("/");
  await openSong(page, "Rua Inventada");
  const letra = page.getByRole("region", { name: "Letra", exact: true });
  await expect(letra.getByRole("button", { name: "Gerar da voz" })).toHaveCount(0); // instrumental-only file after preparation
  await letra.getByRole("button", { name: "Legendas do YouTube" }).click();
  await expect(page.getByText("Legendas do YouTube carregadas como letra.")).toBeVisible();
  await expect(letra.getByText(/Fonte: Legendas do YouTube/)).toBeVisible();
  await expect(letra.getByRole("note")).toHaveCount(0); // video time: no timing warning
  expect(pageErrors).toEqual([]);
});

test("fila no modo letra: selo no Player, 'Analisando a letra…' com progresso, só então o resultado e 'Voltar para a fila'; ranking pelo modo", async ({ page }) => {
  test.setTimeout(90_000);
  // The analysis is held until the checks below are done: under load they outlasted a timed one.
  await installFakeBackend(page, [80], { lyrics: [validated("c3")], lyricsScoring: "combined", speechModel, lyricsStepMs: 50, lyricsHold: true });
  const { pageErrors } = await mockTauri(page, fullSpec({ get_settings: { ok: competitiveSettings } }));
  await page.goto("/");
  await useSyntheticVideo(page);
  await nav(page, "Fila");
  await page.getByLabel("Quem vai cantar").fill("Ana");
  await page.getByLabel("Buscar na biblioteca").fill("sol");
  await page.getByRole("button", { name: "Adicionar Pôr do Sol em Óculos" }).click();
  await page.getByRole("button", { name: /^Cantar/ }).click();
  await page.getByRole("button", { name: /^Começar/ }).click();
  await expect(page.getByText("Modo letra", { exact: true })).toBeVisible({ timeout: 10_000 });

  const analyzing = page.getByRole("heading", { name: "Analisando a letra…" });
  await expect(analyzing).toBeVisible({ timeout: 15_000 });
  await expect(page.getByRole("progressbar", { name: "Análise da letra" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Voltar para a fila" })).toHaveCount(0);
  await expectAccessible(page, "Analisando a letra");
  await page.keyboard.press("Escape"); // must not leave mid-analysis
  await expect(analyzing).toBeVisible();
  await releaseLyricsAnalysis(page);

  await expect(page.getByRole("heading", { level: 1, name: "Resultado" })).toBeVisible({ timeout: 15_000 });
  // Fake recognition: the 2nd line misses its last word → 9 of 10 words; 0.7 × 80 + 30 × 0.9 = 83.
  await expect(page.getByRole("heading", { name: "Letra: 9 de 10 palavras (90%)" })).toBeVisible();
  await expect(page.getByText("Nota combinada: 70% de 80 (afinação) + 30% de 90% (letra) = 83.")).toBeVisible();
  await page.getByText("Ver linha por linha").click();
  await expect(page.getByText("Faltou: canção")).toBeVisible();
  await expectAccessible(page, "Resultado com letra");

  await page.getByRole("button", { name: "Ver ranking" }).click();
  await expect(page.getByLabel("Pontuação")).toHaveValue("combined");
  expect((await ipcCalls(page, "get_leaderboard")).at(-1)?.args).toMatchObject({ songId: "c3", lyricsMode: "combined" });
  await page.getByLabel("Pontuação").selectOption("off");
  await expect.poll(async () => (await ipcCalls(page, "get_leaderboard")).at(-1)?.args).toMatchObject({ lyricsMode: "off" });
  await expectAccessible(page, "Ranking por modo");
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Voltar para a fila" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Fila" })).toBeVisible();
  expect(pageErrors).toEqual([]);
});

test("análise da letra falha: grava só afinação, com o motivo no resultado", async ({ page }) => {
  test.setTimeout(60_000);
  const reason = "Não deu para analisar a letra; esta vez valeu só a afinação.";
  await installFakeBackend(page, [72], { lyrics: [validated("c3")], lyricsScoring: "gate", speechModel, lyricsFailure: reason, lyricsStepMs: 50 });
  const { pageErrors } = await mockTauri(page, fullSpec({ get_settings: { ok: competitiveSettings } }));
  await page.goto("/");
  await useSyntheticVideo(page);
  await openSong(page, "Pôr do Sol em Óculos");
  await page.getByRole("button", { name: "Cantar", exact: true }).click();
  await page.getByRole("button", { name: "Começar", exact: true }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Resultado" })).toBeVisible({ timeout: 15_000 });
  await expect(page.getByRole("note")).toHaveText(reason);
  await expect(page.getByLabel("72 pontos")).toBeVisible();
  await expect(page.getByRole("heading", { name: /^Letra:/ })).toHaveCount(0);
  expect(pageErrors).toEqual([]);
});

test("pular a análise da letra: grava só afinação, com o motivo no resultado", async ({ page }) => {
  test.setTimeout(60_000);
  await installFakeBackend(page, [68], { lyrics: [validated("c3")], lyricsScoring: "gate", speechModel, lyricsStepMs: 3000 });
  const { pageErrors } = await mockTauri(page, fullSpec({ get_settings: { ok: competitiveSettings } }));
  await page.goto("/");
  await useSyntheticVideo(page);
  await openSong(page, "Pôr do Sol em Óculos");
  await page.getByRole("button", { name: "Cantar", exact: true }).click();
  await page.getByRole("button", { name: "Começar", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Analisando a letra…" })).toBeVisible({ timeout: 15_000 });
  await expectAccessible(page, "Análise da letra");
  await page.getByRole("button", { name: "Pular análise da letra" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Resultado" })).toBeVisible({ timeout: 10_000 });
  await expect(page.getByRole("note")).toHaveText("A análise da letra foi cancelada: a apresentação foi gravada só com a nota de afinação.");
  await expect(page.getByLabel("68 pontos")).toBeVisible();
  await expect(page.getByRole("heading", { name: /^Letra:/ })).toHaveCount(0);
  expect(pageErrors).toEqual([]);
});

test("sem o teste de vazamento aprovado: modo letra desligado nesta execução, com o motivo no Player", async ({ page }) => {
  test.setTimeout(60_000);
  await installFakeBackend(page, [64], { lyrics: [validated("c3")], lyricsScoring: "combined", speechModel, lyricsStepMs: 50 });
  const { pageErrors } = await mockTauri(page, fullSpec()); // default settings: no leak check
  await page.goto("/");
  await useSyntheticVideo(page);
  await openSong(page, "Pôr do Sol em Óculos");
  await page.getByRole("button", { name: "Cantar", exact: true }).click();
  await page.getByRole("button", { name: "Começar como treino" }).click();
  await expect(page.getByText("Faça o teste de vazamento na tela Microfone para pontuar pela letra.")).toBeVisible({ timeout: 10_000 });
  await expect(page.getByText("Modo letra", { exact: true })).toHaveCount(0);
  expect((await ipcCalls(page, "start_performance")).length).toBe(1);
  await expect(page.getByRole("heading", { level: 1, name: "Resultado" })).toBeVisible({ timeout: 15_000 });
  await expect(page.getByRole("heading", { name: "Analisando a letra…" })).toHaveCount(0);
  await expect(page.getByRole("heading", { name: /^Letra:/ })).toHaveCount(0);

  // Order of the reasons (live.rs resolve_lyrics): the leak check comes before "no active lyrics".
  const noLyrics = await withIpc(
    page,
    async (ipc, songId) => {
      const started = await ipc.startPerformance({ songId, roundId: null, participantId: null }, () => {});
      await ipc.abortPerformance();
      return started;
    },
    "a1",
  );
  expect(noLyrics).toMatchObject({ lyricsMode: "off", lyricsReason: "Faça o teste de vazamento na tela Microfone para pontuar pela letra." });
  expect(pageErrors).toEqual([]);
});

test("letra não validada: conta a letra mas é treino, fora do ranking com letra; depois de Validar, compete", async ({ page }) => {
  test.setTimeout(90_000);
  const reason = "A letra desta música ainda não foi validada: a apresentação é só treino.";
  await installFakeBackend(page, [80, 90], { lyrics: [{ ...validated("c3"), status: "experimental" }], lyricsScoring: "combined", speechModel, lyricsStepMs: 50 });
  const { pageErrors } = await mockTauri(page, fullSpec({ get_settings: { ok: competitiveSettings } }));
  await page.goto("/");
  await useSyntheticVideo(page);
  await openSong(page, "Pôr do Sol em Óculos");
  const ranking = page.getByRole("table", { name: "Ranking de Pôr do Sol em Óculos" });

  // 1st run: lyrics scored, but training (live.rs REASON_LYRICS_UNVALIDATED).
  await page.getByRole("button", { name: "Cantar", exact: true }).click();
  await page.getByRole("button", { name: "Começar", exact: true }).click();
  await expect(page.getByText(reason)).toBeVisible({ timeout: 10_000 });
  await expect(page.getByText("Modo letra", { exact: true })).toBeVisible();
  await expect(page.getByRole("heading", { level: 1, name: "Resultado" })).toBeVisible({ timeout: 15_000 });
  await expect(page.getByText(reason)).toHaveCount(1);
  await expect(page.getByText("Treino — fora do ranking")).toBeVisible();
  await expect(page.getByRole("heading", { name: "Letra: 9 de 10 palavras (90%)" })).toBeVisible();
  await page.getByRole("button", { name: "Ver ranking" }).click();
  await expect(page.getByLabel("Pontuação")).toHaveValue("combined");
  await expect(page.getByText("Ninguém pontuou nesta música ainda. Seja o primeiro!")).toBeVisible();
  await page.keyboard.press("Escape"); // → Resultado
  await page.keyboard.press("Escape"); // → página da música

  // Validar → the next run competes and enters the "Combinada" ranking.
  await page.getByRole("region", { name: "Letra", exact: true }).getByRole("button", { name: "Validar letra" }).click();
  await expect(page.getByText("Letra validada.")).toBeVisible();
  await page.getByRole("button", { name: "Cantar", exact: true }).click();
  await page.getByRole("button", { name: "Começar", exact: true }).click();
  await expect(page.getByText("Modo letra", { exact: true })).toBeVisible({ timeout: 10_000 });
  await expect(page.getByText(reason)).toHaveCount(0);
  await expect(page.getByRole("heading", { level: 1, name: "Resultado" })).toBeVisible({ timeout: 15_000 });
  await expect(page.getByText("Treino — fora do ranking")).toHaveCount(0);
  await expect(page.getByLabel("90 pontos")).toBeVisible(); // 0,7 × 90 + 30 × 0,9
  await page.getByRole("button", { name: "Ver ranking" }).click();
  await expect(ranking.getByRole("row")).toHaveCount(2); // header + the validated run only
  await expect(ranking.getByRole("row").nth(1)).toContainText("Anônimo90");
  expect(pageErrors).toEqual([]);
});
