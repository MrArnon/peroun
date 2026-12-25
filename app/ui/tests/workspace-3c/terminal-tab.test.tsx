import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { live, mocks, resetApi } from "../workspace/helpers";

const touched = vi.hoisted(() => ({
  touchedFiles: vi.fn(() => ({
    inside: ["/repo/alpha/fake-one.ts", "/repo/alpha/fake-two.ts"],
    outside: ["/elsewhere/fake-three.ts"],
  })),
}));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/changes/touched", () => touched);

await import("../../src/api");

const renderApp = async () => {
  const mod = await import("../../src/App");
  const App = mod.default;
  return render(<App />);
};

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  mocks.ptyOpenShell = vi.fn().mockResolvedValue("pty-fake-1");
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

const seed = async () => {
  localStorage.setItem(
    "peroun.workspace.layout",
    JSON.stringify({ panes: [{ tabs: ["chat:s-1"], active: "chat:s-1" }], focus: 0 }),
  );
  mocks.agentList.mockResolvedValue([live("s-1", "/repo/alpha", "ready")]);
  await renderApp();
  const pane = await screen.findByRole("region", { name: "Pane 1" });
  await within(pane).findByRole("tab", { name: /alpha/ });
  return pane;
};

const terminalButton = (pane: HTMLElement) =>
  within(pane).findByRole("button", { name: "Open a terminal in this folder" });

test("terminal_opens_in_the_folder", async () => {
  const pane = await seed();
  fireEvent.click(await terminalButton(pane));

  await waitFor(() =>
    expect(mocks.ptyOpenShell).toHaveBeenCalledWith("/repo/alpha", { cols: 120, rows: 30 }),
  );
  expect(mocks.ptyOpenShell).toHaveBeenCalledTimes(1);
  const tab = await within(pane).findByRole("tab", { name: /Terminal — alpha/ });
  expect(tab).toHaveAttribute("aria-selected", "true");
  expect(within(pane).getAllByRole("tab")).toHaveLength(2);
  expect(within(pane).queryByRole("alert")).toBeNull();
});

test("terminal_failure_shows_in_the_pane", async () => {
  mocks.ptyOpenShell = vi.fn().mockRejectedValue(new Error("Not a folder Peroun knows"));
  const pane = await seed();
  fireEvent.click(await terminalButton(pane));

  expect(await within(pane).findByRole("alert")).toHaveTextContent("Not a folder Peroun knows");
  expect(within(pane).queryByRole("tab", { name: /Terminal/ })).toBeNull();
  expect(within(pane).getAllByRole("tab")).toHaveLength(1);
});
