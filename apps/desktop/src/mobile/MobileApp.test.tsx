import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { QueueItem } from "../lib/ipc";
import { OFF_MESSAGE, TOKEN_MESSAGE, type PhoneState } from "./api";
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
    expect(screen.getByRole("alert")).toHaveTextContent("Escaneie o QR code da Fila no computador, ou da TV, para entrar."); // UX-21
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it("a wrong token and a stopped server are said as text (R7/R8)", async () => {
    routes["GET /api/state"] = () => new Response("", { status: 401 });
    const { unmount } = render(<MobileApp />);
    expect(await screen.findByText(TOKEN_MESSAGE)).toBeInTheDocument();
    unmount();
    routes["GET /api/state"] = () => Promise.reject(new TypeError("Failed to fetch"));
    render(<MobileApp />);
    expect(await screen.findByText(OFF_MESSAGE)).toBeInTheDocument();
  });

  it("adds a library song with the remembered name", async () => {
    localStorage.setItem("mon-singer", "Bia");
    routes["GET /api/library"] = () => json([{ id: "s2", title: "Estrela Cadente", artist: "Banda Aurora", referenceStatus: "validated" }]);
    routes["POST /api/queue"] = () => json(phoneState({ items: [item({ id: 3, singerName: "Bia", title: "Estrela Cadente" })] }), 201);
    render(<MobileApp />);
    expect(await screen.findByLabelText("Quem vai cantar")).toHaveValue("Bia");
    await userEvent.type(screen.getByLabelText("Buscar na biblioteca"), "estrela{Enter}");
    await userEvent.click(await screen.findByRole("button", { name: "Adicionar Estrela Cadente" }));
    expect(await screen.findByRole("status")).toHaveTextContent("Pronto! Bia entrou na fila.");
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
    await userEvent.click(await screen.findByRole("button", { name: "Escolher clipe oficial" }));
    await userEvent.click(await screen.findByRole("button", { name: "Usar este clipe: Rua da Chuva (Clipe)" }));
    await vi.waitFor(() => {
      const post = fetchMock.mock.calls.find(([u, init]) => init?.method === "POST" && String(u) === "/api/jobs/9/original");
      expect(JSON.parse(String(post?.[1]?.body))).toEqual({ url: "https://www.youtube.com/watch?v=clipclipcli" });
    });
  });
});
