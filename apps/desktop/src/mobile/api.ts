// Phone page client for the local-network API (contracts.md §5, SPEC-017). fetch only: this bundle never loads @tauri-apps/*.
import type { AddToQueue, AppError, QueueState, ReferenceStatus, SongJob, YoutubeResult } from "../lib/ipc";

const TOKEN_KEY = "mon-lan-token";

/** SPEC-017 R3: the token comes once in the QR URL (?t=), stays in this tab's session storage and leaves the address bar. */
export function takeToken(): string | null {
  const t = new URLSearchParams(window.location.search).get("t");
  if (t) {
    sessionStorage.setItem(TOKEN_KEY, t);
    history.replaceState(null, "", window.location.pathname);
  }
  return sessionStorage.getItem(TOKEN_KEY);
}

export type PhoneState = QueueState & { youtubeAvailable: boolean };
export interface LibraryHit {
  id: string;
  title: string;
  artist: string | null;
  referenceStatus: ReferenceStatus;
}
/** Errors carry the HTTP status (0 = the PC did not answer). */
export type ApiError = AppError & { status: number };

/**
 * SPEC-017 R8 / MOB-03: no answer at all (phone Wi-Fi down, PC asleep, app closed, server off, firewall) cannot be told
 * apart from here, so the text names the usual causes instead of claiming the access was switched off.
 */
export const NO_ANSWER = "Não foi possível falar com o computador. Confira se o celular está no mesmo Wi-Fi e se o app está aberto.";
/** MOB-06: where the QR code is, and that closing the page is why it is asked again. */
export const SCAN_HINT = "Escaneie o QR code na tela Fila do computador ou na TV, entre as músicas. Se você fechou esta página, é só escanear de novo.";
export const TOKEN_MESSAGE = `Este código não vale mais. ${SCAN_HINT}`;
/** MOB-04: a request the PC never answers (it fell asleep mid-request) must not freeze the page. */
const TIMEOUT_MS = 10_000;

async function call<T>(path: string, body?: unknown): Promise<T> {
  // AbortController + setTimeout, not AbortSignal.timeout: the phone's browser may be older than iOS 16 / Chrome 103
  // (T-022-32). The timer also covers reading the body, and is always cleared.
  const abort = new AbortController();
  const timer = setTimeout(() => abort.abort(), TIMEOUT_MS);
  try {
    let res: Response;
    try {
      res = await fetch(path, {
        method: body === undefined ? "GET" : "POST",
        headers: {
          Authorization: `Bearer ${sessionStorage.getItem(TOKEN_KEY) ?? ""}`,
          ...(body === undefined ? {} : { "Content-Type": "application/json" }),
        },
        body: body === undefined ? undefined : JSON.stringify(body),
        signal: abort.signal,
      });
    } catch {
      throw { code: "offline", message: NO_ANSWER, status: 0 } satisfies ApiError;
    }
    if (res.status === 401) throw { code: "unauthorized", message: TOKEN_MESSAGE, status: 401 } satisfies ApiError;
    const data: unknown = await res.json().catch(() => null);
    if (!res.ok) {
      const e = (data ?? {}) as Partial<AppError>;
      throw { code: e.code ?? "http", message: e.message ?? "O computador não conseguiu atender. Tente de novo em instantes.", status: res.status } satisfies ApiError;
    }
    return data as T;
  } finally {
    clearTimeout(timer);
  }
}

const q = (s: string) => encodeURIComponent(s.trim());
export const api = {
  state: () => call<PhoneState>("/api/state"),
  library: (query: string) => call<LibraryHit[]>(`/api/library?q=${q(query)}`),
  search: (query: string) => call<YoutubeResult[]>(`/api/search?q=${q(query)}`),
  suggestions: (jobId: number) => call<YoutubeResult[]>(`/api/jobs/${jobId}/suggestions`),
  add: (args: AddToQueue) => call<QueueState>("/api/queue", args),
  chooseOriginal: (jobId: number, url: string) => call<SongJob>(`/api/jobs/${jobId}/original`, { url }),
};
