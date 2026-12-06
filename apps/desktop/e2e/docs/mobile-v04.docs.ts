// T-022-19: review of the phone page (mobile.html) at 390×844 and 360×740. Measures and logs; never fails on a finding
// (findings live in docs/testing/mobile-review-v0.4.md). /api is a test-only stand-in (page.route), like mobile.e2e.ts.
// Run: pnpm --filter desktop exec playwright test -c e2e/docs/playwright.docs.config.ts mobile-v04 --reporter=list
// Screenshots go to MOBILE_SHOTS (optional, outside the repo). Invented names and titles (Law 19).
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Locator, type Page, type Route } from "@playwright/test";
import type { QueueItem, SongJob, YoutubeResult } from "../../src/lib/ipc";

declare const process: { env: Record<string, string | undefined> };
const SHOTS = process.env.MOBILE_SHOTS;
const TOKEN = "0123456789abcdef0123456789abcdef";
const TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"];
const log = (tag: string, msg: string) => console.log(`[${tag}] ${msg}`);

const karaoke: YoutubeResult = { videoId: "karaokekar3", url: "https://www.youtube.com/watch?v=karaokekar3", title: "Noite Inventada Karaokê", channel: "Canal Exemplo", durationS: 180, looksKaraoke: true };
const withVoice: YoutubeResult = { videoId: "vozvozvoz12", url: "https://www.youtube.com/watch?v=vozvozvoz12", title: "Brisa de Papel (Ao Vivo)", channel: "Banda Exemplo", durationS: 201, looksKaraoke: false };
const clip: YoutubeResult = { videoId: "clipoficia3", url: "https://www.youtube.com/watch?v=clipoficia3", title: "Noite Inventada (Clipe Oficial)", channel: "Banda Exemplo", durationS: 185, looksKaraoke: false };
const job = (id: number, over: Partial<SongJob>): SongJob => ({ id, sourceUrl: `https://www.youtube.com/watch?v=job${id}xxxxxxx`.slice(0, 43), originalUrl: null, title: "Chuva Antiga Karaokê", status: "waiting", stage: null, fraction: 0, songId: `j${id}`, message: null, ...over });
const item = (id: number, singerName: string, title: string, over: Partial<QueueItem> = {}): QueueItem => ({ id, position: id, singerName, participantId: id, songId: `s${id}`, title, status: "queued", job: null, playable: true, referenceStatus: "validated", roundId: null, score: null, ...over });

const lineup = (): QueueItem[] => [
  item(1, "Lia", "Canção da Manhã", { status: "playing" }),
  item(2, "Rui", "Chuva Antiga Karaokê", { job: job(7, { status: "needsOriginal" }), playable: false }),
  item(3, "Caio", "Brisa de Papel (Ao Vivo)", { job: job(8, { status: "preparing", stage: "separate", fraction: 0.42, title: "Brisa de Papel (Ao Vivo)" }), playable: false }),
  item(4, "Bia", "Estrela Cadente"),
  item(5, "Duda", "Rio Sem Fim", { referenceStatus: "none" }),
  item(6, "Rui", "Vento Norte Karaokê", { job: job(9, { status: "failed", message: "O vídeo não está mais disponível no YouTube.", title: "Vento Norte Karaokê" }), playable: false }),
  item(7, "Bia", "Luz da Varanda"),
];

interface Api {
  items: QueueItem[];
  failAdd?: { status: number; code: string; message: string };
  hangAdd?: boolean;
}

