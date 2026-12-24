import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { installMatchMedia, resetEnvironment } from "../theme/harness";
import { live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const W = 400;

const box = (left: number, top: number, right: number, bottom: number): DOMRect =>
  ({
    x: left,
    y: top,
    left,
    top,
    right,
    bottom,
    width: right - left,
    height: bottom - top,
  }) as DOMRect;

function geometry(el: Element): DOMRect {
  const section = el.closest("section[data-pane-id]");
  if (!section) return box(0, 0, 0, 0);
  const left = [...document.querySelectorAll("section[data-pane-id]")].indexOf(section) * W;
  if (el === section) return box(left, 0, left + W, 300);
  if (el.hasAttribute("data-pane-bar")) return box(left, 0, left + W, 30);
  const i = [...section.querySelectorAll("[data-tab-id]")].indexOf(el);
  return i < 0 ? box(0, 0, 0, 0) : box(left + i * 100, 0, left + (i + 1) * 100, 30);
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

async function setup(panes: { tabs: string[]; active: string }[]) {
  localStorage.setItem("peroun.workspace.layout", JSON.stringify({ panes, focus: 0 }));
  mocks.agentList.mockResolvedValue(
    ["alpha", "beta", "gamma", "delta", "omega"].map((name, i) =>
      live(`k${i + 1}`, `/work/${name}`, "ready"),
    ),
  );
  render(<App />);
  await within(await screen.findByRole("region", { name: "Pane 1" })).findByRole("tab", {
    name: /alpha/,
  });
}

const region = (n: number) => screen.getByRole("region", { name: `Pane ${n}` });
const names = (n: number) =>
  within(region(n))
    .getAllByRole("tab")
    .map((t) => t.textContent ?? "");
const markers = () =>
  [...document.querySelectorAll("[data-drop-marker]")].map((m) =>
    m.getAttribute("data-drop-marker"),
  );
const announcer = () => screen.getByRole("status", { name: "Tab moves" });
const hold = (x: number, y: number) =>
  fireEvent.mouseMove(window, { buttons: 1, clientX: x, clientY: y });

const two = [
  { tabs: ["chat:k1", "chat:k2"], active: "chat:k1" },
  { tabs: ["chat:k3"], active: "chat:k3" },
];

test("window_blur_cancels_a_drag", async () => {
  await setup(two);
  fireEvent.mouseDown(within(region(1)).getByRole("tab", { name: /alpha/ }), {
    button: 0,
    clientX: 50,
    clientY: 15,
  });
  hold(600, 150);
  await waitFor(() => expect(markers()).toEqual(["pane"]));
  act(() => {
    window.dispatchEvent(new Event("blur"));
  });
  await waitFor(() => expect(markers()).toEqual([]));
  expect(announcer()).toHaveTextContent("Move cancelled");
  fireEvent.mouseUp(window, { clientX: 600, clientY: 150 });
  expect(names(2)).toHaveLength(1);
});

test("body_drop_appends_and_left_edge_opens_a_pane_before", async () => {
  await setup(two);
  fireEvent.mouseDown(within(region(1)).getByRole("tab", { name: /alpha/ }), {
    button: 0,
    clientX: 50,
    clientY: 15,
  });
  hold(600, 150);
  fireEvent.mouseUp(window, { clientX: 600, clientY: 150 });
  await waitFor(() => expect(names(2)).toHaveLength(2));
  expect(names(2)[1]).toMatch(/alpha/);
  expect(announcer()).toHaveTextContent("Moved alpha to pane 2, position 2");

  fireEvent.mouseDown(within(region(2)).getByRole("tab", { name: /gamma/ }), {
    button: 0,
    clientX: 450,
    clientY: 15,
  });
  hold(20, 150);
  await waitFor(() => expect(markers()).toEqual(["edge-left"]));
  fireEvent.mouseUp(window, { clientX: 20, clientY: 150 });
  await waitFor(() => expect(screen.getAllByRole("region", { name: /^Pane \d$/ })).toHaveLength(3));
  expect(names(1)).toEqual([expect.stringMatching(/gamma/)]);
  expect(announcer()).toHaveTextContent("Moved gamma to a new pane 1");
});

test("modified_or_secondary_presses_start_no_drag", async () => {
  await setup(two);
  const alpha = within(region(1)).getByRole("tab", { name: /alpha/ });
  fireEvent.mouseDown(alpha, { button: 2, clientX: 50, clientY: 15 });
  hold(600, 150);
  fireEvent.mouseDown(alpha, { button: 0, shiftKey: true, clientX: 50, clientY: 15 });
  hold(600, 150);
  await act(async () => {});
  expect(markers()).toEqual([]);
  expect(document.querySelector("[data-dragging]")).toBeNull();
});

test("at_four_panes_edges_move_instead_of_split", async () => {
  await setup([
    { tabs: ["chat:k1", "chat:k2"], active: "chat:k1" },
    { tabs: ["chat:k3"], active: "chat:k3" },
    { tabs: ["chat:k4"], active: "chat:k4" },
    { tabs: ["chat:k5"], active: "chat:k5" },
  ]);
  fireEvent.mouseDown(within(region(1)).getByRole("tab", { name: /alpha/ }), {
    button: 0,
    clientX: 50,
    clientY: 15,
  });
  hold(790, 150);
  await waitFor(() => expect(markers()).toEqual(["pane"]));
  fireEvent.keyDown(window, { key: "Escape" });
  await waitFor(() => expect(markers()).toEqual([]));
});

test("keyboard_reorders_within_a_pane_and_keeps_focus", async () => {
  await setup(two);
  const alpha = within(region(1)).getByRole("tab", { name: /alpha/ });
  act(() => alpha.focus());
  fireEvent.keyDown(alpha, { key: "ArrowRight", altKey: true, shiftKey: true });
  await waitFor(() => expect(names(1)[1]).toMatch(/alpha/));
  expect(within(region(1)).getByRole("tab", { name: /alpha/ })).toHaveFocus();
  expect(announcer()).toHaveTextContent("Moved alpha to pane 1, position 2");
  fireEvent.keyDown(document.activeElement as Element, {
    key: "ArrowLeft",
    altKey: true,
    shiftKey: true,
  });
  await waitFor(() => expect(names(1)[0]).toMatch(/alpha/));
  expect(within(region(1)).getByRole("tab", { name: /alpha/ })).toHaveFocus();
});
