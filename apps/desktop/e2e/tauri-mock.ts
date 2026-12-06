// Test-only Tauri IPC mock (Law 03: never imported by src/). Installs window.__TAURI_INTERNALS__
// before the app loads, answering each command from serializable data, so specs stay declarative.
import type { Page } from "@playwright/test";
import type { AppError } from "../src/lib/ipc";

type MockReply = { ok: unknown } | { err: AppError };
/** Replies by command. Change one mid-test with `setReply` (call counts are unreliable:
 * React StrictMode runs mount effects twice in dev). */
export type MockSpec = Record<string, MockReply>;
interface IpcCall {
  cmd: string;
  args: unknown;
  /** Raw IPC (e.g. upload_song_audio): `args` is the Uint8Array body and the headers come here. */
  options?: InvokeOptions;
}
interface InvokeOptions {
  headers?: Record<string, string>;
}

declare global {
  interface Window {
    __E2E_CALLS__?: IpcCall[];
    __E2E_SPEC__?: MockSpec;
    __E2E_VIDEO_URL__?: string;
    /** Stateful handlers (e2e/fake-backend.ts); they win over the static spec. Throw (or return a rejected
     * promise with) an AppError to reject; a promise result is awaited (long jobs with progress). */
    __E2E_HANDLERS__?: Record<string, (args: Record<string, unknown>, options?: InvokeOptions) => unknown>;
    /** A Rust-side `app.emit` (e.g. `queue://changed` from the fake): reaches every page of the context. */
    __E2E_EMIT__?: (event: string, payload?: unknown) => void;
  }
}

/** Tauri's `EventTarget` as the JS API sends it (`{ kind: "Any" }`, `{ kind: "AnyLabel", label }`, …). */
interface EventTarget {
  kind: string;
  label?: string;
}
interface Emitted {
  event: string;
  payload: unknown;
  /** emit_to only; absent = global emit. */
  target?: EventTarget;
}

export interface MockOptions {
  /** Window label of this page (`getCurrentWindow().label`); "tv" for the TV window (SPEC-021). Default "main". */
  label?: string;
}

/** Every <video src> resolves here; specs decide what the "file" returns. */
const ASSET_ORIGIN = "http://asset.localhost";

/** Events (`emit`, `emitTo`, the fake's Rust-side emits) travel between the pages of one browser context
 * over a BroadcastChannel, so two pages mocked with different labels behave as the app's two windows. */
export async function mockTauri(page: Page, spec: MockSpec, { label = "main" }: MockOptions = {}): Promise<{ pageErrors: string[] }> {
  const pageErrors: string[] = [];
  page.on("pageerror", (e) => pageErrors.push(e.message));
  // Offline by default: no asset request leaves the test.
  await page.route(`${ASSET_ORIGIN}/**`, (route) => route.fulfill({ status: 404 }));

  await page.addInitScript(
    ({ spec, assetOrigin, label }) => {
      const calls: IpcCall[] = [];
      const callbacks = new Map<number, (data: unknown) => void>();
      let nextId = 1;

      // Event plugin, as tauri's emit_to filter: a listener on `Any` (the default of `listen`) hears every
      // emit, emit_to included; a labelled listener hears global emits and emit_to its label.
      const listeners = new Map<number, { event: string; target: EventTarget }>();
      const bus = new BroadcastChannel("e2e-tauri-events");
      const deliver = ({ event, payload, target }: Emitted) => {
        for (const [id, l] of listeners)
          if (l.event === event && (!target || l.target.kind === "Any" || l.target.label === target.label))
            callbacks.get(id)?.({ event, id, payload });
      };
      bus.onmessage = (e: MessageEvent<Emitted>) => deliver(e.data);
      const emit = (e: Emitted) => {
        bus.postMessage(e); // the other pages (a channel never hears itself)
        setTimeout(() => deliver(e)); // this page, after the invoke resolves, like the real IPC
        return null;
      };
      const events: Record<string, (args: Record<string, unknown>) => unknown> = {
        "plugin:event|listen": ({ event, target, handler }) => {
          listeners.set(Number(handler), { event: String(event), target: (target as EventTarget | undefined) ?? { kind: "Any" } });
          return Number(handler);
        },
        "plugin:event|unlisten": ({ eventId }) => void listeners.delete(Number(eventId)),
        "plugin:event|emit": ({ event, payload }) => emit({ event: String(event), payload }),
        "plugin:event|emit_to": ({ event, payload, target }) => emit({ event: String(event), payload, target: target as EventTarget }),
      };

      // Plugin commands the shell needs; a spec entry overrides them.
      const builtins: Record<string, unknown> = {
        "plugin:window|set_fullscreen": null,
        "plugin:window|is_fullscreen": false,
      };

      const reply = (cmd: string, args: unknown, options?: InvokeOptions): Promise<unknown> => {
        const ev = events[cmd];
        if (ev && window.__E2E_SPEC__?.[cmd] === undefined) return Promise.resolve(ev((args ?? {}) as Record<string, unknown>));
        const handler = window.__E2E_HANDLERS__?.[cmd];
        if (handler) {
          try {
            return Promise.resolve(handler((args ?? {}) as Record<string, unknown>, options)).then((v) => structuredClone(v));
          } catch (e) {
            return Promise.reject(e);
          }
        }
        const r = window.__E2E_SPEC__?.[cmd];
        if (r === undefined) {
          if (cmd in builtins) return Promise.resolve(builtins[cmd]);
          return Promise.reject({ code: "E2E_UNMOCKED", message: `Comando não mockado no teste: ${cmd}` });
        }
        return "ok" in r ? Promise.resolve(structuredClone(r.ok)) : Promise.reject(r.err);
      };

      const unregisterCallback = (id: number) => void callbacks.delete(id);
      Object.assign(window, {
        __E2E_CALLS__: calls,
        __E2E_SPEC__: spec,
        __E2E_EMIT__: (event: string, payload: unknown = null) => emit({ event, payload }),
        __TAURI_INTERNALS__: {
          metadata: { currentWindow: { label }, currentWebview: { windowLabel: label, label } },
          invoke: (cmd: string, args: unknown, options?: InvokeOptions) => {
            calls.push({ cmd, args, options });
            return reply(cmd, args, options);
          },
          transformCallback: (cb: (data: unknown) => void, once = false) => {
            const id = nextId++;
            callbacks.set(id, (data) => {
              if (once) unregisterCallback(id);
              cb(data);
            });
            return id;
          },
          unregisterCallback,
          runCallback: (id: number, data: unknown) => callbacks.get(id)?.(data),
          convertFileSrc: (path: string) => window.__E2E_VIDEO_URL__ ?? `${assetOrigin}/${encodeURIComponent(path)}`,
        },
        __TAURI_EVENT_PLUGIN_INTERNALS__: {
          unregisterListener: (_event: string, id: number) => {
            listeners.delete(id);
            unregisterCallback(id);
          },
        },
      });
    },
    { spec, assetOrigin: ASSET_ORIGIN, label },
  );
  return { pageErrors };
}

