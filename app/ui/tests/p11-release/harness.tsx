import { act, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { expect, vi } from "vitest";
import type { PtyExit } from "../../src/api";
import { ext, liveByKey, resetExtApi } from "../extensions/mcp/mocks";
import { row, type Status } from "../p10-mcp/harness";
import { installMatchMedia, tauri } from "../theme/harness";
import { listeners, live, mocks, resetApi } from "../workspace/helpers";

export const NAME = "docs-server";
export const OTHER = "notes-server";
export const ALPHA = "/work/alpha";
export const BETA = "/work/beta";
export const GAMMA = "/work/gamma";
export const PROBLEMS = "Problems in open sessions";
export const PLUGINS = "Plugins and MCP";
export const HIDDEN_KEY = "peroun.activityHidden";

// The extensions' api over the MCP panel's mocks; a command no test sets up stays pending.
export const createExtMock = () => {
  resetExtApi();
  return new Proxy(
    {},
    {
      get: (_t, name: string) => {
        if (name === "then" || name === "__esModule") return undefined;
        return (...args: unknown[]) => (ext[name] ? ext[name](...args) : new Promise(() => {}));
      },
      has: (_t, name: string) => name !== "then" && name !== "__esModule",
    },
  );
};

const exits = new Set<(p: PtyExit) => void>();

// Both apis fresh, every pty end heard, the theme and the stored choices cleared.
export const resetAll = () => {
  resetApi();
  resetExtApi();
  exits.clear();
  mocks.onPtyExit = vi.fn((cb: (p: PtyExit) => void) => {
    exits.add(cb);
    return Promise.resolve(() => {
      exits.delete(cb);
    });
  });
  ext.onPtyExit = mocks.onPtyExit;
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  localStorage.clear();
  sessionStorage.clear();
  window.dispatchEvent(new StorageEvent("storage", { key: HIDDEN_KEY }));
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
};

export const ptyEnded = (id: string, code: number | null) =>
  act(async () => {
    mocks.ptyList.mockResolvedValue([{ id, sessionId: "", exited: code, title: "" }]);
    for (const cb of [...exits]) cb({ id, code });
    await new Promise((resolve) => setTimeout(resolve, 20));
  });

export const renderApp = async () => {
  const App = ((await import("../../src/App")) as { default: ComponentType }).default;
  const view = render(<App />);
  await waitFor(() => expect(listeners.agentEvent).not.toBeNull());
  return view;
};

export type Open = [key: string, cwd: string, servers: [string, Status][]];

// Sessions the core lists, each reporting its servers in its ready frame and in its status.
export const openSessions = (sessions: Open[]) => {
  mocks.agentList.mockResolvedValue(sessions.map(([key, cwd]) => live(key, cwd, "ready")));
  for (const [key, , servers] of sessions)
    liveByKey.set(
      key,
      servers.map(([name, status]) => row(name, status)),
    );
};

export const ready = (key: string, cwd: string, servers: [string, Status][]) =>
  act(() => {
    listeners.agentEvent?.({
      sessionKey: key,
      event: {
        kind: "ready",
        agentSessionId: `agent-${key}`,
        model: "m",
        permissionMode: "default",
        cwd,
        mcpServers: servers.map(([name, status]) => ({ name, status })),
        slashCommands: [],
      },
    });
  });

// A reconnect of a server in a session makes its next status answer `connected`.
export const reconnectConnects = () =>
  ext.agentMcpReconnect.mockImplementation(async (key: string, name: string) => {
    liveByKey.set(
      key,
      (liveByKey.get(key) ?? []).map((r) => (r.name === name ? row(name, "connected") : r)),
    );
  });

export const nav = () => screen.getByRole("navigation", { name: "Activity" });
export const barButton = (name: string | RegExp) =>
  within(nav()).getByRole("button", {
    name: typeof name === "string" ? new RegExp(`^${name}`) : name,
  });
export const noBarButton = (name: string) =>
  expect(
    within(nav()).queryByRole("button", { name: new RegExp(`^${name}`), hidden: true }),
  ).toBeNull();

export const sidebar = () => screen.getByRole("complementary", { name: PLUGINS });

// The problem list under its title, while it shows.
export const problemList = async () => {
  const title = await within(sidebar()).findByText(PROBLEMS);
  return title.closest("section") as HTMLElement;
};

export const problemListGone = () =>
  waitFor(() => expect(within(sidebar()).queryByText(PROBLEMS)).toBeNull());

export const stored = (): unknown => JSON.parse(localStorage.getItem(HIDDEN_KEY) ?? "null");

export { ext, liveByKey, mocks };
