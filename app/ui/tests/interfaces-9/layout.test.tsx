import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import type { ComponentType, RefObject } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  initialWorkspace,
  type Layout,
  loadLayout,
  reduce,
  saveLayout,
  type WorkspaceState,
} from "../../src/workspace/store";
import { sameCss } from "../helpers/sameCss";
import { installMatchMedia } from "../theme/harness";
import { live, mocks, resetApi } from "../workspace/helpers";

type DividerProps = {
  sizes: number[];
  onResize: (sizes: number[]) => void;
  root: RefObject<HTMLElement | null>;
};

const seen = vi.hoisted(() => ({ columns: [] as number[][], dividers: [] as unknown[] }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("@tauri-apps/api/core", async (original) => ({
  ...(await original<object>()),
  invoke: vi.fn().mockResolvedValue(undefined),
}));
vi.mock("../../src/workspace/panes/paneColumns", () => ({
  paneColumns: (sizes: number[]) => {
    seen.columns.push([...sizes]);
    return sizes.map((s) => `minmax(0, ${s}fr)`).join(" ");
  },
}));
vi.mock("../../src/workspace/panes/PaneDividers", () => ({
  default: (p: DividerProps) => {
    seen.dividers.push(p);
    return null;
  },
}));

await import("../../src/api");

const LAYOUT_KEY = "peroun.workspace.layout";

beforeEach(() => {
  resetApi();
  localStorage.clear();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  installMatchMedia(false);
  seen.columns.length = 0;
  seen.dividers.length = 0;
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const twoPanes = (sizes?: [number, number]): Layout => ({
  panes: [
    { tabs: ["chat:k1"], active: "chat:k1", ...(sizes ? { size: sizes[0] } : {}) },
    { tabs: ["chat:k2"], active: "chat:k2", ...(sizes ? { size: sizes[1] } : {}) },
  ],
  focus: 0,
});

const show = async (layout: Layout) => {
  localStorage.setItem(LAYOUT_KEY, JSON.stringify(layout));
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "ready"),
    live("k2", "/work/beta", "ready"),
  ]);
  const App = ((await import("../../src/App")) as { default: ComponentType }).default;
  render(<App />);
  await screen.findByRole("region", { name: "Pane 2" });
};

const lastDivider = () => seen.dividers.at(-1) as DividerProps | undefined;

const grid = (): HTMLElement => {
  const pane = screen.getByRole("region", { name: "Pane 1" });
  const found = pane.closest(".panes") as HTMLElement | null;
  expect(found, "the panes sit in the .panes grid").not.toBeNull();
  return found as HTMLElement;
};

// The grid's columns as its inline style sets them, directly or through a custom property.
const columnsOf = (el: HTMLElement): string[] => {
  const style = el.style;
  const custom = Array.from({ length: style.length }, (_, i) => style.item(i))
    .filter((p) => p.startsWith("--"))
    .map((p) => style.getPropertyValue(p).trim());
  return [style.gridTemplateColumns, ...custom];
};

test("layout_reads_sizes_or_equal_weights", async () => {
  saveLayout(twoPanes([3, 1]));
  expect(loadLayout()?.panes.map((p) => p.size ?? 1)).toEqual([3, 1]);
  saveLayout(twoPanes());
  expect(loadLayout()?.panes.map((p) => p.size ?? 1)).toEqual([1, 1]);

  const start = initialWorkspace();
  expect(start.panes.length).toBeGreaterThan(0);
  for (const pane of start.panes) expect(pane.size).toBe(1);
  const one = start.panes.length;
  const resized = reduce(start, { type: "resizePanes", sizes: Array(one).fill(2.5) });
  expect(resized.panes.map((p) => p.size)).toEqual(Array(one).fill(2.5));
  const bad: number[][] = [[], Array(one + 1).fill(1), Array(one).fill(0), Array(one).fill(-1)];
  bad.push(Array(one).fill(Number.NaN));
  for (const sizes of bad) {
    const after: WorkspaceState = reduce(resized, { type: "resizePanes", sizes });
    expect(
      after.panes.map((p) => p.size),
      JSON.stringify(sizes),
    ).toEqual(Array(one).fill(2.5));
  }
});

test("layout_reads_sizes_or_equal_weights in the workspace", async () => {
  await show(twoPanes([3, 1]));
  await waitFor(() => expect(seen.columns.at(-1)).toEqual([3, 1]));
  await waitFor(() =>
    expect(columnsOf(grid())).toSatisfy((all: string[]) =>
      all.some((c) => sameCss(c, "minmax(0, 3fr) minmax(0, 1fr)")),
    ),
  );
  await waitFor(() => expect(lastDivider()?.sizes).toEqual([3, 1]));

  await act(async () => {
    lastDivider()?.onResize([1.5, 2.5]);
  });
  await waitFor(() => expect(seen.columns.at(-1)).toEqual([1.5, 2.5]));
  expect(lastDivider()?.sizes).toEqual([1.5, 2.5]);

  for (const sizes of [[1], [1, 1, 1], [2, 0], [2, -1]]) {
    await act(async () => {
      lastDivider()?.onResize(sizes);
    });
    expect(seen.columns.at(-1), JSON.stringify(sizes)).toEqual([1.5, 2.5]);
  }
  cleanup();

  seen.columns.length = 0;
  await show(twoPanes());
  await waitFor(() => expect(seen.columns.at(-1)).toEqual([1, 1]));
});

test("one pane renders no dividers", async () => {
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({ panes: [{ tabs: ["chat:k1"], active: "chat:k1" }], focus: 0 }),
  );
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
  const App = ((await import("../../src/App")) as { default: ComponentType }).default;
  render(<App />);
  await screen.findByRole("tab", { name: /alpha/ });
  await act(async () => {
    await new Promise((r) => setTimeout(r, 50));
  });
  expect(seen.columns.at(-1)).toEqual([1]);
  expect(seen.dividers).toHaveLength(0);
});
