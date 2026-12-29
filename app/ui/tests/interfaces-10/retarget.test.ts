import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { EditorHandle } from "../../src/editor/dirty";
import {
  initialWorkspace,
  reduce,
  type ViewerTab,
  viewerTabId,
  type WorkspaceState,
} from "../../src/workspace/store";

vi.mock("../../src/api");

type Action = Parameters<typeof reduce>[1];
type PaneData = { id: number; tabs: string[]; active: string | null };

const open = (s: WorkspaceState, path: string, mode = "file", line: number | null = null) =>
  reduce(s, { type: "openViewer", path, line, mode, cwd: "/r" } as Action);

const retarget = (from: string, to: string, tab?: string) =>
  ({ type: "retargetViewer", from, to, ...(tab ? { tab } : {}) }) as Action;

const viewer = (s: WorkspaceState, path: string) =>
  s.tabs.find((t) => t.id === viewerTabId(path)) as ViewerTab | undefined;

const panes = (s: WorkspaceState) => s.panes as unknown as PaneData[];

// Two panes: the first holds a.ts and the folder's two files, the second one more of its files.
const twoPanes = (): WorkspaceState => {
  let s = initialWorkspace();
  s = open(s, "/r/a.ts", "file", 3);
  s = open(s, "/r/dir/x.ts", "edit", 7);
  s = open(s, "/r/dir/sub/y.md", "diff");
  s = open(s, "/r/dirx.ts");
  s = open(s, "/r/dir/z.ts", "file", 12);
  const ids = (paths: string[]) => paths.map(viewerTabId);
  return {
    ...s,
    panes: [
      {
        id: 0,
        tabs: ids(["/r/a.ts", "/r/dir/x.ts", "/r/dir/sub/y.md", "/r/dirx.ts"]),
        active: viewerTabId("/r/dir/x.ts"),
        error: null,
      },
      { id: 1, tabs: ids(["/r/dir/z.ts"]), active: viewerTabId("/r/dir/z.ts"), error: null },
    ],
    focus: 0,
    nextPane: 2,
  } as unknown as WorkspaceState;
};

test("retarget_moves_tabs_by_file_and_folder", () => {
  const start = twoPanes();

  const file = reduce(start, retarget("/r/a.ts", "/r/b.ts"));
  expect(viewer(file, "/r/a.ts")).toBeUndefined();
  expect(viewer(file, "/r/b.ts")).toMatchObject({
    id: viewerTabId("/r/b.ts"),
    path: "/r/b.ts",
    title: "b.ts",
    mode: "file",
    line: 3,
  });
  expect(panes(file)[0].tabs[0]).toBe(viewerTabId("/r/b.ts"));
  expect(panes(file)[0].tabs.slice(1)).toEqual(panes(start)[0].tabs.slice(1));

  const folder = reduce(start, retarget("/r/dir", "/r/new"));
  expect(panes(folder)[0].tabs).toEqual(
    ["/r/a.ts", "/r/new/x.ts", "/r/new/sub/y.md", "/r/dirx.ts"].map(viewerTabId),
  );
  expect(panes(folder)[0].active).toBe(viewerTabId("/r/new/x.ts"));
  expect(panes(folder)[1]).toMatchObject({
    tabs: [viewerTabId("/r/new/z.ts")],
    active: viewerTabId("/r/new/z.ts"),
  });
  expect(viewer(folder, "/r/new/x.ts")).toMatchObject({ mode: "edit", line: 7 });
  expect(viewer(folder, "/r/new/sub/y.md")).toMatchObject({ mode: "diff" });
  expect(viewer(folder, "/r/new/z.ts")).toMatchObject({ mode: "file", line: 12 });
  expect(viewer(folder, "/r/dirx.ts"), "a sibling with the same prefix stays").toBeDefined();
  for (const gone of ["/r/dir/x.ts", "/r/dir/sub/y.md", "/r/dir/z.ts"]) {
    expect(viewer(folder, gone), gone).toBeUndefined();
  }

  const one = reduce(
    start,
    retarget("/r/dir/x.ts", "/r/dir/x-copy.ts", viewerTabId("/r/dir/x.ts")),
  );
  expect(viewer(one, "/r/dir/x-copy.ts")).toMatchObject({ mode: "edit", line: 7 });
  expect(viewer(one, "/r/dir/z.ts"), "only that tab").toBeDefined();
  expect(panes(one)[0].active).toBe(viewerTabId("/r/dir/x-copy.ts"));
  const onlyThat = reduce(start, retarget("/r/dir", "/r/new", viewerTabId("/r/dir/z.ts")));
  expect(viewer(onlyThat, "/r/new/z.ts")).toBeDefined();
  expect(viewer(onlyThat, "/r/dir/x.ts"), "the other tabs stay").toBeDefined();

  const onto = reduce(start, retarget("/r/dir/z.ts", "/r/a.ts"));
  const kept = onto.tabs.filter((t) => t.kind === "viewer" && (t as ViewerTab).path === "/r/a.ts");
  expect(kept, "the clean tab already on the new path closes").toHaveLength(1);
  expect(kept[0]).toMatchObject({ line: 12 });
  const listed = panes(onto).flatMap((p) => p.tabs);
  expect(listed.filter((id) => id === viewerTabId("/r/a.ts"))).toHaveLength(1);
  expect(listed).not.toContain(viewerTabId("/r/dir/z.ts"));

  expect(reduce(start, retarget("/r/none.ts", "/r/other.ts")).tabs).toEqual(start.tabs);
});

