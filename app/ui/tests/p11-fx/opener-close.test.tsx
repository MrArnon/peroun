import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { type ComponentType, useContext } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { type OpenTerminal, TerminalOpener } from "../../src/workspace/terminalOpener";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";

const h = vi.hoisted(() => ({ seen: [] as unknown[] }));

function SlotProbe() {
  h.seen.push(useContext(TerminalOpener));
  return null;
}
const probe = (name: string) => ({ [name]: SlotProbe, default: SlotProbe });

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/extensions/api", async () =>
  (await import("../extensions/shell/helpers")).createExtApiMock(),
);
vi.mock("../../src/quickopen/QuickOpenSlot", () => probe("QuickOpenSlot"));
vi.mock("../../src/explorer/ExplorerSlot", () => probe("ExplorerSlot"));
vi.mock("../../src/search/SearchSlot", () => probe("SearchSlot"));

beforeEach(() => {
  resetApi();
  h.seen.length = 0;
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});
afterEach(() => {
  cleanup();
  localStorage.clear();
});

test("close_removes_the_tab_of_that_terminal", async () => {
  const { default: App } = (await import("../../src/App")) as { default: ComponentType };
  mocks.ptyList.mockResolvedValue([
    { id: "pty-fake-old", sessionId: "", exited: 1, title: "Sign in: fake-agent" },
    { id: "pty-fake-new", sessionId: "", exited: null, title: "Sign in: fake-agent" },
  ]);
  render(<App />);
  await waitFor(() =>
    expect(screen.getAllByRole("tab", { name: /Sign in: fake-agent/ })).toHaveLength(2),
  );
  const opener = await waitFor(() => {
    const found = h.seen.find((o) => (o as OpenTerminal).close) as OpenTerminal | undefined;
    expect(found).toBeDefined();
    return found as OpenTerminal;
  });
  await act(async () => {
    opener.close?.("pty-fake-old");
    await new Promise((r) => setTimeout(r, 30));
  });
  await waitFor(() =>
    expect(screen.getAllByRole("tab", { name: /Sign in: fake-agent/ })).toHaveLength(1),
  );
  expect(mocks.ptyClose).toHaveBeenCalledWith("pty-fake-old");
  expect(mocks.ptyClose).not.toHaveBeenCalledWith("pty-fake-new");
});
