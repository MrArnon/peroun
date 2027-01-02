import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test } from "vitest";
import { QuitGuardRow } from "../../src/workspace/settings13/QuitGuardRow";

const KEY = "peroun.quitGuard";
const NAME = "Ask before quitting while sessions work";

beforeEach(() => localStorage.clear());
afterEach(() => {
  cleanup();
  localStorage.clear();
});

test("the_tick_follows_another_windows_write", () => {
  render(<QuitGuardRow />);
  const tick = screen.getByRole("checkbox", { name: NAME });
  expect(tick).toBeChecked();
  act(() => {
    localStorage.setItem(KEY, "0");
    dispatchEvent(new StorageEvent("storage", { key: KEY, newValue: "0" }));
  });
  expect(tick).not.toBeChecked();
});

test("a_click_writes_and_shows_the_switch", () => {
  render(<QuitGuardRow />);
  const tick = screen.getByRole("checkbox", { name: NAME });
  fireEvent.click(tick);
  expect(tick).not.toBeChecked();
  expect(localStorage.getItem(KEY)).toBe("0");
  fireEvent.click(tick);
  expect(tick).toBeChecked();
  expect(localStorage.getItem(KEY)).toBe("1");
});
