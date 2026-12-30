import { act, cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { button, closeMenu, MENU, menuGone, nav, renderBar } from "../p11-activity/bar";
import { resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const HEIGHT = 190;
const rect = (top: number, height: number) =>
  ({ top, bottom: top + height, left: 0, right: 48, width: 48, height, x: 0, y: top }) as DOMRect;

beforeEach(() => {
  resetApi();
  localStorage.clear();
  const real = HTMLElement.prototype.getBoundingClientRect;
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (
    this: HTMLElement,
  ) {
    if (this.getAttribute("role") === "menu") return rect(0, HEIGHT);
    if (this.getAttribute("aria-label") === "Settings") return rect(innerHeight - 40, 40);
    return real.call(this);
  });
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const topOf = (menu: HTMLElement) => Number.parseFloat(menu.style.top);

test("the_checklist_stays_inside_the_window_low_on_the_bar", async () => {
  await renderBar();
  fireEvent.contextMenu(nav(), { clientX: 12, clientY: innerHeight - 20 });
  const menu = await screen.findByRole("menu", { name: MENU });
  expect(topOf(menu) + HEIGHT).toBeLessThanOrEqual(innerHeight);
  expect(topOf(menu)).toBeGreaterThanOrEqual(0);
  closeMenu(menu);
  await menuGone();

  fireEvent.contextMenu(nav(), { clientX: 12, clientY: 80 });
  const high = await screen.findByRole("menu", { name: MENU });
  expect(topOf(high)).toBe(80);
});

test("shift_f10_on_settings_keeps_the_checklist_inside_the_window", async () => {
  await renderBar();
  const settings = button("Settings");
  act(() => settings.focus());
  fireEvent.keyDown(settings, { key: "F10", code: "F10", shiftKey: true });
  const menu = await screen.findByRole("menu", { name: MENU });
  expect(topOf(menu) + HEIGHT).toBeLessThanOrEqual(innerHeight);
});
