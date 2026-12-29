import { beforeEach, expect, test, vi } from "vitest";

vi.mock("../../src/api");

type Watch = typeof import("../../src/workspace/mcpWatch");
type Rows = Parameters<Watch["setFromReady"]>[2];
let watch: Watch;

beforeEach(async () => {
  vi.resetModules();
  watch = await import("../../src/workspace/mcpWatch");
});

const rows = (...list: [string, string][]): Rows =>
  list.map(([name, status]) => ({
    name,
    status,
    source: null,
    scope: null,
    error: null,
    toolCount: 0,
    serverVersion: null,
  })) as unknown as Rows;

const names = () =>
  watch
    .problems()
    .map((p) => `${p.name}:${p.status}`)
    .sort();

// The events of the extensions shell's problem_marker_counts, with the counts the marker showed.
test("mcp_rows_moved_unchanged", () => {
  const changes = vi.fn();
  const stop = watch.subscribe(changes);
  expect(watch.problemCount()).toBe(0);
  expect(watch.problems()).toEqual([]);

  watch.setFromReady("k1", "/work/alpha", rows(["docs", "failed"], ["tracker", "needs-auth"]));
  watch.setFromReady("k2", "/work/beta", rows(["docs", "failed"], ["search", "connected"]));
  expect(watch.problemCount()).toBe(2);
  expect(names()).toEqual(["docs:failed", "tracker:needs-auth"]);
  expect(changes).toHaveBeenCalled();

  watch.setFromStatus("k1", "/work/alpha", rows(["docs", "connected"], ["tracker", "connected"]));
  expect(watch.problemCount()).toBe(1);
  expect(names()).toEqual(["docs:failed"]);

  watch.setFromStatus("k2", "/work/beta", rows(["docs", "connected"], ["search", "connected"]));
  expect(watch.problemCount()).toBe(0);

  watch.setFromStatus("k2", "/work/beta", rows(["docs", "failed"]));
  expect(watch.problemCount()).toBe(1);
  watch.dropSession("k2");
  expect(watch.problemCount()).toBe(0);

  watch.setFromReady("k3", "/work/gamma", rows(["files", "pending"], ["notes", "disabled"]));
  watch.setFromReady("k4", "/work/delta", rows(["misc", "unknown"], ["docs", "needs-auth"]));
  expect(watch.problemCount(), "only failed and needs-auth count").toBe(1);
  watch.setFromReady("k4", "/work/delta", rows(["misc", "unknown"]));
  expect(watch.problemCount(), "a ready frame overwrites").toBe(0);

  const calls = changes.mock.calls.length;
  stop();
  watch.setFromReady("k5", "/work/epsilon", rows(["docs", "failed"]));
  expect(changes.mock.calls.length).toBe(calls);
  expect(watch.problemCount()).toBe(1);
});

test("the workspace reads the marker from the moved map", async () => {
  const { read } = await import("./source");
  const workspace = read("app/ui/src/workspace/Workspace.tsx");
  for (const call of ["setFromReady(", "setFromStatus(", "dropSession(", "problemCount("]) {
    expect(workspace, `Workspace.tsx calls ${call}`).toContain(call);
  }
  expect(workspace).toMatch(/from\s+["']\.\/mcpWatch["']/);
});
