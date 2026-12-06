// T-017-02: the phone page (mobile.html) against a test-only /api stand-in (page.route), at 320 px (SPEC-017 R4/R7/R8).
// The real server (lan.rs) and its limits are tested in Rust; here only the page. Invented names and titles (Law 19).
import { expect, test, type Page, type Route } from "@playwright/test";
import { expectAccessible } from "./axe";
import type { AddToQueue, QueueItem, SongJob, YoutubeResult } from "../src/lib/ipc";

const TOKEN = "0123456789abcdef0123456789abcdef";
const karaoke: YoutubeResult = { videoId: "karaokekar3", url: "https://www.youtube.com/watch?v=karaokekar3", title: "Noite Inventada Karaokê", channel: null, durationS: 180, looksKaraoke: true };
const clip: YoutubeResult = { videoId: "clipoficia3", url: "https://www.youtube.com/watch?v=clipoficia3", title: "Noite Inventada (Clipe Oficial)", channel: "Banda Exemplo", durationS: 185, looksKaraoke: false };
const needsClip: SongJob = { id: 7, sourceUrl: "https://www.youtube.com/watch?v=karaokeold1", originalUrl: null, title: "Chuva Antiga Karaokê", status: "needsOriginal", stage: null, fraction: 0, songId: "s7", message: null };
const base = (over: Partial<QueueItem>): QueueItem => ({ id: 1, position: 1, singerName: "Lia", participantId: 1, songId: "s1", title: "Canção da Manhã", status: "queued", job: null, playable: true, referenceStatus: "validated", roundId: null, score: null, ...over });

interface Api {
  items: QueueItem[];
  youtubeAvailable: boolean;
  posts: { path: string; body: unknown }[];
  auth: string[];
  /** Next POST /api/queue reply, when it must fail. */
  failAdd?: { status: number; code: string; message: string };
}

/** Serves /api like contracts.md §5; records POST bodies and Authorization headers. */
async function serveApi(page: Page, api: Api) {
  await page.route("**/api/**", async (route: Route) => {
    const req = route.request();
    const url = new URL(req.url());
    api.auth.push(req.headers().authorization ?? "");
    if (req.headers().authorization !== `Bearer ${TOKEN}`) return route.fulfill({ status: 401, body: "" });
    const json = (body: unknown, status = 200) => route.fulfill({ status, contentType: "application/json", body: JSON.stringify(body) });
    const state = () => ({ sessionId: 1, items: api.items, scoreboard: [], youtubeAvailable: api.youtubeAvailable });
    if (req.method() === "GET" && url.pathname === "/api/state") return json(state());
    if (req.method() === "GET" && url.pathname === "/api/library")
      return json([{ id: "s2", title: "Estrela Cadente", artist: "Banda Aurora", referenceStatus: "validated" }].filter((s) => s.title.toLowerCase().includes(url.searchParams.get("q") ?? "")));
    if (req.method() === "GET" && url.pathname === "/api/search") return json(/clipe oficial/.test(url.searchParams.get("q") ?? "") ? [clip] : [karaoke]);
    if (req.method() === "GET" && url.pathname === `/api/jobs/${needsClip.id}/suggestions`) return json([clip]);
    if (req.method() === "POST") {
      const body: unknown = req.postDataJSON();
      api.posts.push({ path: url.pathname, body });
      if (url.pathname === "/api/queue") {
        if (api.failAdd) return json({ code: api.failAdd.code, message: api.failAdd.message }, api.failAdd.status);
        const a = body as AddToQueue;
        api.items.push(base({ id: api.items.length + 10, position: api.items.length + 10, singerName: a.singer, title: a.songId ? "Estrela Cadente" : karaoke.title, playable: !!a.songId }));
        return json(state(), 201);
      }
      if (url.pathname === `/api/jobs/${needsClip.id}/original`) {
        api.items = api.items.map((i) => (i.job?.id === needsClip.id ? { ...i, job: { ...needsClip, status: "waiting", originalUrl: (body as { url: string }).url } } : i));
        return json({ ...needsClip, status: "waiting" });
      }
    }
    return json({ code: "not_found", message: "Não encontrado." }, 404);
  });
}

