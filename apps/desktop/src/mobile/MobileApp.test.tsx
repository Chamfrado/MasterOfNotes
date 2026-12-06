import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { QueueItem } from "../lib/ipc";
import { NO_ANSWER, SCAN_HINT, TOKEN_MESSAGE, type PhoneState } from "./api";
import { MobileApp } from "./MobileApp";

const item = (over: Partial<QueueItem>): QueueItem => ({
  id: 1,
  position: 1,
  singerName: "Ana",
  participantId: null,
  songId: "s1",
  title: "Canção da Manhã",
  status: "queued",
  job: null,
  playable: true,
  referenceStatus: "validated",
  roundId: null,
  score: null,
  ...over,
});
const phoneState = (over: Partial<PhoneState> = {}): PhoneState => ({ sessionId: 5, items: [], scoreboard: [], youtubeAvailable: true, ...over });
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });

type Route = (url: string, init: RequestInit) => Response | Promise<Response>;
let routes: Record<string, Route>;
const fetchMock = vi.fn((input: RequestInfo | URL, init: RequestInit = {}) => {
  const url = String(input);
  const key = `${init.method ?? "GET"} ${url.split("?")[0]}`;
  const r = routes[key];
  return r ? Promise.resolve(r(url, init)) : Promise.resolve(json({ code: "not_found", message: "não" }, 404));
});

beforeEach(() => {
  sessionStorage.clear();
  localStorage.clear();
  fetchMock.mockClear();
  vi.stubGlobal("fetch", fetchMock);
  history.replaceState(null, "", "/?t=feedbeef");
  routes = { "GET /api/state": () => json(phoneState({ items: [item({ id: 1, status: "playing", singerName: "Lia" }), item({ id: 2, position: 2 })] })) };
});
afterEach(() => vi.unstubAllGlobals());

