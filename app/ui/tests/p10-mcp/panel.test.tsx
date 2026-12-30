import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as watch from "../../src/workspace/mcpWatch";
import {
  ext,
  freshFolder,
  jobResults,
  listResult,
  liveByKey,
  resetExtApi,
  server,
} from "../extensions/mcp/mocks";
import {
  checkNow,
  expectShape,
  hasWord,
  innermost,
  renderPanel,
  rowOf,
  serverList,
  upTo,
} from "../extensions/mcp/render";
import { live, mocks, resetApi } from "../workspace/helpers";
import { answerAfterReconnect, ERROR_LINE, firstAnswer, readyRows, row, SERVER } from "./harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/extensions/api", async () =>
  (await import("../extensions/mcp/mocks")).createExtApiMock(),
);

const PROBLEMS = "Problems in open sessions";
const ADDED = "Added by a plugin or the agent";
const used: string[] = [];

const openSessions = (sessions: [string, string][]) => {
  for (const [key] of sessions) used.push(key);
  mocks.agentList.mockResolvedValue(sessions.map(([key, cwd]) => live(key, cwd, "ready")));
};

beforeEach(() => {
  resetApi();
  resetExtApi();
  ext.agentList = mocks.agentList;
});

afterEach(() => {
  for (const key of used.splice(0)) watch.dropSession(key);
  cleanup();
});

const base = (folder: string) => folder.split("/").at(-1) ?? folder;

// The section around its title that holds the server's row.
const problemSection = async (...names: string[]) => {
  const title = await screen.findByText(PROBLEMS);
  return upTo(title, (el) => names.every((name) => el.textContent?.includes(name)));
};

// The problem row of one server: the nearest block around its name with its Reconnect or
// Sign in button.
const problemRow = (section: HTMLElement, name: string) =>
  upTo(
    innermost(section, name),
    (el) => within(el).queryAllByRole("button", { name: /Reconnect|Sign in/ }).length > 0,
  );