async function serveApi(page: Page, api: Api) {
  await page.route("**/api/**", async (route: Route) => {
    const req = route.request();
    const url = new URL(req.url());
    if (req.headers().authorization !== `Bearer ${TOKEN}`) return route.fulfill({ status: 401, body: "" });
    const json = (body: unknown, status = 200) => route.fulfill({ status, contentType: "application/json", body: JSON.stringify(body) });
    const state = () => ({ sessionId: 1, items: api.items, scoreboard: [], youtubeAvailable: true });
    if (url.pathname === "/api/state") return json(state());
    if (url.pathname === "/api/library")
      return json(
        [
          { id: "s20", title: "Estrela Cadente", artist: "Banda Aurora", referenceStatus: "validated" },
          { id: "s21", title: "Estrada de Terra Batida Que Leva Até a Casa da Avó", artist: "Coral Inventado da Vila", referenceStatus: "none" },
        ].filter((s) => s.title.toLowerCase().includes((url.searchParams.get("q") ?? "").toLowerCase())),
      );
    if (url.pathname === "/api/search") return json(/clipe oficial/i.test(url.searchParams.get("q") ?? "") ? [clip] : [karaoke, withVoice]);
    if (/\/api\/jobs\/\d+\/suggestions/.test(url.pathname)) return json([clip]);
    if (req.method() === "POST" && url.pathname === "/api/queue") {
      if (api.hangAdd) return; // never answers: the PC went to sleep mid-request
      if (api.failAdd) return json({ code: api.failAdd.code, message: api.failAdd.message }, api.failAdd.status);
      const a = req.postDataJSON() as { singer: string; songId?: string };
      api.items = [...api.items, item(api.items.length + 1, a.singer, a.songId ? "Estrela Cadente" : karaoke.title)];
      return json(state(), 201);
    }
    if (req.method() === "POST") return json(job(7, { status: "waiting" }));
    return json({ code: "not_found", message: "Não encontrado." }, 404);
  });
}

async function axe(page: Page, name: string) {
  await page.waitForFunction(() =>
    document.getAnimations().every((a) => a.playState !== "running" || a.effect?.getComputedTiming().iterations === Infinity),
  );
  const { violations } = await new AxeBuilder({ page }).withTags(TAGS).analyze();
  log("axe", `${name}: ${violations.length} violações`);
  for (const v of violations) log("axe", `${name}: ${v.impact} ${v.id} (${v.nodes.length}×) ${v.help} — ${v.nodes.map((n) => n.target.join(" ")).join(" | ")}`);
}

