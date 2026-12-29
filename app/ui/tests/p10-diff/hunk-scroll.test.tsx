import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Hunk } from "../../src/api";
import { HunkView } from "../../src/changes/HunkView";
import { DiffView } from "../../src/chat/DiffView";
import { diffCss, rules } from "./rules";

class FakeResizeObserver {
  static all: FakeResizeObserver[] = [];
  readonly targets = new Set<Element>();
  constructor(readonly callback: ResizeObserverCallback) {
    FakeResizeObserver.all.push(this);
  }
  observe(target: Element) {
    this.targets.add(target);
  }
  unobserve(target: Element) {
    this.targets.delete(target);
  }
  disconnect() {
    this.targets.clear();
  }
}

type Box = { width: number; height: number };

function track(el: HTMLElement, box: Box) {
  const at = { left: 0, top: 0 };
  Object.defineProperty(el, "scrollLeft", {
    configurable: true,
    get: () => at.left,
    set: (v: number) => {
      at.left = Number(v);
    },
  });
  Object.defineProperty(el, "scrollTop", {
    configurable: true,
    get: () => at.top,
    set: (v: number) => {
      at.top = Number(v);
    },
  });
  const scrollTo = (a?: number | ScrollToOptions, b?: number) => {
    if (typeof a === "object" && a !== null) {
      if (a.left !== undefined) at.left = a.left;
      if (a.top !== undefined) at.top = a.top;
    } else if (typeof a === "number") {
      at.left = a;
      if (b !== undefined) at.top = b;
    }
  };
  Object.assign(el, { scrollTo, scroll: scrollTo });
  for (const [name, read] of [
    ["clientWidth", () => box.width],
    ["offsetWidth", () => box.width],
    ["scrollWidth", () => Math.max(box.width, 2000)],
    ["clientHeight", () => box.height],
    ["offsetHeight", () => box.height],
    ["scrollHeight", () => Math.max(box.height, 2000)],
  ] as const) {
    Object.defineProperty(el, name, { configurable: true, get: read });
  }
  el.getBoundingClientRect = () =>
    ({
      x: 0,
      y: 0,
      left: 0,
      top: 0,
      width: box.width,
      height: box.height,
      right: box.width,
      bottom: box.height,
      toJSON: () => ({}),
    }) as DOMRect;
}

function resize(target: Element, box: Box) {
  const observers = FakeResizeObserver.all.filter((o) => o.targets.has(target));
  expect(observers.length, "a resize observer on the figure").toBeGreaterThan(0);
  const size = [{ inlineSize: box.width, blockSize: box.height }];
  const entry = {
    target,
    contentRect: { x: 0, y: 0, left: 0, top: 0, right: box.width, bottom: box.height, ...box },
    contentBoxSize: size,
    borderBoxSize: size,
    devicePixelContentBoxSize: size,
  };
  for (const o of observers) {
    o.callback([entry as unknown as ResizeObserverEntry], o as unknown as ResizeObserver);
  }
}

const settle = () => new Promise((resolve) => setTimeout(resolve, 60));

const longLine = `const fakeValue = "${"x".repeat(400)}";`;

const added = (id: string, texts: string[]): Hunk => ({
  id,
  oldStart: 0,
  oldLines: 0,
  newStart: 1,
  newLines: texts.length,
  header: `@@ -0,0 +1,${texts.length} @@`,
  lines: texts.map((text, i) => ({ op: "+" as const, text, oldNo: null, newNo: i + 1 })),
});

const first = [added("00000000000000aa", ["short", longLine, "end"])];
const second = [added("00000000000000bb", [longLine, "other"])];

const figure = () => screen.getByRole("figure");

beforeEach(() => {
  FakeResizeObserver.all = [];
  vi.stubGlobal("ResizeObserver", FakeResizeObserver);
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

test("a_new_file_starts_at_the_left", async () => {
  const view = render(<HunkView hunks={first} resetKey="src/fake-a.ts:unstaged" />);
  const fig = figure();
  track(fig, { width: 400, height: 300 });
  fig.scrollLeft = 300;
  fig.scrollTop = 300;

  view.rerender(<HunkView hunks={first} resetKey="src/fake-a.ts:unstaged" />);
  await act(settle);
  expect(figure().scrollLeft).toBe(300);
  expect(figure().scrollTop).toBe(300);

  view.rerender(<HunkView hunks={second} resetKey="src/fake-b.ts:unstaged" />);
  await waitFor(() => {
    expect(figure().scrollLeft).toBe(0);
    expect(figure().scrollTop).toBe(0);
  });

  const again = figure();
  if (again !== fig) track(again, { width: 400, height: 300 });
  again.scrollLeft = 300;
  again.scrollTop = 300;
  view.rerender(<HunkView hunks={second} resetKey="src/fake-b.ts:staged" />);
  await waitFor(() => {
    expect(figure().scrollLeft).toBe(0);
    expect(figure().scrollTop).toBe(0);
  });
});

test("a_width_change_scrolls_to_the_left", async () => {
  render(<HunkView hunks={first} resetKey="src/fake-a.ts:unstaged" />);
  const fig = figure();
  const box = { width: 400, height: 300 };
  track(fig, box);
  act(() => resize(fig, { ...box }));
  await act(settle);

  fig.scrollLeft = 300;
  fig.scrollTop = 120;
  box.height = 600;
  act(() => resize(fig, { ...box }));
  await act(settle);
  expect(fig.scrollLeft).toBe(300);
  expect(fig.scrollTop).toBe(120);

  box.width = 520;
  act(() => resize(fig, { ...box }));
  await waitFor(() => expect(fig.scrollLeft).toBe(0));
});

test("chat_diffs_share_the_rule", () => {
  const styled = rules(diffCss()).some((r) => r.selectors.includes(".diff"));
  expect(styled, "ui/diff.css styles .diff").toBe(true);

  const chat = render(<DiffView oldText={"keep\nold line"} newText={`keep\n${longLine}`} />);
  const chatDiff = chat.container.querySelector(".diff");
  expect(chatDiff, "the chat's diff carries .diff").not.toBeNull();
  expect(chatDiff?.querySelector('[data-kind="add"]')).not.toBeNull();
  chat.unmount();

  const changes = render(<HunkView hunks={first} resetKey="src/fake-a.ts:unstaged" />);
  expect(changes.container.querySelector(".diff"), "the Changes diff carries .diff").not.toBeNull();
});
