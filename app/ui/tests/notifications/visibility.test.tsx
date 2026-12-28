import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { LiveSession } from "../../src/api";
import {
  initialWorkspace,
  isSessionVisible,
  type Pane,
  type WorkspaceState,
} from "../../src/workspace/store";
import { installMatchMedia, tauri } from "../theme/harness";
import { listeners, live, mocks, resetApi } from "../workspace/helpers";

const notify = vi.hoisted(() => ({ notifyAttention: vi.fn(), setBadge: vi.fn() }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/notify", () => notify);

// Load the mocked api once so its factory does not reset mocks seeded inside the first test.
await import("../../src/api");

const LAYOUT_KEY = "peroun.workspace.layout";

const renderApp = async () => {
  const mod = (await import("../../src/App")) as { default: ComponentType };
  const App = mod.default;
  return render(<App />);
};

const ask = (requestId: string) => ({
  kind: "permissionRequest",
  requestId,
  toolName: "Bash",
  input: { command: "ls" },
  canAllowAlways: false,
});

const push = (sessionKey: string, event: Record<string, unknown>) =>
  act(() => {
    listeners.agentEvent?.({ sessionKey, event: event as { kind: string } });
  });

const seed = async (panes: { tabs: string[]; active: string }[]) => {
  localStorage.setItem(LAYOUT_KEY, JSON.stringify({ panes, focus: 0 }));
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "ready"),
    live("k2", "/work/beta", "ready"),
  ]);
  await renderApp();
  await screen.findByRole("tab", { name: /alpha/ });
  await screen.findByRole("tab", { name: /beta/ });
};

const betaCalls = () =>
  notify.notifyAttention.mock.calls.filter(([title]) => String(title).includes("beta"));

beforeEach(() => {
  resetApi();
  localStorage.clear();
  notify.notifyAttention.mockReset().mockResolvedValue(undefined);
  notify.setBadge.mockReset().mockResolvedValue(undefined);
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("notifies_when_the_tab_is_hidden_in_a_focused_window", async () => {
  await seed([{ tabs: ["chat:k1", "chat:k2"], active: "chat:k1" }]);
  expect(screen.getByRole("tab", { name: /alpha/ })).toHaveAttribute("aria-selected", "true");

  push("k2", ask("r1"));
  await waitFor(() =>
    expect(notify.notifyAttention).toHaveBeenCalledWith(
      expect.stringContaining("beta"),
      "needsYou",
      false,
      expect.any(String),
    ),
  );
  expect(betaCalls()).toHaveLength(1);
});

test("visible_in_another_pane_is_passed_as_visible", async () => {
  await seed([
    { tabs: ["chat:k1"], active: "chat:k1" },
    { tabs: ["chat:k2"], active: "chat:k2" },
  ]);
  const pane2 = screen.getByRole("region", { name: "Pane 2" });
  expect(within(pane2).getByRole("tab", { name: /beta/ })).toHaveAttribute("aria-selected", "true");

  push("k2", { kind: "turnEnd", isError: false, durationMs: 5 });
  await waitFor(() =>
    expect(notify.notifyAttention).toHaveBeenCalledWith(
      expect.stringContaining("beta"),
      "finished",
      true,
      expect.any(String),
    ),
  );
  for (const call of betaCalls()) expect(call[2]).toBe(true);
});

const pane = (id: number, tabs: string[], active: string | null = tabs[0] ?? null): Pane => ({
  id,
  tabs,
  active,
  error: null,
  size: 1,
});

const session = (key: string): LiveSession => ({
  key,
  cwd: `/work/${key}`,
  resumeId: null,
  agentSessionId: `agent-${key}`,
  profileId: null,
  state: "ready",
});

test("session_visible_helper", () => {
  const sessions = ["k1", "k2", "k3", "k4"].map(session);
  const open = sessions.slice(0, 3);
  const state: WorkspaceState = {
    ...initialWorkspace(),
    tabs: open.map((s) => ({
      id: `chat:${s.key}`,
      kind: "chat",
      key: s.key,
      title: s.key,
      cwd: s.cwd,
    })),
    panes: [pane(1, ["chat:k1", "chat:k2"]), pane(2, ["chat:k3"])],
    focus: 1,
    live: sessions,
    chatSessions: Object.fromEntries(sessions.map((s) => [s.key, s])),
    nextPane: 3,
  };

  expect(isSessionVisible(state, "k1")).toBe(true);
  expect(isSessionVisible(state, "k3")).toBe(true);
  expect(isSessionVisible(state, "k2")).toBe(false);
  expect(isSessionVisible(state, "k4")).toBe(false);
  expect(isSessionVisible(state, "unknown-key")).toBe(false);

  const switched: WorkspaceState = {
    ...state,
    panes: [pane(1, ["chat:k1", "chat:k2"], "chat:k2"), pane(2, ["chat:k3"])],
  };
  expect(isSessionVisible(switched, "k1")).toBe(false);
  expect(isSessionVisible(switched, "k2")).toBe(true);

  expect(isSessionVisible(initialWorkspace(), "k1")).toBe(false);
});
