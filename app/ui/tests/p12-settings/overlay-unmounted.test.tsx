import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { useSettingsFolds } from "../../src/workspace/settingsFolds";

const KEY = "peroun.settingsFolded";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

test("a_storage_event_while_settings_is_closed_replaces_a_refused_fold", () => {
  localStorage.setItem(KEY, JSON.stringify([]));
  const first = renderHook(() => useSettingsFolds());
  const set = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new Error("fake quota 0000");
  });
  act(() => first.result.current.toggle("chat"));
  expect(first.result.current.isFolded("chat")).toBe(true);
  first.unmount();
  set.mockRestore();

  localStorage.setItem(KEY, JSON.stringify(["viewers"]));
  window.dispatchEvent(new StorageEvent("storage", { key: KEY }));

  const again = renderHook(() => useSettingsFolds());
  expect(again.result.current.isFolded("chat")).toBe(false);
  expect(again.result.current.isFolded("viewers")).toBe(true);
});
