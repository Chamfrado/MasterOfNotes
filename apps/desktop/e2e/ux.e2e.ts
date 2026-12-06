// T-022-05 (SPEC-022): UX polish from the first-use review (docs/testing/ux-review-v0.4.md), P1 items, against the
// test-only fake. Keyboard focus and axe here; the logic is in the Vitest suites. Invented titles (Law 19).
import { expect, test, type Page } from "@playwright/test";
import { expectAccessible } from "./axe";
import { installFakeBackend } from "./fake-backend";
import { competitiveSettings, fullSpec, nav, settings, songs } from "./fixtures";
import { ipcCalls, mockTauri, useSyntheticVideo } from "./tauri-mock";
import type { CalibrationIssue } from "../src/lib/ipc";

async function open(page: Page, spec = fullSpec({ get_settings: { ok: competitiveSettings } })) {
  await installFakeBackend(page, [80]);
  const tracker = await mockTauri(page, spec);
  await page.goto("/");
  return tracker;
}

test("UX-01: a Preparação tem três passos em ordem, e cada um diz o que falta", async ({ page }) => {
  const unchecked = songs.filter((s) => s.referenceStatus !== "validated");
  const { pageErrors } = await open(
    page,
    fullSpec({ list_songs: { ok: unchecked }, get_settings: { ok: { ...settings("C:/Karaoke"), noiseFloorDbfs: -60, leakCheck: null } } }),
  );
  const steps = page.getByRole("region", { name: "Preparação" }).getByRole("listitem");
  await expect(steps.getByRole("heading")).toHaveText(["Biblioteca (pronto)", "Uma música com referência (pendente)", "Microfone (pendente)"]);
  await expect(steps.nth(1)).toContainText("Escolha uma música na biblioteca e prepare a referência dela.");
  await expect(steps.nth(2)).toContainText("Falta o teste de vazamento, obrigatório para valer ranking.");
  await expectAccessible(page, "Início → Preparação em três passos");
  await steps.nth(2).getByRole("button", { name: "Fazer o teste" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Microfone" })).toBeVisible();
  expect(pageErrors).toEqual([]);
});

test("UX-02/UX-03: aviso de 'sem referência' antes de começar; Esc no meio pergunta, com 'Continuar cantando' em foco", async ({ page }) => {
  test.setTimeout(60_000);
  const { pageErrors } = await open(page);
  await useSyntheticVideo(page, 20_000);
  await nav(page, "Biblioteca");
  await page.getByRole("button", { name: "Detalhes de Canção da Manhã" }).click(); // no reference
  await page.getByRole("button", { name: "Cantar", exact: true }).click();
  await expect(page.getByText("Esta música ainda não tem referência: você canta, mas não ganha nota.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Preparar referência" })).toBeVisible();
  const start = page.getByRole("button", { name: "Começar como treino" });
  await expect(start).toBeFocused();
  await expectAccessible(page, "Começar sem referência");
  await start.click();
  await expect(page.getByRole("button", { name: /Pausar/ })).toBeVisible({ timeout: 10_000 });

  await page.keyboard.press("Escape");
  const dialog = page.getByRole("dialog", { name: "Sair sem salvar?" });
  await expect(dialog.getByRole("button", { name: "Continuar cantando" })).toBeFocused();
  await expect(page.getByRole("heading", { level: 1, name: "Biblioteca" })).toHaveCount(0); // still singing
  await expectAccessible(page, "Sair sem salvar?");
  await page.keyboard.press("Escape"); // Esc on the dialog = keep singing
  await expect(dialog).toBeHidden();
  await expect(page.getByRole("button", { name: /Pausar/ })).toBeVisible();
  await page.keyboard.press("Escape");
  await dialog.getByRole("button", { name: "Sair sem salvar" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Canção da Manhã" })).toBeVisible();
  expect(pageErrors).toEqual([]);
});

test("UX-04/UX-06: referência vazia com três escolhas (a automática primeiro); sem modelo, o cartão explica no lugar", async ({ page }) => {
  const { pageErrors } = await open(page);
  await nav(page, "Biblioteca");
  await page.getByRole("button", { name: "Referência de Canção da Manhã" }).click();
  await expect(page.getByRole("heading", { name: "Sem referência" })).toBeVisible();
  await page.keyboard.press("Tab"); // the first stop is the recommended way, not "Cantar"
  await expect(page.getByRole("button", { name: "Instalar o modelo" })).toBeFocused();
  await expect(page.getByText(/^Para gerar, o app precisa de um modelo de separação de voz \(([\d,.]+ MB, )?uma vez só\)\.$/)).toBeVisible();
  await expect(page.getByText(/mon-melody/)).toHaveCount(0);
  await expectAccessible(page, "Referência vazia: três escolhas");
  await page.getByRole("button", { name: "Instalar o modelo" }).click();
  const card = page.getByRole("heading", { level: 2, name: "Referência automática" }).locator("..");
  await expect(card.getByText(/^[1-4]\. /)).toHaveCount(4);
  await expect(card.getByText(/SHA-256/)).toBeHidden(); // inside "Detalhes técnicos"
  await expect(card.getByText("Marque o aceite no passo 3 para escolher o arquivo.")).toBeVisible();
  await expectAccessible(page, "Ajustes → Referência automática em passos");
  expect(pageErrors).toEqual([]);
});

test("T-022-30: apagar as notas de um trecho na revisão, com confirmação e desfazer; salvar não mexe no atraso", async ({ page }) => {
  test.setTimeout(60_000);
  const notes = [1000, 2000, 3000, 4000, 5000].map((startMs, i) => ({ startMs, durMs: 500, midi: 60 + i, lyric: null }));
  await installFakeBackend(page, [], { references: [{ id: 5, songId: "a1", source: "extracted", status: "experimental", revision: 1, offsetMs: 0, notes }] });
  const { pageErrors } = await mockTauri(page, fullSpec());
  await page.goto("/");
  await useSyntheticVideo(page, 8_000);
  await nav(page, "Biblioteca");
  await page.getByRole("button", { name: "Referência de Canção da Manhã" }).click();
  const section = page.getByRole("region", { name: "Apagar notas de um trecho" });
  await expect(section).toBeVisible();
  const at = (s: number) => page.getByLabel("Vídeo de Canção da Manhã").evaluate((v: HTMLVideoElement, t) => (v.currentTime = t), s);

  // By keyboard: mark the start and the end at the video's current time.
  await at(1.8);
  await section.getByRole("button", { name: "Marcar início" }).focus();
  await page.keyboard.press("Enter");
  await at(3.6);
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  await expect(section.getByText("Início 0:01 · fim 0:03")).toBeVisible();
  await section.getByRole("button", { name: "Apagar notas deste trecho" }).click();
  const dialog = page.getByRole("dialog", { name: "Apagar 2 notas entre 0:01 e 0:03?" });
  await expect(dialog.getByRole("button", { name: "Cancelar" })).toBeFocused();
  await expectAccessible(page, "Apagar notas de um trecho");
  await dialog.getByRole("button", { name: "Apagar" }).click();
  await expect(page.getByText(/2 notas apagadas, ainda não\s+salvas\. Sobram 3\./)).toBeVisible();
  await page.getByRole("button", { name: "Desfazer" }).click();
  await expect(page.getByText(/notas apagadas/)).toHaveCount(0);

  // Again, and save: Rust gets the 3 notes left; the delay stays; the reference stays "a conferir".
  await at(1.8);
  await section.getByRole("button", { name: "Marcar início" }).click();
  await at(3.6);
  await section.getByRole("button", { name: "Marcar fim" }).click();
  await section.getByRole("button", { name: "Apagar notas deste trecho" }).click();
  await page.getByRole("dialog", { name: /^Apagar 2 notas/ }).getByRole("button", { name: "Apagar" }).click();
  await page.getByRole("button", { name: "Salvar notas" }).click();
  await expect(page.getByText("Notas salvas. Confira e valide de novo.")).toBeVisible();
  const [call] = await ipcCalls(page, "set_reference_notes");
  expect((call.args as { notes: { startMs: number }[] }).notes.map((n) => n.startMs)).toEqual([1000, 4000, 5000]);
  expect(await ipcCalls(page, "set_reference_offset")).toEqual([]);
  await expect(page.getByText("Referência a conferir")).toBeVisible();
  expect(pageErrors).toEqual([]);
});

// The fake's set_reference_notes must refuse and keep what reference.rs set_notes refuses and keeps (review of T-022-30).
test("T-022-30: set_reference_notes como o Rust: recusa fora de ordem e sobreposição, mesmas notas não mudam nada", async ({ page }) => {
  const notes = [1000, 2000, 3000].map((startMs, i) => ({ startMs, durMs: 500, midi: 60 + i, lyric: null }));
  const old = { id: 4, songId: "a1", source: "extracted" as const, status: "validated" as const, revision: 1, offsetMs: 0, notes };
  await installFakeBackend(page, [], { references: [old, { ...old, id: 5, revision: 2 }] }); // 5 replaced 4
  await mockTauri(page, fullSpec());
  await page.goto("/");
  const save = (referenceId: number, ns: typeof notes) =>
    page.evaluate(
      ([id, n]) =>
        (window as unknown as { __TAURI_INTERNALS__: { invoke: (c: string, a: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__
          .invoke("set_reference_notes", { referenceId: id, notes: n })
          .catch((e: unknown) => e),
      [referenceId, ns] as const,
    );
  const [a, b, c] = notes;
  expect(await save(5, [b, a, c])).toEqual({ code: "invalid_reference", message: "As notas precisam estar em ordem e sem se sobrepor (notas nº 1 e 2)." });
  expect(await save(5, [a, b, { ...c, startMs: 2400 }])).toEqual({
    code: "invalid_reference",
    message: "As notas precisam estar em ordem e sem se sobrepor (notas nº 2 e 3).",
  });
  expect(await save(5, [a, b, { ...c, midi: 120 }])).toEqual({
    code: "invalid_reference",
    message: "A referência editada não é válida: nota nº 3: altura MIDI 120 fora da faixa 24–108.",
  });
  expect(await save(4, notes)).toMatchObject({ code: "invalid_input" });
  expect(await save(5, notes)).toMatchObject({ revision: 2, status: "validated" }); // same notes: no-op
  expect(await save(5, [a, b, { ...c, startMs: 2500 }])).toMatchObject({ revision: 3, status: "experimental" }); // touching is fine
});

// T-022-45: the fake's check_voice follows contracts §4 (3–10 s; issues from the test's options, none by default).
for (const voiceIssues of [undefined, ["tooQuiet"]] satisfies (CalibrationIssue[] | undefined)[]) {
  test(`T-022-45: check_voice valida a duração e devolve ${JSON.stringify(voiceIssues ?? [])}`, async ({ page }) => {
    await installFakeBackend(page, [], { voiceIssues });
    await mockTauri(page, fullSpec());
    await page.goto("/");
    const check = (seconds: number) =>
      page.evaluate(
        (s) =>
          (window as unknown as { __TAURI_INTERNALS__: { invoke: (c: string, a: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__
            .invoke("check_voice", { deviceId: null, seconds: s })
            .catch((e: unknown) => e),
        seconds,
      );
    expect(await check(2)).toMatchObject({ code: "invalid_input" });
    expect(await check(11)).toMatchObject({ code: "invalid_input" });
    expect(await check(3)).toEqual(voiceIssues ?? []);
    expect(await check(10)).toEqual(voiceIssues ?? []);
  });
}