type Dirty = typeof import("../../src/editor/dirty");
let dirty: Dirty;

beforeEach(async () => {
  vi.resetModules();
  dirty = await import("../../src/editor/dirty");
});

afterEach(() => vi.useRealTimers());

const handle = (name: string, calls: string[]): EditorHandle => ({
  save: vi.fn(async () => {
    calls.push(name);
    return true;
  }),
  discard: vi.fn(),
  blocked: () => null,
});

const MOVED = "This file moved; it saves once it is open again";

test("dirty_move_keeps_text_and_parked_state", async () => {
  const calls: string[] = [];
  const mounted = handle("mounted", calls);
  dirty.registerEditor("/r/a.ts", mounted);
  dirty.setDirty("/r/a.ts", true);
  dirty.move("/r/a.ts", "/r/b.ts");
  expect(dirty.isDirty("/r/a.ts")).toBe(false);
  expect(dirty.isDirty("/r/b.ts")).toBe(true);
  expect(dirty.editorFor("/r/a.ts")).toBeNull();
  expect(dirty.editorFor("/r/b.ts")).toBe(mounted);
  expect(dirty.dirtyPaths()).toEqual(["/r/b.ts"]);

  const parked = handle("parked", calls);
  const state = { text: "fake unsaved text" };
  dirty.setDirty("/r/dir/x.ts", true);
  dirty.park("/r/dir/x.ts", state, parked);
  dirty.setDirty("/r/dirx.ts", true);
  dirty.move("/r/dir", "/r/new");
  expect(dirty.isDirty("/r/new/x.ts")).toBe(true);
  expect(dirty.isParked("/r/new/x.ts")).toBe(true);
  expect(dirty.isParked("/r/dir/x.ts")).toBe(false);
  expect(dirty.isDirty("/r/dirx.ts"), "a sibling with the same prefix stays").toBe(true);
  expect(dirty.unpark("/r/dir/x.ts")).toBeNull();
  expect(dirty.unpark("/r/new/x.ts")).toBe(state);
  expect(calls).toEqual([]);
});

test("dirty_move_parks_an_editor_that_unmounts_after_it", async () => {
  vi.useFakeTimers();
  const calls: string[] = [];
  const own = handle("own", calls);
  dirty.registerEditor("/r/a.ts", own);
  dirty.setDirty("/r/a.ts", true);
  dirty.move("/r/a.ts", "/r/b.ts");

  const state = { text: "fake unsaved text" };
  dirty.park("/r/a.ts", state, own);
  expect(dirty.isParked("/r/a.ts")).toBe(false);
  expect(dirty.isParked("/r/b.ts")).toBe(true);
  expect(dirty.isDirty("/r/b.ts")).toBe(true);
  const waiting = dirty.editorFor("/r/b.ts");
  expect(waiting, "a handle waits under the new path").not.toBeNull();
  expect(waiting?.blocked()).toBe(MOVED);
  await expect(waiting?.save()).resolves.toBe(false);
  await expect(dirty.saveAll()).resolves.toBe(false);
  expect(calls, "the old handle never saves under the old path").toEqual([]);
  expect(dirty.unpark("/r/b.ts")).toBe(state);

  dirty.registerEditor("/r/c.ts", own);
  dirty.setDirty("/r/c.ts", true);
  dirty.move("/r/c.ts", "/r/d.ts");
  vi.advanceTimersByTime(2_001);
  dirty.park("/r/c.ts", state, own);
  expect(dirty.isParked("/r/d.ts"), "the pending move lapses after 2 s").toBe(false);
});
