import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as recheck from "../../src/workspace/mcpRecheck";
import * as watch from "../../src/workspace/mcpWatch";
import {
  ALPHA,
  BETA,
  barButton,
  ext,
  GAMMA,
  mocks,
  NAME,
  nav,
  noBarButton,
  OTHER,
  openSessions,
  PLUGINS,
  problemList,
  problemListGone,
  ptyEnded,
  ready,
  reconnectConnects,
  renderApp,
  resetAll,
  sidebar,
  stored,
} from "./harness";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/extensions/api", async () => (await import("./harness")).createExtMock());
vi.mock("../../src/extensions/plugins/PluginsPanel", async () =>
  (await import("../extensions/shell/helpers")).panelMock("PluginsPanel", "plugins"),
);
vi.mock("../../src/extensions/marketplaces/MarketplacesPanel", async () =>
  (await import("../extensions/shell/helpers")).panelMock("MarketplacesPanel", "marketplaces"),
);

const KEYS = ["e1", "e2", "e3"];

beforeEach(() => {
  resetAll();
  recheck.setAutoAuthReconnect(true);
});

afterEach(() => {
  for (const key of KEYS) watch.dropSession(key);
  recheck.startRecheck().stop();
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const reconnectedPairs = () => ext.agentMcpReconnect.mock.calls.map((c) => [c[0], c[1]]);

test("a_server_sign_in_reconnects_everywhere_end_to_end", async () => {
  openSessions([
    ["e1", ALPHA, [[NAME, "needs-auth"]]],
    ["e2", BETA, [[NAME, "needs-auth"]]],
    ["e3", GAMMA, [[OTHER, "failed"]]],
  ]);
  reconnectConnects();
  ext.extMcpLogin.mockResolvedValue({ ptyId: "pty-mcp-login", hint: null, via: "login" });
  await renderApp();
  ready("e1", ALPHA, [[NAME, "needs-auth"]]);
  ready("e2", BETA, [[NAME, "needs-auth"]]);
  ready("e3", GAMMA, [[OTHER, "failed"]]);

  // The marker names both problems; pressing it opens the list of problems.
  const marker = await waitFor(() =>
    barButton(`${PLUGINS}: ${NAME} needs sign-in in 2 sessions, ${OTHER} failed in 1 session`),
  );
  fireEvent.click(marker);
  const list = await problemList();
  expect(within(list).queryByText("Not checked yet", { exact: false })).toBeNull();
  const signIn = within(list).getByRole("button", { name: `Sign in to ${NAME}` });
  expect(within(list).getByRole("button", { name: `Reconnect ${OTHER}` })).toBeInTheDocument();

  // Lane C's row opens the login in a terminal tab of the workspace, and reconnects nothing yet.
  await act(async () => {
    fireEvent.click(signIn);
  });
  await waitFor(() => expect(ext.extMcpLogin).toHaveBeenCalledTimes(1));
  const [name, folder, , , agent] = ext.extMcpLogin.mock.calls[0];
  expect([name, folder, agent]).toEqual([NAME, ALPHA, undefined]);
  expect(await screen.findByRole("tab", { name: new RegExp(`Sign in: ${NAME}`) })).toBeVisible();
  expect(ext.agentMcpReconnect).not.toHaveBeenCalled();

  // The tab's clean end reconnects the server in every session that needs it, over the watcher.
  await ptyEnded("pty-mcp-login", 0);
  await waitFor(() =>
    expect(reconnectedPairs()).toEqual(
      expect.arrayContaining([
        ["e1", NAME],
        ["e2", NAME],
      ]),
    ),
  );
  expect(reconnectedPairs().filter(([, n]) => n === NAME)).toHaveLength(2);
  expect(reconnectedPairs().map(([, n]) => n)).not.toContain(OTHER);
  await waitFor(() => expect(watch.problems().map((p) => p.name)).toEqual([OTHER]));
  await waitFor(() => barButton(`${PLUGINS}: ${OTHER} failed in 1 session$`));
  const after = await problemList();
  await waitFor(() =>
    expect(within(after).queryByRole("button", { name: `Sign in to ${NAME}` })).toBeNull(),
  );
  expect(within(after).getByRole("button", { name: `Reconnect ${OTHER}` })).toBeInTheDocument();
  expect(mocks.agentStart).not.toHaveBeenCalled();
});

test("a_hidden_plugins_button_returns_with_a_problem_end_to_end", async () => {
  openSessions([["e1", ALPHA, [[OTHER, "connected"]]]]);
  await renderApp();
  ready("e1", ALPHA, [[OTHER, "connected"]]);

  // Lane E: hidden from the bar's checklist.
  fireEvent.contextMenu(nav(), { clientX: 12, clientY: 80 });
  const menu = await screen.findByRole("menu", { name: "Activity bar buttons" });
  await act(async () => {
    fireEvent.click(
      within(menu).getByRole("menuitemcheckbox", { name: new RegExp(`^${PLUGINS}`) }),
    );
  });
  await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
  await waitFor(() => noBarButton(PLUGINS));
  expect(stored()).toEqual(["extensions"]);

  // Lane C's problem list: a failed server brings the button back, and it opens the list.
  ext.agentMcpStatus.mockImplementation(async () => [
    { name: OTHER, status: "failed", source: null, scope: null, error: "could not reach it" },
  ]);
  ready("e1", ALPHA, [[OTHER, "failed"]]);
  const marker = await waitFor(() => barButton(`${PLUGINS}: ${OTHER} failed in 1 session`));
  fireEvent.click(marker);
  const list = await problemList();
  expect(sidebar()).toBeVisible();
  const reconnect = within(list).getByRole("button", { name: `Reconnect ${OTHER}` });

  // Its Reconnect clears the problem: the list goes, the button hides again, the view stays.
  ext.agentMcpStatus.mockImplementation(async () => [
    { name: OTHER, status: "connected", source: null, scope: null, error: null },
  ]);
  await act(async () => {
    fireEvent.click(reconnect);
  });
  await waitFor(() => expect(ext.agentMcpReconnect).toHaveBeenCalledWith("e1", OTHER));
  await waitFor(() => expect(watch.problems()).toEqual([]));
  await problemListGone();
  await waitFor(() => noBarButton(PLUGINS));
  expect(sidebar()).toBeVisible();
  expect(stored()).toEqual(["extensions"]);
});
