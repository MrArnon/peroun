import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { LiveSession } from "../../src/api";
import { useActivityReport } from "../../src/workspace/activityReport";
import { setContinues } from "../../src/workspace/continuesList";
import { initialWorkspace, reduce, type WorkspaceState } from "../../src/workspace/store";
import { renderSettings } from "../p12-settings/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import { installPowerMocks } from "./power";

vi.mock("../../src/ui/platform", () => ({ osName: () => "mac" }));
vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
await import("../../src/api");

type Ref = { key: string; name: string; kind: string; state: string; at?: number | null };
type Report = { sessions: Ref[]; keepAwake: boolean; displaySleep: boolean; quitGuard: boolean };

const names = (key: string) => `Fake ${key}`;

function Host({ state }: { state: WorkspaceState }) {
  useActivityReport(state, names);
  return null;
}

const reports = (): Report[] =>
  (mocks.activityReport?.mock.calls ?? []).map(([report]) => report as Report);
const last = (): Report => reports().at(-1) as Report;
const keys = (report: Report) => report.sessions.map((s) => s.key);

const settle = (ms = 400) =>
  act(async () => {
    await new Promise((resolve) => setTimeout(resolve, ms));
  });

const chat = (key: string, state: LiveSession["state"]): LiveSession => ({
  key,
  cwd: `/fake/work/${key}`,
  resumeId: null,
  agentSessionId: `fake-agent-${key}`,
  profileId: null,
  state,
});

function workspace(chats: LiveSession[] = [], terminals: string[] = []): WorkspaceState {
  const tabs = [
    ...chats.map((s) => ({
      id: `chat:${s.key}`,
      kind: "chat",
      key: s.key,
      title: s.key,
      cwd: s.cwd,
    })),
    ...terminals.map((id) => ({
      id: `pty:${id}`,
      kind: "terminal",
      ptyId: id,
      sessionId: id,
      exited: null,
    })),
  ];
  const ids = tabs.map((t) => t.id);
  return {
    ...initialWorkspace(),
    tabs,
    ...(ids.length > 0
      ? { panes: [{ id: 1, tabs: ids, active: ids[0], error: null, size: 1 }], focus: 1 }
      : {}),
    live: chats,
    chatSessions: Object.fromEntries(chats.map((s) => [s.key, s])),
    nextPane: 2,
  } as unknown as WorkspaceState;
}

const working = (state: WorkspaceState, key: string, on: boolean): WorkspaceState =>
  reduce(state, { type: "terminalWorking", key, on } as unknown as Parameters<typeof reduce>[1]);

beforeEach(() => {
  resetApi();
  installPowerMocks();
  setContinues([]);
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  Object.defineProperty(Element.prototype, "scrollIntoView", {
    configurable: true,
    writable: true,
    value: vi.fn(),
  });
});

afterEach(() => {
  cleanup();
  setContinues([]);
  vi.restoreAllMocks();
  localStorage.clear();
});

test("the_report_is_sent_on_change_only", async () => {
  const view = render(<Host state={workspace()} />);
  await waitFor(() => expect(reports()).toHaveLength(1));
  expect(last()).toEqual(
    expect.objectContaining({ sessions: [], keepAwake: true, displaySleep: true, quitGuard: true }),
  );

  view.rerender(<Host state={workspace()} />);
  await settle();
  expect(reports(), "an identical state sends nothing").toHaveLength(1);

  const busy = workspace([chat("s-1", "running")]);
  view.rerender(<Host state={busy} />);
  await waitFor(() => expect(reports()).toHaveLength(2));
  expect(last().sessions).toEqual([
    expect.objectContaining({ key: "s-1", name: "Fake s-1", kind: "chat", state: "working" }),
  ]);
  expect(last().keepAwake).toBe(true);

  await renderSettings();
  const keep = await screen.findByRole("checkbox", {
    name: "Keep the computer awake while sessions work",
  });
  await settle();
  expect(reports()).toHaveLength(2);
  act(() => {
    fireEvent.click(keep);
  });
  await waitFor(() => expect(reports()).toHaveLength(3));
  expect(last().keepAwake).toBe(false);
  expect(keys(last())).toEqual(["s-1"]);
  await settle();
  expect(reports()).toHaveLength(3);
});

test("a_terminal_is_working_between_hooks", async () => {
  const idle = workspace([], ["pty-fake-1"]);
  const view = render(<Host state={idle} />);
  await waitFor(() => expect(reports()).toHaveLength(1));
  expect(keys(last())).toEqual([]);

  const busy = working(idle, "pty-fake-1", true);
  view.rerender(<Host state={busy} />);
  await waitFor(() => expect(reports()).toHaveLength(2));
  expect(last().sessions).toEqual([
    expect.objectContaining({ key: "pty-fake-1", kind: "terminal", state: "working" }),
  ]);

  view.rerender(<Host state={working(busy, "pty-fake-1", false)} />);
  await waitFor(() => expect(reports()).toHaveLength(3));
  expect(keys(last())).toEqual([]);
});

test("a_working_entry_for_a_missing_tab_is_not_listed", async () => {
  const busy = working(workspace([], ["pty-fake-gone"]), "pty-fake-gone", true);
  // The tab is taken out behind the store's back, so its working entry is left over.
  const bare = initialWorkspace();
  const orphan = { ...busy, tabs: bare.tabs, panes: bare.panes } as unknown as WorkspaceState;
  const unknown = working(workspace(), "pty-fake-none", true);
  const view = render(<Host state={orphan} />);
  await waitFor(() => expect(reports()).toHaveLength(1));
  expect(keys(last())).toEqual([]);
  view.rerender(<Host state={unknown} />);
  await settle();
  for (const report of reports()) expect(keys(report)).toEqual([]);
});

test("continues_are_reported", async () => {
  const view = render(<Host state={workspace()} />);
  await waitFor(() => expect(reports()).toHaveLength(1));
  const x = {
    key: "s-7",
    name: "Fake s-7",
    kind: "chat",
    state: "continue",
    at: 1_893_456_000_000,
  };
  act(() => setContinues([x] as unknown as Parameters<typeof setContinues>[0]));
  view.rerender(<Host state={workspace()} />);
  await waitFor(() => expect(reports()).toHaveLength(2));
  expect(last().sessions).toEqual([
    expect.objectContaining({ key: "s-7", state: "continue", at: 1_893_456_000_000 }),
  ]);
});