describe("MobileApp", () => {
  it("takes the token from ?t= once, keeps it in the session and sends it as Bearer", async () => {
    render(<MobileApp />);
    expect(await screen.findByText("Cantando agora")).toBeInTheDocument();
    expect(window.location.search).toBe(""); // out of the address bar
    expect(sessionStorage.getItem("mon-lan-token")).toBe("feedbeef");
    const [, init] = fetchMock.mock.calls[0];
    expect((init?.headers as Record<string, string>).Authorization).toBe("Bearer feedbeef");
    expect(within(screen.getByRole("list", { name: /Na fila/ })).getByText("Canção da Manhã")).toBeInTheDocument();
  });

  it("without a token asks to scan the QR and calls nothing", () => {
    history.replaceState(null, "", "/");
    render(<MobileApp />);
    expect(screen.getByText(SCAN_HINT)).toBeInTheDocument(); // UX-21 / MOB-06: the Fila or the TV, and why it asks again
    expect(SCAN_HINT).toContain("Se você fechou esta página, é só escanear de novo.");
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it("a wrong token and a stopped server are said as text (R7/R8)", async () => {
    routes["GET /api/state"] = () => new Response("", { status: 401 });
    const { unmount } = render(<MobileApp />);
    expect(await screen.findByText(TOKEN_MESSAGE)).toBeInTheDocument();
    unmount();
    routes["GET /api/state"] = () => Promise.reject(new TypeError("Failed to fetch"));
    render(<MobileApp />);
    expect(await screen.findByText(NO_ANSWER)).toBeInTheDocument();
  });

  it("adds a library song with the remembered name", async () => {
    vi.stubGlobal("matchMedia", (q: string) => ({ matches: q === "(pointer: coarse)" })); // a phone (MOB-12)
    localStorage.setItem("mon-singer", "Bia");
    routes["GET /api/library"] = () => json([{ id: "s2", title: "Estrela Cadente", artist: "Banda Aurora", referenceStatus: "validated" }]);
    routes["POST /api/queue"] = () =>
      json(phoneState({ items: [item({ id: 2, position: 1, singerName: "Caio" }), item({ id: 3, position: 2, singerName: "Bia", title: "Estrela Cadente" })] }), 201);
    render(<MobileApp />);
    expect(await screen.findByLabelText("Quem vai cantar")).toHaveValue("Bia");
    await userEvent.type(screen.getByLabelText("Buscar na biblioteca"), "estrela{Enter}");
    await userEvent.click(await screen.findByRole("button", { name: "Adicionar Estrela Cadente" }));
    // MOB-01/02: a toast (fixed on screen) with the position.
    expect(await screen.findByText("Pronto! Bia entrou na fila, na 2ª posição.")).toBeInTheDocument();
    // MOB-02: this phone's singer is marked and told how far away the turn is.
    expect(within(screen.getByRole("list", { name: /Na fila/ })).getByText("(você)")).toBeInTheDocument();
    expect(screen.getByText("Bia: a sua próxima música é a 2ª da fila; faltam 1 música antes.")).toBeInTheDocument();
    // MOB-12: on a touch screen the search field lets go of the focus (the phone keyboard closes so the results show).
    expect(screen.getByLabelText("Buscar na biblioteca")).not.toHaveFocus();
    const post = fetchMock.mock.calls.find(([, init]) => init?.method === "POST");
    expect(JSON.parse(String(post?.[1]?.body))).toEqual({ singer: "Bia", songId: "s2" });
    expect(fetchMock.mock.calls.some(([u]) => String(u) === "/api/library?q=estrela")).toBe(true);
  });

  it("shows the API error (429) as an alert", async () => {
    routes["GET /api/library"] = () => json([{ id: "s2", title: "Estrela Cadente", artist: null, referenceStatus: "none" }]);
    routes["POST /api/queue"] = () => json({ code: "rate_limited", message: "Muitas músicas de uma vez. Espere um minuto." }, 429);
    render(<MobileApp />);
    await userEvent.type(await screen.findByLabelText("Quem vai cantar"), "Caio");
    await userEvent.type(screen.getByLabelText("Buscar na biblioteca"), "e{Enter}");
    await userEvent.click(await screen.findByRole("button", { name: "Adicionar Estrela Cadente" }));
    expect(await screen.findByText("Muitas músicas de uma vez. Espere um minuto.")).toBeInTheDocument();
    expect(localStorage.getItem("mon-singer")).toBeNull(); // only a successful add remembers the name
  });

  it("without YouTube tools on the PC, search is off and a link still works", async () => {
    routes["GET /api/state"] = () => json(phoneState({ youtubeAvailable: false }));
    routes["POST /api/queue"] = () => json(phoneState(), 201);
    render(<MobileApp />);
    await userEvent.type(await screen.findByLabelText("Quem vai cantar"), "Caio");
    await userEvent.click(screen.getByRole("radio", { name: "Do YouTube" }));
    expect(screen.getByText(/A busca no YouTube está desligada/)).toBeInTheDocument();
    await userEvent.type(screen.getByLabelText("Colar um link do YouTube"), "https://youtu.be/abcdefghijk");
    await userEvent.click(screen.getByRole("button", { name: "Usar link" }));
    await vi.waitFor(() => {
      const post = fetchMock.mock.calls.find(([, init]) => init?.method === "POST");
      expect(JSON.parse(String(post?.[1]?.body))).toEqual({ singer: "Caio", url: "https://youtu.be/abcdefghijk", originalUrl: null });
    });
    expect(fetchMock.mock.calls.some(([u]) => String(u).startsWith("/api/search"))).toBe(false);
  });

  it("picks the official clip of a karaoke item", async () => {
    const job = { id: 9, sourceUrl: "https://www.youtube.com/watch?v=karaokekara", originalUrl: null, title: "Rua da Chuva Karaokê", status: "needsOriginal", stage: null, fraction: 0, songId: "s9", message: null };
    routes["GET /api/state"] = () => json(phoneState({ items: [item({ id: 4, title: "Rua da Chuva Karaokê", job: job as QueueItem["job"] })] }));
    routes["GET /api/jobs/9/suggestions"] = () =>
      json([{ videoId: "clipclipcli", url: "https://www.youtube.com/watch?v=clipclipcli", title: "Rua da Chuva (Clipe)", channel: null, durationS: null, looksKaraoke: false }]);
    routes["POST /api/jobs/9/original"] = () => json({ ...job, status: "waiting", originalUrl: "https://www.youtube.com/watch?v=clipclipcli" });
    render(<MobileApp />);
    await userEvent.click(await screen.findByRole("button", { name: "Escolher clipe oficial: Rua da Chuva Karaokê" })); // MOB-07
    await userEvent.click(await screen.findByRole("button", { name: "Usar este clipe: Rua da Chuva (Clipe)" }));
    await vi.waitFor(() => {
      const post = fetchMock.mock.calls.find(([u, init]) => init?.method === "POST" && String(u) === "/api/jobs/9/original");
      expect(JSON.parse(String(post?.[1]?.body))).toEqual({ url: "https://www.youtube.com/watch?v=clipclipcli" });
    });
  });

  it("MOB-03: no answer says how to check, the old queue says how old it is, and adding is off until it comes back", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true }); // before the 2 s polling starts
    render(<MobileApp />);
    expect(await screen.findByText("Canção da Manhã")).toBeInTheDocument();
    routes["GET /api/state"] = () => Promise.reject(new TypeError("Failed to fetch"));
    await act(() => vi.advanceTimersByTimeAsync(4_100));
    expect(screen.getByText(NO_ANSWER)).toBeInTheDocument();
    expect(screen.getByText(/A fila abaixo é de \d+ segundos atrás\./)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Buscar" })).toBeDisabled();
    routes["GET /api/state"] = () => json(phoneState({ items: [item({ id: 2 })] }));
    await act(() => vi.advanceTimersByTimeAsync(2_100));
    expect(screen.queryByText(NO_ANSWER)).toBeNull();
    expect(screen.queryByText(/A fila abaixo é de/)).toBeNull();
    vi.useRealTimers();
  });

  it("MOB-04 / T-022-32: without AbortSignal.timeout (iOS < 16) the page works, and a request never answered gives up after 10 s", async () => {
    const timeout = AbortSignal.timeout;
    // @ts-expect-error simulating an older phone browser
    delete AbortSignal.timeout;
    try {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      render(<MobileApp />);
      expect(await screen.findByText("Canção da Manhã")).toBeInTheDocument(); // works without the newer API
      routes["GET /api/state"] = (_u, init) =>
        new Promise<Response>((_ok, fail) => init.signal?.addEventListener("abort", () => fail(new DOMException("aborted", "AbortError"))));
      await act(() => vi.advanceTimersByTimeAsync(2_100 + 10_000));
      expect(screen.getByText(NO_ANSWER)).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
      AbortSignal.timeout = timeout;
    }
  });

  it("MOB-02: on this phone's turn it says so; a failed item says who can fix it (MOB-08)", async () => {
    localStorage.setItem("mon-singer", "lia");
    const failed = { id: 7, sourceUrl: "https://www.youtube.com/watch?v=xxxxxxxxxxx", originalUrl: null, title: "Sumida", status: "failed", stage: null, fraction: 0, songId: null, message: "O vídeo não está mais disponível no YouTube." };
    routes["GET /api/state"] = () =>
      json(phoneState({ items: [item({ id: 1, status: "playing", singerName: "Lia" }), item({ id: 5, position: 2, title: "Sumida", job: failed as QueueItem["job"] })] }));
    render(<MobileApp />);
    expect(await screen.findByText("É a sua vez, lia!")).toBeInTheDocument();
    expect(screen.getByText("Peça a quem está no computador.")).toBeInTheDocument();
  });

  it("T-022-32: a slow PC gets one poll at a time, and an older answer never overwrites a newer one", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      render(<MobileApp />);
      expect(await screen.findByText("Canção da Manhã")).toBeInTheDocument();
      let answer: (r: Response) => void = () => {};
      routes["GET /api/state"] = () => new Promise<Response>((ok) => (answer = ok)); // the PC is slow
      const polls = () => fetchMock.mock.calls.filter(([u]) => String(u) === "/api/state").length;
      const before = polls();
      await act(() => vi.advanceTimersByTimeAsync(7_000)); // three 2 s ticks while the first poll hangs
      expect(polls() - before).toBe(1);
      answer(json(phoneState({ items: [item({ id: 8, title: "Resposta lenta" })] })));
      expect(await screen.findByText("Resposta lenta")).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });
});

