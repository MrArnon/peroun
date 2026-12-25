import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { live, mocks, resetApi } from "../workspace/helpers";

const touched = vi.hoisted(() => ({
  touchedFiles: vi.fn((_items: unknown, _cwd: string) => ({
    inside: ["/repo/alpha/fake-one.ts"],
    outside: [] as string[],
  })),
}));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/changes/touched", () => touched);

await import("../../src/api");

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  touched.touchedFiles.mockClear();
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

test("changes_count_is_computed_once_per_items", async () => {
  localStorage.setItem(
    "peroun.workspace.layout",
    JSON.stringify({ panes: [{ tabs: ["chat:s-1"], active: "chat:s-1" }], focus: 0 }),
  );
  mocks.agentList.mockResolvedValue([live("s-1", "/repo/alpha", "ready")]);
  const App = (await import("../../src/App")).default;
  render(<App />);
  const pane = await screen.findByRole("region", { name: "Pane 1" });
  const button = await within(pane).findByRole("button", { name: "Changes, 1 file" });

  fireEvent.click(button);
  await waitFor(() => expect(within(pane).getAllByRole("tab")).toHaveLength(2));
  fireEvent.click(within(pane).getAllByRole("tab")[0]);
  await within(pane).findByRole("button", { name: "Changes, 1 file" });

  const calls = touched.touchedFiles.mock.calls;
  expect(calls.length).toBeGreaterThan(0);
  const distinct = new Set(calls.map(([items]) => items));
  expect(calls.length).toBe(distinct.size);
});
