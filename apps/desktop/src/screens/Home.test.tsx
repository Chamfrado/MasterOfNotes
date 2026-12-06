import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../components/ui";
import * as ipc from "../lib/ipc";
import { NavContext } from "../nav";
import { Home } from "./Home";

vi.mock("../lib/ipc", () => ({
  getSettings: vi.fn(),
  listSongs: vi.fn(),
  updateSettings: vi.fn(),
}));

const navigate = vi.fn();
const base = {
  libraryFolder: "C:/Karaoke",
  noiseFloorDbfs: -60,
  inputDeviceId: null,
  videoVolume: 0.8,
  leakCheck: { deviceId: null, videoVolume: 0.8, passed: true, atMs: 1 },
  autoCheckUpdates: false,
  updateConsentAsked: true,
} as ipc.AppSettings;
const song = (over: Partial<ipc.Song>) => ({ id: "s1", title: "Aquarela", available: true, playable: "yes", referenceStatus: "none", ...over }) as ipc.Song;

const renderHome = () =>
  render(
    <NavContext.Provider value={{ route: { name: "home" }, navigate, replace: vi.fn(), back: vi.fn() }}>
      <ToastProvider>
        <Home />
      </ToastProvider>
    </NavContext.Provider>,
  );
/** The step's list item, found by its title. */
const step = async (title: string) => (await screen.findByRole("heading", { name: new RegExp(`^${title}`) })).closest("li")!;

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(ipc.getSettings).mockResolvedValue(base);
  vi.mocked(ipc.listSongs).mockResolvedValue([song({ referenceStatus: "validated" })]);
});

describe("Home → Preparação (UX-01)", () => {
  it("three steps in order; all done only with a checked reference and the leak test passed", async () => {
    renderHome();
    const items = within(await screen.findByRole("list")).getAllByRole("heading").map((h) => h.textContent);
    expect(items).toEqual(["Biblioteca (pronto)", "Uma música com referência (pronto)", "Microfone (pronto)"]);
    expect(within(await step("Uma música com referência")).getByText("1 música com referência conferida.")).toBeInTheDocument();
    expect(within(await step("Microfone")).getByText("Calibrado e aprovado no teste de vazamento.")).toBeInTheDocument();
  });

  it("calibrated but no leak test: the mic step is pending and says what is missing", async () => {
    vi.mocked(ipc.getSettings).mockResolvedValue({ ...base, leakCheck: null });
    renderHome();
    const mic = await step("Microfone");
    expect(within(mic).getByRole("heading")).toHaveTextContent("Microfone (pendente)");
    expect(within(mic).getByText("Falta o teste de vazamento, obrigatório para valer ranking.")).toBeInTheDocument();
    await userEvent.click(within(mic).getByRole("button", { name: "Fazer o teste" }));
    expect(navigate).toHaveBeenCalledWith({ name: "mic" });
  });

  it("no checked reference: 'Preparar referência' goes to the library; an experimental one → 'Conferir referência' opens it", async () => {
    vi.mocked(ipc.listSongs).mockResolvedValue([song({ referenceStatus: "none" })]);
    const { unmount } = renderHome();
    let ref = await step("Uma música com referência");
    expect(within(ref).getByRole("heading")).toHaveTextContent("(pendente)");
    await userEvent.click(within(ref).getByRole("button", { name: "Preparar referência" }));
    expect(navigate).toHaveBeenCalledWith({ name: "library" });
    unmount();

    vi.mocked(ipc.listSongs).mockResolvedValue([song({ id: "s2", title: "Lua de Papel", referenceStatus: "experimental" })]);
    renderHome();
    ref = await step("Uma música com referência");
    expect(within(ref).getByText(/A referência de “Lua de Papel” falta conferir/)).toBeInTheDocument();
    await userEvent.click(within(ref).getByRole("button", { name: "Conferir referência" }));
    expect(navigate).toHaveBeenCalledWith({ name: "reference", songId: "s2" });
  });

  it("not calibrated: the mic step asks for both and its button is 'Calibrar'", async () => {
    vi.mocked(ipc.getSettings).mockResolvedValue({ ...base, noiseFloorDbfs: null, leakCheck: null });
    renderHome();
    const mic = await step("Microfone");
    expect(within(mic).getByText(/Calibre o microfone e faça o teste de vazamento/)).toBeInTheDocument();
    expect(within(mic).getByRole("button", { name: "Calibrar" })).toBeInTheDocument();
  });

  it("UX-18: the update question is a band of its own above the Preparação, not one of its steps", async () => {
    vi.mocked(ipc.getSettings).mockResolvedValue({ ...base, updateConsentAsked: false });
    renderHome();
    const consent = await screen.findByRole("region", { name: "Atualizações automáticas" });
    const setup = screen.getByRole("region", { name: "Preparação" });
    expect(setup).not.toContainElement(consent);
    expect(consent.compareDocumentPosition(setup) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
});