/** Records a short synthetic WebM in the page (canvas + MediaRecorder, no binary fixture, Law 19)
 * and makes every video src resolve to it. Call after `page.goto`. `audio`: adds a 440 Hz Opus track
 * (SPEC-012 decodes the video's audio in the WebView). */
export const useSyntheticVideo = (page: Page, ms = 800, audio = false) =>
  page.evaluate(async ([ms, audio]) => {
    const record = async () => {
      const canvas = document.createElement("canvas");
      canvas.width = canvas.height = 64;
      const ctx = canvas.getContext("2d");
      if (!ctx) throw new Error("canvas 2d unavailable");
      const stream = canvas.captureStream(30);
      const ac = audio ? new AudioContext() : null;
      if (ac) {
        const osc = ac.createOscillator();
        const dest = ac.createMediaStreamDestination();
        osc.connect(dest);
        osc.start();
        stream.addTrack(dest.stream.getAudioTracks()[0]);
      }
      const rec = new MediaRecorder(stream, { mimeType: audio ? "video/webm;codecs=vp8,opus" : "video/webm;codecs=vp8" });
      const chunks: Blob[] = [];
      rec.ondataavailable = (e) => chunks.push(e.data);
      const stopped = new Promise((resolve) => (rec.onstop = resolve));
      let frame = 0;
      const draw = setInterval(() => {
        ctx.fillStyle = frame++ % 2 ? "#202020" : "#404040";
        ctx.fillRect(0, 0, 64, 64);
      }, 33);
      rec.start();
      await new Promise((resolve) => setTimeout(resolve, ms));
      rec.stop();
      clearInterval(draw);
      await stopped;
      await ac?.close();
      return new Blob(chunks, { type: "video/webm" });
    };
    // Under load the recorder sometimes yields an audio track that does not decode or is cut short:
    // re-record (the app's own undecodable-audio path is tested on purpose with audio = false).
    const audioOk = async (blob: Blob) => {
      try {
        const decoded = await new OfflineAudioContext(1, 1, 44_100).decodeAudioData(await blob.arrayBuffer());
        return decoded.duration * 1000 >= ms / 2;
      } catch {
        return false;
      }
    };
    let blob = await record();
    for (let i = 0; audio && i < 3 && !(await audioOk(blob)); i++) blob = await record();
    window.__E2E_VIDEO_URL__ = URL.createObjectURL(blob);
  }, [ms, audio] as const);

export const setReply =(page: Page, cmd: string, reply: MockReply) =>
  page.evaluate(([cmd, reply]) => void ((window.__E2E_SPEC__ ??= {})[cmd] = reply), [cmd, reply] as const);

export const ipcCalls = (page: Page, cmd: string) =>
  page.evaluate((cmd) => (window.__E2E_CALLS__ ?? []).filter((c) => c.cmd === cmd), cmd);

type Ipc = typeof import("../src/lib/ipc");

/** Runs `fn` in the page with the app's real ipc module (src/lib/ipc.ts, served by Vite): contract tests of a
 * fake through the client the screens use. Returns `fn`'s result, or `{ rejected: AppError }`. */
export const withIpc = <T,>(page: Page, fn: (ipc: Ipc, arg: string) => Promise<T>, arg: string | null) =>
  page.evaluate(
    async ([src, arg]) => {
      const ipc = (await import("/src/lib/ipc.ts" as string)) as Ipc;
      return (new Function(`return ${src}`)() as typeof fn)(ipc, arg ?? "").catch((e: unknown) => ({ rejected: e }));
    },
    [fn.toString(), arg] as const,
  );