const freshApi = (): Api => ({
  items: [base({ status: "playing" }), base({ id: 2, position: 2, singerName: "Rui", title: "Chuva Antiga Karaokê", job: needsClip })],
  youtubeAvailable: true,
  posts: [],
  auth: [],
});

test.use({ viewport: { width: 320, height: 640 }, hasTouch: true });

test("celular: entra pelo QR, vê a fila, adiciona da biblioteca e um karaokê com clipe, escolhe clipe de um item; 320 px e alvos de 44 px", async ({ page }) => {
  const api = freshApi();
  await serveApi(page, api);
  const tauriRequests: string[] = [];
  page.on("request", (r) => /tauri/i.test(r.url()) && tauriRequests.push(r.url()));
  const pageErrors: string[] = [];
  page.on("pageerror", (e) => pageErrors.push(e.message));

  await page.goto(`/mobile.html?t=${TOKEN}`);
  await expect(page.getByRole("heading", { level: 1, name: "Fila do karaokê" })).toBeVisible();
  await expect(page.getByText("Cantando agora")).toBeVisible();
  await expect(page.getByRole("list", { name: /Na fila/ })).toContainText("Rui canta Chuva Antiga Karaokê");
  await expect(page.getByRole("list", { name: /Na fila/ })).toContainText("Precisa do clipe oficial");
  expect(new URL(page.url()).search).toBe(""); // the token leaves the address bar
  expect(api.auth.every((a) => a === `Bearer ${TOKEN}`)).toBe(true);

  // R7: fits 320 px without horizontal scroll; every control is at least 44 px tall.
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
  for (const el of await page.locator("button:visible, input:visible").all()) {
    const box = await el.boundingBox();
    const isRadio = (await el.getAttribute("type")) === "radio"; // its <label> is the 48 px target
    if (!isRadio) expect(box?.height ?? 0, (await el.getAttribute("aria-label")) ?? (await el.textContent()) ?? "").toBeGreaterThanOrEqual(44);
  }
  await expectAccessible(page, "Celular");

  // Library song for Bia (the name is remembered on this phone).
  await page.getByLabel("Quem vai cantar").fill("Bia");
  await page.getByLabel("Buscar na biblioteca").fill("estrela");
  await page.getByRole("button", { name: "Buscar" }).click();
  await page.getByRole("button", { name: "Adicionar Estrela Cadente" }).click();
  // MOB-01/02 (T-022-05): the answer is a toast on screen (not at the end of the card), with the position.
  const added = page.getByText(/^Pronto! Bia entrou na fila, na \d+ª posição\.$/);
  await expect(added.last()).toBeInViewport();
  await expect(page.getByText(/^Bia: a sua/)).toBeVisible();
  expect(api.posts.at(-1)).toEqual({ path: "/api/queue", body: { singer: "Bia", songId: "s2" } });

  // A karaoke from YouTube: the official-clip step, then the add carries both links.
  await page.getByRole("radio", { name: "Do YouTube" }).check();
  await page.getByLabel("Buscar no YouTube ou colar um link").fill("noite inventada");
  await page.getByLabel("Buscar no YouTube ou colar um link").press("Enter");
  await page.getByRole("button", { name: "Adicionar: Noite Inventada Karaokê" }).click();
  await page.getByRole("button", { name: "Usar este clipe: Noite Inventada (Clipe Oficial)" }).click();
  await expect(added.last()).toBeInViewport();
  expect(api.posts.at(-1)).toEqual({ path: "/api/queue", body: { singer: "Bia", url: karaoke.url, title: karaoke.title, originalUrl: clip.url } });

  // A queued karaoke item: choose its clip from the job's suggestions.
  await page.getByRole("button", { name: "Escolher clipe oficial: Chuva Antiga Karaokê" }).click(); // MOB-07
  const dialog = page.getByRole("dialog", { name: "Escolha o videoclipe oficial" });
  await expectAccessible(page, "Celular: clipe oficial");
  await dialog.getByRole("button", { name: "Usar este clipe: Noite Inventada (Clipe Oficial)" }).click();
  await expect(dialog).toBeHidden();
  expect(api.posts.at(-1)).toEqual({ path: `/api/jobs/${needsClip.id}/original`, body: { url: clip.url } });
  await expect(page.getByRole("list", { name: /Na fila/ })).toContainText("Esperando o preparo"); // refreshed state

  // Reload: the token survives in the session; the name on the phone.
  await page.reload();
  await expect(page.getByLabel("Quem vai cantar")).toHaveValue("Bia");
  expect(api.auth.at(-1)).toBe(`Bearer ${TOKEN}`);
  expect(tauriRequests).toEqual([]); // the phone page never loads @tauri-apps/*
  expect(pageErrors).toEqual([]);
});

