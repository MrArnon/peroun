import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { type ComponentType, useContext } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { type OpenTerminal, TerminalOpener } from "../../src/workspace/terminalOpener";
import { emitAttention, listening, resetFakes } from "../p10-terminal-notify/helpers";
import { installMatchMedia } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import { install13, settle, workingOf } from "./helpers";

type Notify = (title: string, state: string, visible: boolean, key: unknown) => Promise<void>;
type ExitPayload = { id: string; code: number | null };

const h = vi.hoisted(() => ({
  notifyAttention: vi.fn(),
  state: null as unknown,
  openers: [] as unknown[],
  apiExits: [] as ((p: ExitPayload) => void)[],
  eventExits: [] as ((e: { event: string; id: number; payload: ExitPayload }) => void)[],
}));

const win = vi.hoisted(() => ({
  windowIsFocused: vi.fn(),
  windowSetBadge: vi.fn(),
  windowSetTheme: vi.fn(),
}));

function SlotProbe() {
  h.openers.push(useContext(TerminalOpener));
  return null;
}
const probe = (name: string) => ({ [name]: SlotProbe, default: SlotProbe });

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/extensions/api", async () =>
  (await import("../extensions/shell/helpers")).createExtApiMock(),
);
vi.mock("../../src/agents/agentsApi", async (original) =>
  (await import("../p10-terminal-notify/helpers")).agentsApiMock(original),
);
vi.mock("@tauri-apps/api/event", async () => {
  const base = (await import("../p10-terminal-notify/helpers")).eventMock();
  const listen = vi.fn(async (name: string, handler: (e: never) => void) => {
    if (name === "pty-exit") h.eventExits.push(handler as (typeof h.eventExits)[number]);
    return base.listen(name, handler as Parameters<typeof base.listen>[1]);
  });
  return { ...base, listen };
});
vi.mock("@tauri-apps/api/core", async (original) => ({
  ...(await original<object>()),
  invoke: vi.fn().mockResolvedValue(undefined),
}));
vi.mock("../../src/ui/windowCalls", () => ({
  windowIsFocused: win.windowIsFocused,
  windowSetBadge: win.windowSetBadge,
  windowSetTheme: win.windowSetTheme,
}));
vi.mock("../../src/notify", async (original) => {
  const real = await original<Record<string, unknown>>();
  return {
    ...real,
    notifyAttention: (...a: Parameters<Notify>) => h.notifyAttention(...a),
  };
});
vi.mock("../../src/workspace/activityReport", () => ({
  useActivityReport: (state: unknown) => {
    h.state = state;
  },
}));
vi.mock("../../src/quickopen/QuickOpenSlot", () => probe("QuickOpenSlot"));
vi.mock("../../src/explorer/ExplorerSlot", () => probe("ExplorerSlot"));
vi.mock("../../src/search/SearchSlot", () => probe("SearchSlot"));

await import("../../src/api");
await import("../../src/notify");

vi.setConfig({ testTimeout: 30_000 });

const TITLES: Record<string, string> = { "pty-fake-1": "Fake build", "pty-fake-2": "Fake deploy" };
const MARKS = /Needs you|Finished/;

const tabOf = (title: string) => screen.getByRole("tab", { name: new RegExp(title) });

const describedAs = (el: HTMLElement) =>
  [
    el.getAttribute("aria-description") ?? "",
    ...(el.getAttribute("aria-describedby") ?? "")
      .split(/\s+/)
      .filter(Boolean)
      .map((id) => document.getElementById(id)?.textContent ?? ""),
    el.textContent ?? "",
    el.getAttribute("title") ?? "",
  ].join(" ");

const noMarks = () => {
  for (const title of Object.values(TITLES)) expect(describedAs(tabOf(title))).not.toMatch(MARKS);
};

// Opens both terminals and answers which one is hidden.
const seed = async () => {
  mocks.ptyList.mockResolvedValue([
    { id: "pty-fake-1", sessionId: "", exited: null, title: TITLES["pty-fake-1"] },
    { id: "pty-fake-2", sessionId: "", exited: null, title: TITLES["pty-fake-2"] },
  ]);
  const App = ((await import("../../src/App")) as { default: ComponentType }).default;
  render(<App />);
  await screen.findByRole("tab", { name: /Fake build/ });
  await screen.findByRole("tab", { name: /Fake deploy/ });
  fireEvent.click(tabOf(TITLES["pty-fake-2"]));
  await waitFor(() => expect(tabOf(TITLES["pty-fake-2"])).toHaveAttribute("aria-selected", "true"));
  await waitFor(() => expect(listening()).toBeGreaterThan(0), { timeout: 10_000 });
  await waitFor(() => expect(h.state).not.toBeNull());
  noMarks();
  return { hidden: "pty-fake-1", shown: "pty-fake-2" };
};