test("problems_list_servers_without_a_configured_row", async () => {
  const folder = freshFolder("alpha");
  openSessions([["p1", folder]]);
  const rows = [
    ...firstAnswer("A"),
    row("srv-a", "failed", "could not reach it"),
    row("plugin:sample-plugin:docs", "needs-auth"),
  ];
  liveByKey.set("p1", rows);
  jobResults.set("job-list", listResult([server("srv-a", "connected")]));
  act(() => watch.setFromStatus("p1", folder, rows));
  renderPanel({ folder });
  await checkNow("srv-a");

  const section = await problemSection(SERVER, "plugin:sample-plugin:docs", "srv-a");
  expect(section.contains(serverList())).toBe(false);
  expect(
    section.compareDocumentPosition(serverList()) & Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBeTruthy();

  const plugin = problemRow(section, SERVER);
  expect(hasWord(plugin, "Failed")).toBe(true);
  expectShape(plugin, "problem", "Failed");
  expect(plugin.textContent).toContain(base(folder));
  expect(plugin.textContent).toContain(ERROR_LINE);
  expect(plugin.textContent).toContain(ADDED);
  expect(within(plugin).getAllByRole("button", { name: /Reconnect/ }).length).toBeGreaterThan(0);

  const signIn = problemRow(section, "plugin:sample-plugin:docs");
  expect(signIn.textContent).toContain("Needs sign-in");
  expectShape(signIn, "attention", "Needs sign-in");
  expect(signIn.textContent).toContain(ADDED);

  const configured = problemRow(section, "srv-a");
  expect(hasWord(configured, "Failed")).toBe(true);
  expect(configured.textContent).toContain("could not reach it");
  expect(configured.textContent).not.toContain(ADDED);

  // Every session reconnected: the section goes.
  const connected = [row(SERVER, "connected"), row("srv-a", "connected")];
  liveByKey.set("p1", connected);
  act(() => watch.setFromStatus("p1", folder, connected));
  await waitFor(() => expect(screen.queryByText(PROBLEMS)).toBeNull());
  expect(rowOf("srv-a")).toBeInTheDocument();
});

test("configured_rows_use_the_watcher_s_rows", async () => {
  const folder = freshFolder("beta");
  openSessions([
    ["c1", folder],
    ["c2", folder],
  ]);
  // c1 never answers: its badge can only come from the watcher's rows.
  ext.agentMcpStatus.mockImplementation((key: string) =>
    key === "c1" ? new Promise(() => {}) : Promise.resolve(liveByKey.get(key) ?? []),
  );
  liveByKey.set("c2", [row("srv-b", "failed", "could not reach it")]);
  jobResults.set(
    "job-list",
    listResult([server("srv-a", "connected"), server("srv-b", "connected")]),
  );
  act(() => watch.setFromReady("c1", folder, [row("srv-a", "failed")]));
  renderPanel({ folder });
  await checkNow("srv-a");

  await waitFor(() => expect(rowOf("srv-a").textContent).toMatch(/in 1 open session\b/));
  expect(within(rowOf("srv-a")).getAllByText("Failed").length).toBeGreaterThan(0);
  expectShape(rowOf("srv-a"), "problem", "Failed");

  // The panel's own ask lands in the watcher.
  await waitFor(() =>
    expect(watch.problems().find((p) => p.name === "srv-b")?.sessions).toEqual([
      { key: "c2", cwd: folder, error: "could not reach it" },
    ]),
  );
  await waitFor(() =>
    expect(within(rowOf("srv-b")).getAllByText("Failed").length).toBeGreaterThan(0),
  );

  act(() => watch.setFromStatus("c1", folder, [row("srv-a", "connected")]));
  await waitFor(() => expect(rowOf("srv-a").textContent).not.toContain("Failed"));
  expect(within(rowOf("srv-a")).getAllByText("Connected").length).toBeGreaterThan(0);
  expectShape(rowOf("srv-a"), "ok", "Connected");
});

test("a_reconnect_reaches_every_problem_session", async () => {
  const alpha = freshFolder("alpha");
  const beta = freshFolder("beta");
  const gamma = freshFolder("gamma");
  openSessions([
    ["rA", alpha],
    ["rB", beta],
    ["rC", gamma],
  ]);
  liveByKey.set("rA", firstAnswer("A"));
  liveByKey.set("rB", firstAnswer("B"));
  liveByKey.set("rC", [row(SERVER, "connected")]);
  act(() => {
    watch.setFromReady("rA", alpha, readyRows("A"));
    watch.setFromReady("rB", beta, readyRows("B"));
    watch.setFromReady("rC", gamma, [row(SERVER, "connected")]);
  });
  renderPanel({ folder: alpha });
  const section = await problemSection(SERVER);
  const plugin = problemRow(section, SERVER);

  liveByKey.set("rA", answerAfterReconnect("A"));
  liveByKey.set("rB", answerAfterReconnect("A"));
  const asked = ext.agentMcpStatus.mock.calls.length;
  fireEvent.click(within(plugin).getAllByRole("button", { name: /Reconnect/ })[0]);

  await waitFor(() => {
    expect(ext.agentMcpReconnect).toHaveBeenCalledWith("rA", SERVER);
    expect(ext.agentMcpReconnect).toHaveBeenCalledWith("rB", SERVER);
  });
  expect(ext.agentMcpReconnect.mock.calls.map((c) => c[0])).not.toContain("rC");
  for (const key of ["rA", "rB"]) {
    await waitFor(() => {
      const at = ext.agentMcpStatus.mock.calls.findIndex((c, i) => i >= asked && c[0] === key);
      expect(at).toBeGreaterThanOrEqual(0);
      const reconnected = ext.agentMcpReconnect.mock.calls.findIndex((c) => c[0] === key);
      expect(ext.agentMcpStatus.mock.invocationCallOrder[at]).toBeGreaterThan(
        ext.agentMcpReconnect.mock.invocationCallOrder[reconnected],
      );
    });
  }
  await waitFor(() => expect(watch.problems()).toEqual([]));
  await waitFor(() => expect(screen.queryByText(PROBLEMS)).toBeNull());

  // At most eight sessions a reconnect.
  cleanup();
  ext.agentMcpReconnect.mockClear();
  const folders = Array.from({ length: 9 }, (_, i) => freshFolder(`s${i}`));
  const sessions = folders.map((f, i): [string, string] => [`m${i}`, f]);
  openSessions(sessions);
  act(() => {
    for (const [key, cwd] of sessions) {
      liveByKey.set(key, firstAnswer("A"));
      watch.setFromReady(key, cwd, readyRows("A"));
    }
  });
  renderPanel({ folder: folders[0] });
  const many = problemRow(await problemSection(SERVER), SERVER);
  fireEvent.click(within(many).getAllByRole("button", { name: /Reconnect/ })[0]);
  await waitFor(() => expect(ext.agentMcpReconnect).toHaveBeenCalledTimes(8));
  await new Promise((resolve) => setTimeout(resolve, 200));
  const reached = ext.agentMcpReconnect.mock.calls.map((c) => c[0]);
  expect(reached).toHaveLength(8);
  expect(new Set(reached).size).toBe(8);
  for (const call of ext.agentMcpReconnect.mock.calls) expect(call[1]).toBe(SERVER);
});
