import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import {
  initialWorkspace,
  layoutOf,
  loadLayout,
  type Pane,
  reduce,
  saveLayout,
  type WorkspaceState,
} from "../../src/workspace/store";
import { installMatchMedia, resetEnvironment } from "../theme/harness";
import { live, mocks, resetApi } from "../workspace/helpers";
import {
  installPointerAndObserver,
  LAYOUT_KEY,
  removePointerAndObserver,
  savedLayout,
  stubPanesRow,
} from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

beforeEach(() => {
  resetEnvironment();
  installMatchMedia(false);
  resetApi();
  installPointerAndObserver();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  removePointerAndObserver();
  localStorage.clear();
});

const pane = (id: number, tabs: string[], size: number): Pane => ({
  id,
  tabs,
  active: tabs[0] ?? null,
  error: null,
  size,
});

function ws(panes: Pane[], focus = panes[0].id): WorkspaceState {
  const ids = panes.flatMap((p) => p.tabs);
  return {
    ...initialWorkspace(),
    tabs: ids.map((id) => ({ id, kind: "terminal", ptyId: id, sessionId: id, exited: null })),
    panes,
    focus,
    nextPane: Math.max(...panes.map((p) => p.id)) + 1,
  } as WorkspaceState;
}

const sizesById = (s: WorkspaceState) => Object.fromEntries(s.panes.map((p) => [p.id, p.size]));

test("split_halves_the_source_pane", () => {
  const start = ws([pane(1, ["a"], 2), pane(2, ["b"], 1)], 1);
  const split = reduce(start, { type: "split" });
  expect(split.panes).toHaveLength(3);
  const added = split.panes.find((p) => p.id !== 1 && p.id !== 2);
  expect(added?.size).toBe(1);
  expect(sizesById(split)[1]).toBe(1);
  expect(sizesById(split)[2]).toBe(1);

  const twoTabs = ws([pane(1, ["a"], 1), pane(2, ["b", "c"], 2)], 1);
  const beside = reduce(twoTabs, { type: "splitWithTab", tabId: "b", paneId: 2, side: "left" });
  expect(beside.panes).toHaveLength(3);
  const made = beside.panes.find((p) => p.id !== 1 && p.id !== 2);
  expect(made?.tabs).toEqual(["b"]);
  expect(made?.size).toBe(1);
  expect(sizesById(beside)[2]).toBe(1);
  expect(sizesById(beside)[1]).toBe(1);
});

const NAMES = ["alpha", "beta", "gamma", "delta"];

async function openPanes(sizes: number[]) {
  const keys = sizes.map((_, i) => `k${i + 1}`);
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({
      panes: keys.map((k, i) => ({ tabs: [`chat:${k}`], active: `chat:${k}`, size: sizes[i] })),
      focus: 0,
    }),
  );
  mocks.agentList.mockResolvedValue(keys.map((k, i) => live(k, `/work/${NAMES[i]}`, "ready")));
  render(<App />);
  await screen.findByRole("region", { name: `Pane ${sizes.length}` });
  await screen.findByRole("tab", { name: new RegExp(NAMES[sizes.length - 1]) });
}

async function sharesAfterClosing(n: number, left: number): Promise<number[]> {
  fireEvent.click(screen.getByRole("button", { name: `Close pane ${n}` }));
  await waitFor(() =>
    expect(screen.queryByRole("region", { name: `Pane ${left + 1}` })).toBeNull(),
  );
  let shares: number[] = [];
  await waitFor(() => {
    const panes = savedLayout()?.panes ?? [];
    expect(panes).toHaveLength(left);
    const sizes = panes.map((p) => p.size ?? 1);
    const total = sizes.reduce((x, y) => x + y, 0);
    shares = sizes.map((x) => x / total);
  });
  return shares;
}

const expectShares = (actual: number[], expected: number[]) => {
  expect(actual).toHaveLength(expected.length);
  for (const [i, x] of expected.entries()) expect(actual[i]).toBeCloseTo(x, 2);
};

test("close_gives_the_weight_to_the_neighbour", async () => {
  stubPanesRow(3000);
  await openPanes([1, 0.5, 2, 0.5]);
  expectShares(await sharesAfterClosing(2, 3), [1.5 / 4, 2 / 4, 0.5 / 4]);
  expectShares(await sharesAfterClosing(1, 2), [3.5 / 4, 0.5 / 4]);

  const start = ws([pane(1, ["a", "b"], 1.5), pane(2, ["c"], 0.5)]);
  const moved = reduce(start, { type: "moveTab", tabId: "b", paneId: 2, index: 0 });
  expect(moved.panes.map((p) => p.tabs)).toEqual([["a"], ["b", "c"]]);
  expect(moved.panes.map((p) => p.size)).toEqual([1.5, 0.5]);
});

test("sizes_round_trip_through_the_layout", () => {
  const state = ws([pane(1, ["a"], 1.23456), pane(2, ["b"], 0.76544), pane(3, ["c"], 1)]);
  const layout = layoutOf(state);
  expect(layout.panes.map((p) => p.size)).toEqual([1.235, 0.765, 1]);
  saveLayout(layout);
  expect(loadLayout()?.panes.map((p) => p.size)).toEqual([1.235, 0.765, 1]);

  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({
      panes: [
        { tabs: ["a"], active: "a" },
        { tabs: ["b"], active: "b" },
      ],
      focus: 0,
    }),
  );
  expect(loadLayout()?.panes.map((p) => p.size)).toEqual([1, 1]);

  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({
      panes: [
        { tabs: ["a"], active: "a", size: "wide" },
        { tabs: ["b"], active: "b", size: 0 },
        { tabs: ["c"], active: "c", size: -2 },
        { tabs: ["d"], active: "d", size: null },
      ],
      focus: 0,
    }),
  );
  expect(loadLayout()?.panes.map((p) => p.size)).toEqual([1, 1, 1, 1]);
});