const exitPty = (id: string) =>
  act(async () => {
    for (const cb of [...h.apiExits]) cb({ id, code: 0 });
    for (const cb of [...h.eventExits]) cb({ event: "pty-exit", id: 0, payload: { id, code: 0 } });
  });

const opener = () =>
  waitFor(() => {
    const found = h.openers.find((o) => (o as OpenTerminal).close) as OpenTerminal | undefined;
    expect(found, "a slot reaches the workspace's opener").toBeDefined();
    return found as OpenTerminal;
  });

beforeEach(() => {
  resetApi();
  resetFakes();
  install13();
  h.state = null;
  h.openers.length = 0;
  h.apiExits.length = 0;
  h.eventExits.length = 0;
  h.notifyAttention.mockReset().mockResolvedValue(undefined);
  mocks.onPtyExit = vi.fn((...args: unknown[]) => {
    const cb = args.find((a) => typeof a === "function") as ((p: ExitPayload) => void) | undefined;
    if (cb) h.apiExits.push(cb);
    return Promise.resolve(() => {});
  });
  localStorage.clear();
  win.windowIsFocused.mockReset().mockResolvedValue(false);
  win.windowSetBadge.mockReset().mockResolvedValue(undefined);
  win.windowSetTheme.mockReset().mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const callsWith = (state: string) => h.notifyAttention.mock.calls.filter((c) => c[1] === state);

test("a_working_event_raises_no_notice", async () => {
  const { hidden } = await seed();
  await emitAttention({ tab: hidden, kind: "working" });
  await waitFor(() => expect(workingOf(h.state)).toEqual([hidden]));
  await act(() => settle());
  noMarks();
  expect(h.notifyAttention).not.toHaveBeenCalled();
  expect(mocks.notifySend).not.toHaveBeenCalled();

  await emitAttention({ tab: hidden, kind: "finished" });
  await waitFor(() => expect(workingOf(h.state)).toEqual([]));
  await waitFor(() => expect(describedAs(tabOf(TITLES[hidden]))).toMatch(/Finished/));
  await waitFor(() => expect(callsWith("finished")).toHaveLength(1));
  expect(String(callsWith("finished")[0]?.[0])).toContain(TITLES[hidden]);
});

test("a_working_event_raises_no_notice: waiting ends it too", async () => {
  const { hidden } = await seed();
  await emitAttention({ tab: hidden, kind: "working" });
  await waitFor(() => expect(workingOf(h.state)).toEqual([hidden]));
  await emitAttention({ tab: hidden, kind: "waiting" });
  await waitFor(() => expect(workingOf(h.state)).toEqual([]));
  await waitFor(() => expect(describedAs(tabOf(TITLES[hidden]))).toMatch(/Needs you/));
  await waitFor(() => expect(callsWith("needsYou")).toHaveLength(1));
});

test("a_null_tab_working_event_is_ignored", async () => {
  const { hidden } = await seed();
  await emitAttention({ tab: null, kind: "working" });
  await act(() => settle());
  expect(workingOf(h.state)).toEqual([]);
  noMarks();
  expect(h.notifyAttention).not.toHaveBeenCalled();

  await emitAttention({ tab: hidden, kind: "working" });
  await waitFor(() => expect(workingOf(h.state)).toEqual([hidden]));
  await emitAttention({ tab: null, kind: "working" });
  await act(() => settle());
  expect(workingOf(h.state)).toEqual([hidden]);
  noMarks();
  expect(h.notifyAttention).not.toHaveBeenCalled();
});

test("a_closed_tab_stops_working", async () => {
  const { hidden, shown } = await seed();
  await emitAttention({ tab: hidden, kind: "working" });
  await emitAttention({ tab: shown, kind: "working" });
  await waitFor(() => expect(workingOf(h.state)).toEqual([hidden, shown].sort()));

  const open = await opener();
  await act(async () => {
    open.close?.(hidden);
    await settle(30);
  });
  await waitFor(() => expect(screen.queryByRole("tab", { name: /Fake build/ })).toBeNull());
  await waitFor(() => expect(workingOf(h.state)).toEqual([shown]));

  await waitFor(() => expect(h.apiExits.length + h.eventExits.length).toBeGreaterThan(0));
  await exitPty(shown);
  await waitFor(() => expect(workingOf(h.state)).toEqual([]));
  expect(h.notifyAttention).not.toHaveBeenCalled();
});
