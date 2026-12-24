import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { installMatchMedia, resetEnvironment } from "../theme/harness";
import { live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const LAYOUT_KEY = "peroun.workspace.layout";
const PANE_W = 400;
const PANE_H = 300;
const BAR_H = 30;
const TAB_W = 100;

const domRect = (left: number, top: number, right: number, bottom: number): DOMRect =>
  ({
    x: left,
    y: top,
    left,
    top,
    right,
    bottom,
    width: right - left,
    height: bottom - top,
    toJSON: () => ({}),
  }) as DOMRect;

// Panes sit side by side in DOM order; tabs line up from the left of their pane's bar.
function geometry(el: Element): DOMRect {
  const panes = [...document.querySelectorAll("section[data-pane-id]")];
  const section = el.closest("section[data-pane-id]");
  if (!section) return domRect(0, 0, 0, 0);
  const left = panes.indexOf(section) * PANE_W;
  if (el === section) return domRect(left, 0, left + PANE_W, PANE_H);
  if (el.hasAttribute("data-pane-bar")) return domRect(left, 0, left + PANE_W, BAR_H);
  if (el.hasAttribute("data-tab-id")) {
    const i = [...section.querySelectorAll("[data-tab-id]")].indexOf(el);
    return domRect(left + i * TAB_W, 0, left + (i + 1) * TAB_W, BAR_H);
  }
  return domRect(0, 0, 0, 0);
}

let rects: { mockRestore(): void } | null = null;

beforeEach(() => {
  resetEnvironment();
  installMatchMedia(false);
  resetApi();
  rects = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (
    this: Element,
  ) {
    return geometry(this);
  });
});

afterEach(() => {
  cleanup();
  rects?.mockRestore();
  rects = null;
});

async function setup(active1 = "chat:k1") {
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({
      panes: [
        { tabs: ["chat:k1", "chat:k2"], active: active1 },
        { tabs: ["chat:k3"], active: "chat:k3" },
      ],
      focus: 0,
    }),
  );
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "ready"),
    live("k2", "/work/beta", "ready"),
    live("k3", "/work/gamma", "ready"),
  ]);
  render(<App />);
  const pane1 = await screen.findByRole("region", { name: "Pane 1" });
  await within(pane1).findByRole("tab", { name: /alpha/ });
  await within(pane1).findByRole("tab", { name: /beta/ });
  const pane2 = screen.getByRole("region", { name: "Pane 2" });
  await within(pane2).findByRole("tab", { name: /gamma/ });
}

const region = (n: number) => screen.getByRole("region", { name: `Pane ${n}` });
const regions = () => screen.getAllByRole("region", { name: /^Pane \d$/ });
const tabIn = (n: number, name: RegExp) => within(region(n)).getByRole("tab", { name });
const namesIn = (n: number) =>
  within(region(n))
    .getAllByRole("tab")
    .map((t) => t.textContent ?? "");
const markers = () => [...document.querySelectorAll("[data-drop-marker]")];
const markerKinds = () => markers().map((m) => m.getAttribute("data-drop-marker"));
const announcer = () => screen.getByRole("status", { name: "Tab moves" });

const down = (el: Element, x: number, y: number) =>
  fireEvent.mouseDown(el, { button: 0, buttons: 1, clientX: x, clientY: y });
const moveTo = (x: number, y: number) =>
  fireEvent.mouseMove(window, { button: 0, buttons: 1, clientX: x, clientY: y });
const upAt = (x: number, y: number) =>
  fireEvent.mouseUp(window, { button: 0, buttons: 0, clientX: x, clientY: y });

test("drag_shows_markers_and_drops", async () => {
  await setup();
  const alpha = tabIn(1, /alpha/);
  down(alpha, 50, 15);

  moveTo(52, 15);
  expect(markers()).toHaveLength(0);
  expect(document.querySelector("[data-dragging]")).toBeNull();

  moveTo(430, 15);
  await waitFor(() => expect(markerKinds()).toEqual(["tab"]));
  for (const m of markers()) expect(m).toHaveAttribute("aria-hidden", "true");
  const dragging = document.querySelector("[data-dragging]");
  expect(dragging?.querySelector('[role="tab"]')?.textContent).toMatch(/alpha/);

  moveTo(600, 150);
  await waitFor(() => expect(markerKinds()).toEqual(["pane"]));

  moveTo(750, 150);
  await waitFor(() => expect(markerKinds()).toEqual(["edge-right"]));

  upAt(750, 150);
  await waitFor(() => expect(regions()).toHaveLength(3));
  expect(tabIn(3, /alpha/)).toHaveAttribute("aria-selected", "true");
  expect(within(region(1)).queryByRole("tab", { name: /alpha/ })).toBeNull();
  expect(namesIn(1).some((n) => /beta/.test(n))).toBe(true);
  expect(namesIn(2).some((n) => /gamma/.test(n))).toBe(true);
  expect(markers()).toHaveLength(0);
  expect(document.querySelector("[data-dragging]")).toBeNull();
  await waitFor(() => expect(announcer()).toHaveTextContent("Moved alpha to a new pane 3"));
});

