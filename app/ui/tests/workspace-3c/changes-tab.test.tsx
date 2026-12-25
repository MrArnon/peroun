import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { LiveSession } from "../../src/api";
import {
  changesTabId,
  initialWorkspace,
  layoutOf,
  reduce,
  type WorkspaceState,
} from "../../src/workspace/store";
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
vi.mock("../../src/changes/ChangesView", async () => {
  const { createElement } = await import("react");
  return {
    default: (p: { sessionKey: string; cwd: string }) =>
      createElement("p", null, `Fake changes view for ${p.sessionKey} in ${p.cwd}`),
  };
});

await import("../../src/api");

const LAYOUT_KEY = "peroun.workspace.layout";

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
  touched.touchedFiles.mockClear();
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

const seed = async () => {
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({
      panes: [
        { tabs: ["chat:s-1", "chat:s-9"], active: "chat:s-1" },
        { tabs: ["chat:s-8"], active: "chat:s-8" },
      ],
      focus: 1,
    }),
  );
  mocks.agentList.mockResolvedValue([
    live("s-1", "/repo/alpha", "ready"),
    live("s-9", "/repo/beta", "ready"),
    live("s-8", "/repo/gamma", "ready"),
  ]);
  await renderApp();
  const pane = await screen.findByRole("region", { name: "Pane 1" });
  await within(pane).findByRole("tab", { name: /alpha/ });
  await within(pane).findByRole("tab", { name: /beta/ });
  return pane;
};

const tabNames = (pane: HTMLElement) =>
  within(pane)
    .getAllByRole("tab")
    .map((t) => t.textContent ?? "");

const changesButton = (pane: HTMLElement) =>
  within(pane).findByRole("button", { name: "Changes, 3 files" });

test("changes_button_counts_files", async () => {
  const pane = await seed();
  expect(await changesButton(pane)).toBeInTheDocument();
  expect(touched.touchedFiles).toHaveBeenCalledWith(expect.any(Array), "/repo/alpha");
});

test("changes_opens_beside_the_chat", async () => {
  const pane = await seed();
  fireEvent.click(await changesButton(pane));

  const tab = await within(pane).findByRole("tab", { name: /Changes — alpha/ });
  expect(tab).toHaveAttribute("aria-selected", "true");
  const names = tabNames(pane);
  expect(names).toHaveLength(3);
  expect(names[0]).toMatch(/alpha/);
  expect(names[0]).not.toMatch(/Changes/);
  expect(names[1]).toMatch(/Changes — alpha/);
  expect(names[2]).toMatch(/beta/);
  const other = screen.getByRole("region", { name: "Pane 2" });
  expect(within(other).queryByRole("tab", { name: /Changes/ })).toBeNull();

  const chatTab = within(pane)
    .getAllByRole("tab", { name: /alpha/ })
    .find((t) => !/Changes/.test(t.textContent ?? "")) as HTMLElement;
  fireEvent.click(chatTab);
  await waitFor(() => expect(chatTab).toHaveAttribute("aria-selected", "true"));

  fireEvent.click(await changesButton(pane));
  await waitFor(() =>
    expect(within(pane).getByRole("tab", { name: /Changes — alpha/ })).toHaveAttribute(
      "aria-selected",
      "true",
    ),
  );
  expect(within(pane).getAllByRole("tab", { name: /Changes — alpha/ })).toHaveLength(1);
  expect(tabNames(pane)).toHaveLength(3);
});

test("changes_tab_renders_the_slot", async () => {
  const pane = await seed();
  fireEvent.click(await changesButton(pane));
  await within(pane).findByRole("tab", { name: /Changes — alpha/ });

  await waitFor(() => {
    const fallback = within(pane).queryByText("Loading changes…");
    const view = within(pane).queryByText(/Fake changes view for/);
    expect(fallback ?? view).not.toBeNull();
  });
  expect(
    await within(pane).findByText("Fake changes view for s-1 in /repo/alpha"),
  ).toBeInTheDocument();
});

const session = (key: string, cwd: string): LiveSession =>
  ({ ...live(key, cwd, "ready") }) as unknown as LiveSession;

test("changes_tabs_are_not_saved", () => {
  expect(changesTabId("s-1")).toBe("changes:s-1");

  const sessions = [session("s-1", "/repo/alpha"), session("s-9", "/repo/beta")];
  const start = {
    ...initialWorkspace(),
    tabs: sessions.map((s) => ({
      id: `chat:${s.key}`,
      kind: "chat" as const,
      key: s.key,
      title: s.key,
      cwd: s.cwd,
    })),
    panes: [{ id: 1, tabs: ["chat:s-1", "chat:s-9"], active: "chat:s-1", error: null }],
    focus: 1,
    live: sessions,
    chatSessions: Object.fromEntries(sessions.map((s) => [s.key, s])),
    nextPane: 2,
  } as unknown as WorkspaceState;

  const opened = reduce(start, { type: "openChanges", key: "s-1", cwd: "/repo/alpha" });
  expect(opened.tabs.some((t) => t.id === "changes:s-1" && t.kind === "changes")).toBe(true);
  expect(opened.panes[0].tabs).toEqual(["chat:s-1", "changes:s-1", "chat:s-9"]);

  const layout = layoutOf(opened);
  expect(layout.panes[0].tabs).toEqual(["chat:s-1", "chat:s-9"]);
  expect(JSON.stringify(layout)).not.toContain("changes:");
});
