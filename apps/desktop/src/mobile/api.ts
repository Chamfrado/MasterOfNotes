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

/** SPEC-017 R8. */
export const OFF_MESSAGE = "O acesso pelo celular foi desligado no computador.";
export const TOKEN_MESSAGE = "Este código não vale mais. Escaneie de novo o QR code da tela Fila do computador.";

async function call<T>(path: string, body?: unknown): Promise<T> {
  let res: Response;
  try {
    res = await fetch(path, {
      method: body === undefined ? "GET" : "POST",
      headers: {
        Authorization: `Bearer ${sessionStorage.getItem(TOKEN_KEY) ?? ""}`,
        ...(body === undefined ? {} : { "Content-Type": "application/json" }),
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch {
    throw { code: "offline", message: OFF_MESSAGE, status: 0 } satisfies ApiError;
  }
  if (res.status === 401) throw { code: "unauthorized", message: TOKEN_MESSAGE, status: 401 } satisfies ApiError;
  const data: unknown = await res.json().catch(() => null);
  if (!res.ok) {
    const e = (data ?? {}) as Partial<AppError>;
    throw { code: e.code ?? "http", message: e.message ?? "O computador não conseguiu atender. Tente de novo em instantes.", status: res.status } satisfies ApiError;
  }
  return data as T;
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
