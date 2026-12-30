// The activity bar's stubs P11-T02 leaves for its lane, which deletes this file.
import { cleanup, render, renderHook } from "@testing-library/react";
import { type ComponentType, createElement } from "react";
import { afterEach, beforeEach, expect, test } from "vitest";
import {
  ACTIVITY_HIDDEN_KEY,
  setActivityHidden,
  useActivityHidden,
} from "../../src/workspace/activityPrefs";

type Views = Parameters<typeof setActivityHidden>[0];

beforeEach(() => localStorage.clear());

afterEach(() => {
  cleanup();
  localStorage.clear();
});

test("the_prefs_stub_hides_nothing_and_refuses_writes", () => {
  expect(ACTIVITY_HIDDEN_KEY).toBe("peroun.activityHidden");
  expect(renderHook(() => useActivityHidden()).result.current).toEqual([]);

  localStorage.setItem(ACTIVITY_HIDDEN_KEY, JSON.stringify(["search"]));
  expect(renderHook(() => useActivityHidden()).result.current).toEqual([]);
  localStorage.removeItem(ACTIVITY_HIDDEN_KEY);

  expect(setActivityHidden([])).toBe(false);
  expect(setActivityHidden(["search"] as unknown as Views)).toBe(false);
  expect(localStorage.getItem(ACTIVITY_HIDDEN_KEY)).toBeNull();
  expect(renderHook(() => useActivityHidden()).result.current).toEqual([]);
});

test("the_menu_stub_renders_nothing", async () => {
  const module = (await import("../../src/workspace/activityMenu")) as unknown as {
    default: ComponentType<Record<string, unknown>>;
  };
  const view = render(createElement(module.default, {}));
  expect(view.container.innerHTML).toBe("");
});
