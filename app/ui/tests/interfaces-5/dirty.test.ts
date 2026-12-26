import { beforeEach, expect, test, vi } from "vitest";
import type { EditorHandle } from "../../src/editor/dirty";

vi.mock("../../src/api");

type Dirty = typeof import("../../src/editor/dirty");
let dirty: Dirty;

beforeEach(async () => {
  vi.resetModules();
  dirty = await import("../../src/editor/dirty");
});

const handle = (saved: boolean, calls: string[], name: string): EditorHandle => ({
  save: vi.fn(async () => {
    calls.push(name);
    return saved;
  }),
  discard: vi.fn(),
  blocked: () => null,
});

test("dirty_registry", async () => {
  expect(dirty.QUIT_EVENT).toBe("editor://quit-requested");
  const listener = vi.fn();
  const stop = dirty.subscribeDirty(listener);
  dirty.setDirty("/a", true);
  expect(dirty.isDirty("/a")).toBe(true);
  expect(dirty.dirtyPaths()).toEqual(["/a"]);
  expect(listener).toHaveBeenCalledTimes(1);
  dirty.setDirty("/a", false);
  expect(dirty.isDirty("/a")).toBe(false);
  expect(dirty.dirtyPaths()).toEqual([]);
  stop();

  const calls: string[] = [];
  const a = handle(true, calls, "a");
  const unregister = dirty.registerEditor("/a", a);
  expect(dirty.editorFor("/a")).toBe(a);
  dirty.setDirty("/a", true);
  unregister();
  expect(dirty.editorFor("/a")).toBeNull();
  expect(dirty.isDirty("/a")).toBe(false);

  const order = ["/c", "/a", "/b"];
  const handles = new Map<string, EditorHandle>();
  for (const path of order) {
    const h = handle(true, calls, path);
    handles.set(path, h);
    dirty.registerEditor(path, h);
    dirty.setDirty(path, true);
  }
  const clean = handle(true, calls, "/d");
  dirty.registerEditor("/d", clean);
  expect(dirty.dirtyPaths()).toEqual(order);

  calls.length = 0;
  await expect(dirty.saveAll()).resolves.toBe(true);
  expect(calls).toEqual(order);

  calls.length = 0;
  dirty.registerEditor("/a", handle(false, calls, "/a"));
  dirty.setDirty("/a", true);
  await expect(dirty.saveAll()).resolves.toBe(false);
  expect(calls).toEqual(["/c", "/a"]);
  expect(handles.get("/b")?.save).toHaveBeenCalledTimes(1);
  expect(clean.save).not.toHaveBeenCalled();
});

test("parked_editors_stay_dirty_and_savable", async () => {
  const calls: string[] = [];
  const parked = handle(true, calls, "parked");
  const state = { text: "fake parked text" };
  dirty.setDirty("/a", true);
  dirty.park("/a", state, parked);

  expect(dirty.isDirty("/a")).toBe(true);
  expect(dirty.dirtyPaths()).toEqual(["/a"]);
  expect(dirty.editorFor("/a")).toBe(parked);
  await expect(dirty.saveAll()).resolves.toBe(true);
  expect(calls).toEqual(["parked"]);

  expect(dirty.unpark("/a")).toBe(state);
  expect(dirty.unpark("/a")).toBeNull();

  dirty.park("/a", state, parked);
  dirty.drop("/a");
  expect(dirty.isDirty("/a")).toBe(false);
  expect(dirty.editorFor("/a")).toBeNull();
  expect(dirty.unpark("/a")).toBeNull();
});