test("escape_or_outside_cancels", async () => {
  await setup();
  const alpha = tabIn(1, /alpha/);
  down(alpha, 50, 15);
  moveTo(60, 20);
  moveTo(600, 150);
  await waitFor(() => expect(markerKinds()).toEqual(["pane"]));

  fireEvent.keyDown(alpha, { key: "Escape" });
  await waitFor(() => expect(markers()).toHaveLength(0));
  expect(document.querySelector("[data-dragging]")).toBeNull();
  await waitFor(() => expect(announcer()).toHaveTextContent("Move cancelled"));
  moveTo(750, 150);
  expect(markers()).toHaveLength(0);
  upAt(750, 150);
  expect(regions()).toHaveLength(2);
  expect(namesIn(1).some((n) => /alpha/.test(n))).toBe(true);
  expect(namesIn(2)).toHaveLength(1);

  down(tabIn(1, /alpha/), 50, 15);
  moveTo(60, 20);
  moveTo(600, 150);
  await waitFor(() => expect(markerKinds()).toEqual(["pane"]));
  moveTo(900, 500);
  await waitFor(() => expect(markers()).toHaveLength(0));
  upAt(900, 500);
  await act(async () => {});
  expect(regions()).toHaveLength(2);
  expect(namesIn(1)).toHaveLength(2);
  expect(namesIn(1).some((n) => /alpha/.test(n))).toBe(true);
  expect(namesIn(2)).toHaveLength(1);
  expect(markers()).toHaveLength(0);
  expect(document.querySelector("[data-dragging]")).toBeNull();
});

test("click_without_drag_still_activates", async () => {
  await setup("chat:k2");
  expect(tabIn(1, /beta/)).toHaveAttribute("aria-selected", "true");

  // Past the threshold but back over its own place: the drag runs, drops nothing, and eats the click.
  const alpha = tabIn(1, /alpha/);
  down(alpha, 50, 15);
  moveTo(60, 15);
  expect(markers()).toHaveLength(0);
  upAt(60, 15);
  fireEvent.click(alpha);
  await act(async () => {});
  expect(tabIn(1, /alpha/)).not.toHaveAttribute("aria-selected", "true");
  expect(tabIn(1, /beta/)).toHaveAttribute("aria-selected", "true");
  expect(namesIn(1)).toHaveLength(2);

  down(tabIn(1, /alpha/), 50, 15);
  fireEvent.mouseUp(tabIn(1, /alpha/), { button: 0, clientX: 50, clientY: 15 });
  fireEvent.click(tabIn(1, /alpha/));
  await waitFor(() => expect(tabIn(1, /alpha/)).toHaveAttribute("aria-selected", "true"));

  const close = within(region(1)).getByRole("button", { name: "Close beta" });
  down(close, 150, 15);
  moveTo(600, 150);
  moveTo(750, 150);
  await act(async () => {});
  expect(markers()).toHaveLength(0);
  expect(document.querySelector("[data-dragging]")).toBeNull();
  upAt(750, 150);
  await act(async () => {});
  expect(regions()).toHaveLength(2);
  expect(namesIn(1).some((n) => /beta/.test(n))).toBe(true);
  expect(namesIn(2)).toHaveLength(1);
});

test("keyboard_moves_tab_and_announces", async () => {
  await setup("chat:k2");
  const beta = tabIn(1, /beta/);
  act(() => beta.focus());
  fireEvent.keyDown(beta, { key: "ArrowRight", altKey: true, shiftKey: true });

  await waitFor(() => expect(namesIn(2)).toHaveLength(2));
  expect(namesIn(2)[0]).toMatch(/beta/);
  expect(namesIn(2)[1]).toMatch(/gamma/);
  expect(namesIn(1)).toHaveLength(1);
  expect(namesIn(1)[0]).toMatch(/alpha/);
  await waitFor(() => expect(tabIn(2, /beta/)).toHaveFocus());
  expect(document.activeElement?.id).toMatch(/^tab-/);
  expect(tabIn(2, /beta/)).toHaveAttribute("aria-selected", "true");
  await waitFor(() => expect(announcer()).toHaveTextContent("Moved beta to pane 2, position 1"));

  const alpha = tabIn(1, /alpha/);
  act(() => alpha.focus());
  fireEvent.keyDown(alpha, { key: "ArrowLeft", altKey: true, shiftKey: true });
  await act(async () => {});
  expect(regions()).toHaveLength(2);
  expect(namesIn(1)).toHaveLength(1);
  expect(namesIn(1)[0]).toMatch(/alpha/);
  expect(namesIn(2)).toHaveLength(2);
  expect(namesIn(2)[0]).toMatch(/beta/);
  expect(namesIn(2)[1]).toMatch(/gamma/);
  expect(announcer()).toHaveTextContent("Moved beta to pane 2, position 1");
});
