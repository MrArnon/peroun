import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { installMatchMedia, resetEnvironment } from "../theme/harness";
import { live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

// The gestures arrive well after the tabs, as on a slow machine.
let arrive: () => void = () => {};
const arrived = new Promise<void>((r) => {
  arrive = r;
});
vi.mock("../../src/workspace/tabDrag", async (original) => {
  await arrived;
  return original();
});

const W = 400;
const box = (left: number, right: number, bottom: number) =>
  ({ x: left, y: 0, left, top: 0, right, bottom, width: right - left, height: bottom }) as DOMRect;

let rects: { mockRestore(): void } | null = null;

beforeEach(() => {
  resetEnvironment();
  installMatchMedia(false);
  resetApi();
  rects = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (
    this: Element,
  ) {
    const section = this.closest("section[data-pane-id]");
    if (!section) return box(0, 0, 0);
    const left = [...document.querySelectorAll("section[data-pane-id]")].indexOf(section) * W;
    if (this === section) return box(left, left + W, 300);
    if (this.hasAttribute("data-pane-bar")) return box(left, left + W, 30);
    const i = [...section.querySelectorAll("[data-tab-id]")].indexOf(this);
    return i < 0 ? box(0, 0, 0) : box(left + i * 100, left + (i + 1) * 100, 30);
  });
});

afterEach(() => {
  cleanup();
  rects?.mockRestore();
  rects = null;
});

test("a_press_before_the_gestures_load_still_drags", async () => {
  const panes = [
    { tabs: ["chat:k1", "chat:k2"], active: "chat:k1" },
    { tabs: ["chat:k3"], active: "chat:k3" },
  ];
  localStorage.setItem("peroun.workspace.layout", JSON.stringify({ panes, focus: 0 }));
  mocks.agentList.mockResolvedValue(
    ["alpha", "beta", "gamma"].map((name, i) => live(`k${i + 1}`, `/work/${name}`, "ready")),
  );
  render(<App />);
  const pane = (n: number) => screen.getByRole("region", { name: `Pane ${n}` });
  const alpha = await within(await screen.findByRole("region", { name: "Pane 1" })).findByRole(
    "tab",
    { name: /alpha/ },
  );
  const markers = () =>
    [...document.querySelectorAll("[data-drop-marker]")].map((m) =>
      m.getAttribute("data-drop-marker"),
    );

  fireEvent.mouseDown(alpha, { button: 0, clientX: 50, clientY: 15 });
  fireEvent.mouseUp(window, { clientX: 50, clientY: 15 });
  fireEvent.mouseDown(alpha, { button: 0, clientX: 50, clientY: 15 });
  fireEvent.mouseMove(window, { buttons: 1, clientX: 600, clientY: 150 });
  arrive();
  await waitFor(() => expect(markers()).toEqual(["pane"]));
  fireEvent.mouseUp(window, { clientX: 600, clientY: 150 });
  await waitFor(() => expect(within(pane(2)).getAllByRole("tab")).toHaveLength(2));
  expect(within(pane(1)).getAllByRole("tab")).toHaveLength(1);
});
