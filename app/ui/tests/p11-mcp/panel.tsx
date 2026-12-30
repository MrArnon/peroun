import { act, screen, waitFor, within } from "@testing-library/react";
import { vi } from "vitest";
import * as recheck from "../../src/workspace/mcpRecheck";
import * as watch from "../../src/workspace/mcpWatch";
import { ext, liveByKey, resetExtApi } from "../extensions/mcp/mocks";
import { innermost, upTo } from "../extensions/mcp/render";
import { row, type Status } from "../p10-mcp/harness";
import { live, mocks, resetApi } from "../workspace/helpers";
import { switchOf } from "./support";

export const PROBLEMS = "Problems in open sessions";

type Exit = { id: string; code: number | null };
const exits: ((p: Exit) => void)[] = [];
const used: string[] = [];

// The page's api and the extensions' api, the pty's end caught from either.
export const resetPanelApis = (auto: boolean) => {
  resetApi();
  resetExtApi();
  ext.agentList = mocks.agentList;
  exits.length = 0;
  const onExit = vi.fn((cb: (p: Exit) => void) => {
    exits.push(cb);
    return Promise.resolve(() => {
      const at = exits.indexOf(cb);
      if (at >= 0) exits.splice(at, 1);
    });
  });
  mocks.onPtyExit = onExit;
  ext.onPtyExit = onExit;
  switchOf(recheck).setAutoAuthReconnect(auto);
};

export const endPanelTest = () => {
  for (const key of used.splice(0)) watch.dropSession(key);
  recheck.startRecheck().stop();
  switchOf(recheck).setAutoAuthReconnect(true);
};

// Sessions agentList() holds, each with the live rows its status answers.
export const openSessions = (sessions: [string, string, [string, Status][]][]) => {
  for (const [key] of sessions) used.push(key);
  mocks.agentList.mockResolvedValue(sessions.map(([key, cwd]) => live(key, cwd, "ready")));
  act(() => {
    for (const [key, cwd, servers] of sessions) {
      const rows = servers.map(([name, status]) => row(name, status));
      liveByKey.set(key, rows);
      watch.setFromReady(key, cwd, rows);
    }
  });
};

// A reconnect of a server in a session makes its next status answer `connected`.
export const reconnectConnects = () =>
  ext.agentMcpReconnect.mockImplementation(async (key: string, name: string) => {
    liveByKey.set(
      key,
      (liveByKey.get(key) ?? []).map((r) => (r.name === name ? row(name, "connected") : r)),
    );
  });

export const ptyEnded = (id: string, code: number | null) =>
  act(async () => {
    mocks.ptyList.mockResolvedValue([{ id, sessionId: "", exited: code, title: "" }]);
    for (const cb of [...exits]) cb({ id, code });
    await new Promise((resolve) => setTimeout(resolve, 20));
  });

// The section around its title that holds every named server.
export const problemSection = async (...names: string[]) => {
  const title = await screen.findByText(PROBLEMS);
  return upTo(title, (el) => names.every((name) => el.textContent?.includes(name)));
};

// The problem row of one server: the nearest block around its name with its own button.
export const problemRow = (name: string) =>
  waitFor(() =>
    upTo(
      innermost(
        upTo(screen.getByText(PROBLEMS), (el) => !!el.textContent?.includes(name)),
        name,
      ),
      (el) => within(el).queryAllByRole("button", { name: /Reconnect|Sign in/ }).length > 0,
    ),
  );

export const loginCalls = () => ext.extMcpLogin.mock.calls as unknown[][];
