import "@testing-library/jest-dom/vitest";
import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

type Meta = typeof import("../../src/workspace/sessionMeta");

const KEY = "peroun.sessionMeta";
const NOW = Date.UTC(2026, 5, 15, 12, 0, 0);

// Each test loads a fresh copy of the store, so what it read at load time is under test.
const load = async (): Promise<Meta> => {
  vi.resetModules();
  return import("../../src/workspace/sessionMeta");
};

type Stored = { version: number; sessions: Record<string, Record<string, unknown>> };

const stored = (): Stored | null => {
  const raw = localStorage.getItem(KEY);
  return raw === null ? null : (JSON.parse(raw) as Stored);
};

beforeEach(() => {
  localStorage.clear();
  vi.useFakeTimers({ toFake: ["Date"], now: NOW });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.useRealTimers();
  localStorage.clear();
});

test("marks_round_trip", async () => {
  const meta = await load();
  expect(meta.META_KEY).toBe(KEY);
  expect(meta.MAX_MARKED).toBe(5000);
  expect(meta.MAX_NAME).toBe(120);

  meta.setSessionMarks("id-1", { pinned: true, name: "Alpha work" });

  const saved = stored();
  expect(saved?.version).toBe(1);
  expect(saved?.sessions["id-1"]).toMatchObject({ pinned: true, name: "Alpha work", at: NOW });

  const marks = meta.sessionMarks("id-1");
  expect(marks).toMatchObject({ pinned: true, name: "Alpha work", at: NOW });

  vi.setSystemTime(NOW + 5_000);
  meta.setSessionMarks("id-1", { unread: true });
  expect(meta.sessionMarks("id-1")).toMatchObject({
    pinned: true,
    name: "Alpha work",
    unread: true,
    at: NOW + 5_000,
  });

  const again = await load();
  expect(again.sessionMarks("id-1")).toMatchObject({ pinned: true, name: "Alpha work" });
  expect(again.sessionMarks("id-unknown")).toBeUndefined();
});

test("empty_entries_are_removed", async () => {
  const meta = await load();
  meta.setSessionMarks("id-1", { pinned: true });
  meta.setSessionMarks("id-2", { archived: true });
  expect(meta.sessionMarks("id-1")).toBeDefined();

  meta.setSessionMarks("id-1", { pinned: false });

  expect(meta.sessionMarks("id-1")).toBeUndefined();
  expect(stored()?.sessions ?? {}).not.toHaveProperty("id-1");
  expect(meta.sessionMarks("id-2")).toMatchObject({ archived: true });

  meta.setSessionMarks("id-3", { unread: true });
  meta.markRead("id-3");
  expect(meta.sessionMarks("id-3")).toBeUndefined();
  expect(stored()?.sessions ?? {}).not.toHaveProperty("id-3");
});

test("names_are_cleaned_and_cut", async () => {
  const meta = await load();
  expect(meta.cleanName(" a\u202Eb\n  c ")).toBe("ab c");
  expect(meta.cleanName("\u0007tab   here\u200F")).toBe("tab here");
  expect(meta.cleanName("x".repeat(200))).toHaveLength(120);

  meta.setSessionMarks("id-1", { name: "y".repeat(200) });
  expect(meta.sessionMarks("id-1")?.name).toBe("y".repeat(120));

  meta.setSessionMarks("id-2", { name: "Alpha work", pinned: true });
  meta.setSessionMarks("id-2", { name: "" });
  expect(meta.sessionMarks("id-2")?.name).toBeUndefined();
  expect(meta.sessionMarks("id-2")).toMatchObject({ pinned: true });

  meta.setSessionMarks("id-3", { name: "Only a name" });
  meta.setSessionMarks("id-3", { name: "   " });
  expect(meta.sessionMarks("id-3")).toBeUndefined();
});