async function shot(page: Page, name: string) {
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}.png`, fullPage: true });
}

/** Interactive targets under 44 px (a radio counts as its label), page width overflow, smallest font. */
const targets = (page: Page, name: string) =>
  page
    .evaluate(() => {
      const els = [...document.querySelectorAll<HTMLElement>("button, a, input:not([type=radio]), select, textarea, label:has(input[type=radio])")];
      const small = els
        .map((t) => ({ t, r: t.getBoundingClientRect() }))
        .filter(({ r }) => r.width > 0 && (r.height < 44 || r.width < 44))
        .map(({ t, r }) => `${t.tagName.toLowerCase()}:"${(t.getAttribute("aria-label") ?? t.textContent ?? "").trim().slice(0, 30)}" ${Math.round(r.width)}×${Math.round(r.height)}`);
      let minFont = Infinity;
      const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
      for (let n = w.nextNode(); n; n = w.nextNode()) if (n.textContent?.trim() && n.parentElement) minFont = Math.min(minFont, parseFloat(getComputedStyle(n.parentElement).fontSize));
      return { small, overflow: document.documentElement.scrollWidth - window.innerWidth, minFont };
    })
    .then((m) => log("alvos", `${name}: ${m.small.length} abaixo de 44 px${m.small.length ? ` — ${m.small.join(" | ")}` : ""}; sobra horizontal ${m.overflow} px; menor fonte ${m.minFont} px`));

/** Every distinct (text color, effective background) pair with its WCAG contrast ratio. */
const contrast = (page: Page, name: string) =>
  page
    .evaluate(() => {
      const rgb = (s: string) => (s.match(/[\d.]+/g) ?? []).map(Number);
      const lum = ([r, g, b]: number[]) => {
        const f = (c: number) => ((c /= 255) <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
        return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
      };
      const bgOf = (el: Element | null): number[] => {
        let bg = [0, 0, 0];
        const stack: number[][] = [];
        for (let e = el; e; e = e.parentElement) {
          const c = rgb(getComputedStyle(e).backgroundColor);
          if (c.length >= 3 && (c[3] ?? 1) > 0) {
            stack.push(c);
            if ((c[3] ?? 1) >= 1) break;
          }
        }
        for (const c of stack.reverse()) {
          const a = c[3] ?? 1;
          bg = [0, 1, 2].map((i) => c[i] * a + bg[i] * (1 - a));
        }
        return bg;
      };
      const out = new Map<string, { ratio: number; size: number; sample: string }>();
      const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
      for (let n = w.nextNode(); n; n = w.nextNode()) {
        const p = n.parentElement;
        const text = n.textContent?.trim();
        if (!p || !text || p.getBoundingClientRect().width === 0) continue;
        const cs = getComputedStyle(p);
        if (cs.color.includes("0)") || cs.webkitTextFillColor === "rgba(0, 0, 0, 0)") continue; // gradient text (logo)
        const fg = rgb(cs.color);
        const bg = bgOf(p);
        const a = fg[3] ?? 1;
        const mixed = [0, 1, 2].map((i) => fg[i] * a + bg[i] * (1 - a));
        const [l1, l2] = [lum(mixed), lum(bg)].sort((x, y) => y - x);
        const ratio = Math.round(((l1 + 0.05) / (l2 + 0.05)) * 100) / 100;
        const key = `${cs.color} on rgb(${bg.map(Math.round).join(",")})`;
        if (!out.has(key) || out.get(key)!.ratio > ratio) out.set(key, { ratio, size: parseFloat(cs.fontSize), sample: text.slice(0, 40) });
      }
      return [...out.entries()].sort((a, b) => a[1].ratio - b[1].ratio);
    })
    .then((rows) => rows.forEach(([k, v]) => log("contraste", `${name}: ${v.ratio}:1 ${v.size}px "${v.sample}" (${k})`)));

/** Is the element inside the visible viewport? */
const inView = (sel: Locator) =>
  sel.evaluate((el) => {
    const r = el.getBoundingClientRect();
    return `${Math.round(r.top)}–${Math.round(r.bottom)} de ${window.innerHeight} (${r.top >= 0 && r.bottom <= window.innerHeight ? "visível" : "FORA da tela"})`;
  });

for (const vp of [
  { width: 390, height: 844 },
  { width: 360, height: 740 },
]) {
  const tag = `${vp.width}×${vp.height}`;
  test.describe(tag, () => {
    test.use({ viewport: vp, hasTouch: true, isMobile: true, deviceScaleFactor: 2 });

    test(`fluxo: QR, nome, biblioteca, YouTube, fila (${tag})`, async ({ page }) => {
      const api: Api = { items: lineup() };
      await serveApi(page, api);

      await page.goto("/mobile.html");
      log("texto", `${tag} sem código: ${await page.locator("main").innerText()}`);
      await shot(page, `${tag}-0-sem-codigo`);

      await page.goto(`/mobile.html?t=${TOKEN}`);
      await expect(page.getByText("Cantando agora").first()).toBeVisible();
      await shot(page, `${tag}-1-fila`);
      await targets(page, `${tag} fila`);
      await contrast(page, `${tag} fila`);
      await axe(page, `${tag} fila`);
      log("aria", `${tag} fila:\n${await page.locator("main").ariaSnapshot()}`);
      const fold = await page.evaluate(() => {
        const h = [...document.querySelectorAll("h2")].find((e) => e.textContent?.startsWith("Na fila"));
        return `${Math.round(h?.getBoundingClientRect().top ?? -1)} (altura da tela ${window.innerHeight}, página ${document.documentElement.scrollHeight})`;
      });
      log("dobra", `${tag}: o título "Na fila" começa em y=${fold}`);

      // Empty name: the add is refused on the phone, focus goes to the field.
      await page.getByLabel("Buscar na biblioteca").fill("estrela");
      await page.getByRole("button", { name: "Buscar", exact: true }).click();
      await page.getByRole("button", { name: "Adicionar Estrela Cadente" }).click();
      log("nome vazio", `${tag}: foco em ${await page.evaluate(() => (document.activeElement as HTMLInputElement | null)?.labels?.[0]?.textContent ?? document.activeElement?.tagName)}; campo ${await inView(page.getByLabel("Quem vai cantar"))}; erro "${await page.getByText("Digite o nome de quem vai cantar.").innerText()}"`);
      await shot(page, `${tag}-2-nome-vazio`);

      // Virtual keyboard (approximation): with the field focused, the visible height shrinks to ~55%.
      for (const label of ["Quem vai cantar", "Buscar na biblioteca"]) {
        await page.getByLabel(label).focus();
        await page.setViewportSize({ width: vp.width, height: Math.round(vp.height * 0.55) });
        await page.getByLabel(label).evaluate((el) => el.scrollIntoView({ block: "nearest" }));
        log("teclado", `${tag} "${label}" com ~45% coberto: campo ${await inView(page.getByLabel(label))}`);
        await page.setViewportSize(vp);
      }

      // Library add: where does the confirmation land?
      await page.getByLabel("Quem vai cantar").fill("Bia");
      await page.getByRole("button", { name: "Adicionar Estrela Cadente" }).click();
      await expect(page.getByRole("status").filter({ hasText: "Pronto!" })).toBeVisible();
      log("confirmação", `${tag} biblioteca: "${await page.getByRole("status").innerText()}" ${await inView(page.getByRole("status").filter({ hasText: "Pronto!" }))}`);
      await shot(page, `${tag}-3-biblioteca-ok`);
      await contrast(page, `${tag} biblioteca`);
      await axe(page, `${tag} biblioteca`);

      // Long title in the library list.
      await page.getByLabel("Buscar na biblioteca").fill("estrada");
      await page.getByRole("button", { name: "Buscar", exact: true }).click();
      await targets(page, `${tag} título longo`);
      await shot(page, `${tag}-4-titulo-longo`);

      // YouTube: a karaoke result asks for the official clip.
      await page.getByRole("radio", { name: "Do YouTube" }).check();
      await page.getByLabel("Buscar no YouTube ou colar um link").fill("noite inventada");
      await page.getByLabel("Buscar no YouTube ou colar um link").press("Enter");
      await expect(page.getByRole("button", { name: `Adicionar: ${karaoke.title}` })).toBeVisible();
      await shot(page, `${tag}-5-youtube-resultados`);
      await targets(page, `${tag} YouTube resultados`);
      await axe(page, `${tag} YouTube resultados`);
      log("aria", `${tag} YouTube resultados:\n${await page.getByRole("list", { name: "Resultados do YouTube" }).ariaSnapshot()}`);
      await page.getByRole("button", { name: `Adicionar: ${karaoke.title}` }).click();
      await expect(page.getByRole("button", { name: `Usar este clipe: ${clip.title}` })).toBeVisible();
      log("foco", `${tag} depois de escolher o karaokê: ${await page.evaluate(() => document.activeElement?.tagName + ":" + (document.activeElement?.textContent ?? "").trim().slice(0, 30))}`);
      await shot(page, `${tag}-6-clipe`);
      await targets(page, `${tag} clipe`);
      await axe(page, `${tag} clipe`);
      await page.getByRole("button", { name: `Usar este clipe: ${clip.title}` }).click();
      await expect(page.getByRole("status").filter({ hasText: "Pronto!" })).toBeVisible();
      log("confirmação", `${tag} YouTube: ${await inView(page.getByRole("status").filter({ hasText: "Pronto!" }))}`);

      // Queue item that needs a clip: the dialog at phone width.
      await page.getByRole("button", { name: "Escolher clipe oficial" }).click();
      const dialog = page.getByRole("dialog");
      await expect(dialog).toBeVisible();
      log("diálogo", `${tag}: ${await dialog.evaluate((d) => { const r = d.getBoundingClientRect(); return `${Math.round(r.width)}×${Math.round(r.height)}, rolagem interna ${d.scrollHeight > d.clientHeight}`; })}`);
      await shot(page, `${tag}-7-dialogo-clipe`);
      await targets(page, `${tag} diálogo`);
      await axe(page, `${tag} diálogo`);
      await page.keyboard.press("Escape");
      log("diálogo", `${tag}: depois de um Esc (foco na busca preenchida), o diálogo ${(await dialog.isVisible()) ? "CONTINUA aberto" : "fechou"}`);
      if (await dialog.isVisible()) await dialog.getByRole("button", { name: "Agora não" }).click();

      // Polling while typing: does focus survive a queue change?
      await page.getByLabel("Quem vai cantar").focus();
      api.items = [...api.items, item(40, "Teo", "Sol de Inverno")];
      await page.waitForTimeout(4500);
      log("foco", `${tag} após 2 atualizações da fila: ${await page.evaluate(() => (document.activeElement as HTMLInputElement | null)?.labels?.[0]?.textContent ?? document.activeElement?.tagName)}`);
      log("texto", `${tag} fila final: ${(await page.getByRole("list", { name: /Na fila/ }).innerText()).replace(/\n+/g, " / ")}`);
    });

    test(`erros (${tag})`, async ({ page }) => {
      const api: Api = { items: lineup() };
      await serveApi(page, api);
      await page.goto(`/mobile.html?t=${TOKEN}`);
      await expect(page.getByText("Cantando agora").first()).toBeVisible();
      await page.getByLabel("Quem vai cantar").fill("Bia");
      await page.getByLabel("Buscar na biblioteca").fill("estrela");
      await page.getByRole("button", { name: "Buscar", exact: true }).click();

      const cases: [string, Api["failAdd"]][] = [
        ["limite", { status: 429, code: "rate_limited", message: "Muitos pedidos em pouco tempo. Espere um minuto e tente de novo." }],
        ["fila cheia", { status: 400, code: "invalid_input", message: "A fila já tem 100 músicas esperando." }],
        ["nome inválido", { status: 400, code: "invalid_input", message: "O nome tem caracteres não permitidos." }],
        ["não toca", { status: 400, code: "invalid_input", message: "\"Estrela Cadente\" não toca neste computador." }],
      ];
      for (const [name, fail] of cases) {
        api.failAdd = fail;
        await page.getByRole("button", { name: "Adicionar Estrela Cadente" }).click();
        const alert = page.getByRole("alert").filter({ hasText: fail!.message });
        await expect(alert).toBeVisible();
        log("erro", `${tag} ${name}: "${fail!.message}" ${await inView(alert)}`);
      }
      await shot(page, `${tag}-8-erro`);
      await axe(page, `${tag} erro`);
      api.failAdd = undefined;

      // The PC stops answering mid-add (sleep): is the page stuck?
      api.hangAdd = true;
      await page.getByRole("button", { name: "Adicionar Estrela Cadente" }).click();
      await page.waitForTimeout(8000);
      log("erro", `${tag} pedido sem resposta, 8 s depois: botão Adicionar ${(await page.getByRole("button", { name: "Adicionar Estrela Cadente" }).isDisabled()) ? "DESABILITADO" : "habilitado"}, mensagem: "${(await page.getByRole("status").innerText()) || "(nenhuma)"}"`);
      api.hangAdd = false;

      // Server off, then back.
      await page.unroute("**/api/**");
      await page.route("**/api/**", (route) => route.abort("connectionrefused"));
      await expect(page.getByRole("alert").filter({ hasText: "O acesso pelo celular foi desligado" })).toBeVisible({ timeout: 5000 });
      log("erro", `${tag} desligado: fila antiga ainda na tela = ${await page.getByRole("list", { name: /Na fila/ }).isVisible()}; alerta ${await inView(page.getByRole("alert").filter({ hasText: "desligado" }))}`);
      await shot(page, `${tag}-9-desligado`);
      await page.unroute("**/api/**");
      await serveApi(page, api);
      await expect(page.getByRole("alert").filter({ hasText: "desligado" })).toBeHidden({ timeout: 5000 });
      log("erro", `${tag} voltou: o alerta some sozinho`);

      // Old code (401).
      await page.evaluate(() => sessionStorage.clear());
      await page.goto("/mobile.html?t=codigo-antigo");
      await expect(page.getByRole("alert").filter({ hasText: /./ })).toBeVisible();
      log("texto", `${tag} código antigo: ${(await page.locator("main").innerText()).replace(/\n+/g, " / ")}`);
      await shot(page, `${tag}-10-codigo-antigo`);
    });
  });
}