test("celular: limite (429) e erros aparecem como alerta; sem ferramentas, só biblioteca e link", async ({ page }) => {
  const api = { ...freshApi(), youtubeAvailable: false, failAdd: { status: 429, code: "rate_limited", message: "Muitas músicas em pouco tempo. Espere um minuto." } };
  await serveApi(page, api);
  await page.goto(`/mobile.html?t=${TOKEN}`);
  await page.getByLabel("Quem vai cantar").fill("Caio");
  await page.getByRole("radio", { name: "Do YouTube" }).check();
  await expect(page.getByText(/A busca no YouTube está desligada/)).toBeVisible();
  await page.getByLabel("Colar um link do YouTube").fill("https://youtu.be/abcdefghijk");
  await page.getByRole("button", { name: "Usar link" }).click();
  await expect(page.getByRole("alert").filter({ hasText: "Muitas músicas em pouco tempo." })).toBeVisible();
  expect(api.posts.at(-1)?.body).toEqual({ singer: "Caio", url: "https://youtu.be/abcdefghijk", originalUrl: null });
});

test("celular: código trocado (401) e computador desligado aparecem em texto", async ({ page }) => {
  const api = freshApi();
  await serveApi(page, api);
  await page.goto("/mobile.html?t=codigo-antigo");
  await expect(page.getByRole("alert").filter({ hasText: "Este código não vale mais." })).toBeVisible();

  await page.goto(`/mobile.html?t=${TOKEN}`);
  await expect(page.getByText("Cantando agora")).toBeVisible();
  await page.unroute("**/api/**");
  await page.route("**/api/**", (route) => route.abort("connectionrefused"));
  // MOB-03 (T-022-05): what to check, not "switched off"; the old queue says how old it is, adding is off.
  await expect(page.getByRole("alert").filter({ hasText: "Não foi possível falar com o computador." })).toBeVisible({ timeout: 5000 }); // next 2 s poll
  await expect(page.getByText(/^A fila abaixo é de \d+ segundos? atrás\.$/)).toBeVisible();
  await expect(page.getByRole("button", { name: "Buscar" })).toBeDisabled();
  await expectAccessible(page, "Celular sem conexão");
});

// T-022-32 (finding 1): Safari/iOS < 16 and Chrome < 103 have no AbortSignal.timeout; the page must still talk to the PC.
test("celular sem AbortSignal.timeout (iOS antigo): a fila aparece e dá para adicionar", async ({ page }) => {
  await page.addInitScript(() => delete (AbortSignal as { timeout?: unknown }).timeout);
  const api = freshApi();
  await serveApi(page, api);
  await page.goto(`/mobile.html?t=${TOKEN}`);
  expect(await page.evaluate(() => "timeout" in AbortSignal)).toBe(false);
  await expect(page.getByText("Cantando agora")).toBeVisible();
  await expect(page.getByRole("list", { name: /Na fila/ })).toContainText("Rui canta Chuva Antiga Karaokê");
  await expect(page.getByRole("alert").filter({ hasText: "Não foi possível falar com o computador." })).toHaveCount(0);
  await page.getByLabel("Quem vai cantar").fill("Bia");
  await page.getByLabel("Buscar na biblioteca").fill("estrela");
  await page.getByRole("button", { name: "Buscar" }).click();
  await page.getByRole("button", { name: "Adicionar Estrela Cadente" }).click();
  await expect(page.getByRole("list", { name: /Na fila/ })).toContainText("Bia");
  expect(api.posts.at(-1)).toEqual({ path: "/api/queue", body: { singer: "Bia", songId: "s2" } });
});