test("oldest_unpinned_go_first", async () => {
  const sessions: Record<string, Record<string, unknown>> = {};
  sessions["id-0"] = { pinned: true, at: 1_000 };
  for (let i = 1; i < 5000; i++) sessions[`id-${i}`] = { unread: true, at: 1_000 + i };
  localStorage.setItem(KEY, JSON.stringify({ version: 1, sessions }));

  const meta = await load();
  expect(meta.sessionMarks("id-1")).toMatchObject({ unread: true });

  meta.setSessionMarks("id-new", { unread: true });

  expect(meta.sessionMarks("id-new")).toMatchObject({ unread: true });
  expect(meta.sessionMarks("id-0")).toMatchObject({ pinned: true });
  expect(meta.sessionMarks("id-1")).toBeUndefined();
  expect(meta.sessionMarks("id-2")).toMatchObject({ unread: true });
  const saved = stored()?.sessions ?? {};
  expect(Object.keys(saved)).toHaveLength(5000);
  expect(saved).toHaveProperty("id-0");
  expect(saved).not.toHaveProperty("id-1");
});

test("storage_failures_keep_memory", async () => {
  const meta = await load();
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new Error("quota exceeded (fake)");
  });
  expect(() => meta.setSessionMarks("id-1", { pinned: true, name: "Alpha work" })).not.toThrow();
  expect(meta.sessionMarks("id-1")).toMatchObject({ pinned: true, name: "Alpha work" });
  expect(meta.displayName("id-1", "Agent title")).toBe("Alpha work");
  vi.restoreAllMocks();

  localStorage.setItem(KEY, "{not json");
  const broken = await load();
  expect(broken.sessionMarks("id-1")).toBeUndefined();
  expect(broken.displayName("id-1", "Agent title")).toBe("Agent title");

  localStorage.setItem(KEY, JSON.stringify({ version: 1, sessions: { "id-1": { pinned: true } } }));
  vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
    throw new Error("storage unavailable (fake)");
  });
  const unreadable = await load();
  expect(unreadable.sessionMarks("id-1")).toBeUndefined();
  unreadable.setSessionMarks("id-2", { unread: true });
  expect(unreadable.sessionMarks("id-2")).toMatchObject({ unread: true });
});

test("display_name_rule", async () => {
  const meta = await load();
  meta.setSessionMarks("id-1", { name: "Alpha work" });
  meta.setSessionMarks("id-2", { pinned: true });

  expect(meta.displayName("id-1", "Agent title")).toBe("Alpha work");
  expect(meta.displayName("id-2", "Agent title")).toBe("Agent title");
  expect(meta.displayName("id-unknown", "Agent title")).toBe("Agent title");
  expect(meta.displayName(null, "Folder name")).toBe("Folder name");
  expect(meta.displayName(undefined, "Folder name")).toBe("Folder name");
});

test("subscribers_and_other_windows", async () => {
  const meta = await load();
  const { result } = renderHook(() => meta.useSessionMarks());
  expect(result.current["id-1"]).toBeUndefined();

  act(() => meta.setSessionMarks("id-1", { name: "Alpha work" }));
  expect(result.current["id-1"]).toMatchObject({ name: "Alpha work" });

  act(() => meta.markUnread("id-1"));
  expect(result.current["id-1"]).toMatchObject({ name: "Alpha work", unread: true });

  const fromElsewhere = JSON.stringify({
    version: 1,
    sessions: { "id-1": { name: "Renamed elsewhere", at: NOW }, "id-9": { pinned: true, at: NOW } },
  });
  localStorage.setItem(KEY, fromElsewhere);
  act(() => {
    window.dispatchEvent(
      new StorageEvent("storage", {
        key: KEY,
        newValue: fromElsewhere,
        storageArea: localStorage,
      }),
    );
  });

  expect(result.current["id-1"]).toMatchObject({ name: "Renamed elsewhere" });
  expect(result.current["id-1"]?.unread).toBeFalsy();
  expect(result.current["id-9"]).toMatchObject({ pinned: true });
  expect(meta.sessionMarks("id-9")).toMatchObject({ pinned: true });
});
