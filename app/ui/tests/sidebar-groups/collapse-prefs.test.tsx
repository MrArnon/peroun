import "@testing-library/jest-dom/vitest";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  COLLAPSE_DEFAULT_KEY,
  collapseByDefault,
  setCollapseByDefault,
  useCollapseByDefault,
} from "../../src/groupPrefs";

function Probe() {
  return <p>{useCollapseByDefault() ? "on" : "off"}</p>;
}

beforeEach(() => localStorage.removeItem(COLLAPSE_DEFAULT_KEY));

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test.each([null, "true", "False", "0", "", "no"])("stored %s counts as on", (raw) => {
  if (raw !== null) localStorage.setItem(COLLAPSE_DEFAULT_KEY, raw);
  expect(collapseByDefault()).toBe(true);
});

test("unreadable storage counts as on", () => {
  localStorage.setItem(COLLAPSE_DEFAULT_KEY, "false");
  vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
    throw new Error("denied");
  });
  expect(collapseByDefault()).toBe(true);
});

test("set stores the flag and notifies subscribers", () => {
  render(<Probe />);
  expect(screen.getByText("on")).toBeInTheDocument();
  act(() => setCollapseByDefault(false));
  expect(localStorage.getItem(COLLAPSE_DEFAULT_KEY)).toBe("false");
  expect(screen.getByText("off")).toBeInTheDocument();
  act(() => setCollapseByDefault(true));
  expect(localStorage.getItem(COLLAPSE_DEFAULT_KEY)).toBe("true");
  expect(screen.getByText("on")).toBeInTheDocument();
});

test("a storage event from another window updates subscribers", () => {
  render(<Probe />);
  act(() => {
    localStorage.setItem(COLLAPSE_DEFAULT_KEY, "false");
    window.dispatchEvent(new StorageEvent("storage", { key: COLLAPSE_DEFAULT_KEY }));
  });
  expect(screen.getByText("off")).toBeInTheDocument();
});

test("a failing write keeps the setting", () => {
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new Error("full");
  });
  expect(() => setCollapseByDefault(false)).not.toThrow();
  expect(collapseByDefault()).toBe(true);
});
