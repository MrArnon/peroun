import { afterEach, expect, test, vi } from "vitest";
import { row, SERVER, settle } from "./harness";

// Alone in its file: the asker's module is evaluated once per file.
const h = vi.hoisted(() => ({ loads: 0, starts: 0 }));

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/workspace/mcpRecheck", () => {
  h.loads += 1;
  if (h.loads === 1) throw new Error("the chunk did not load");
  return {
    startRecheck: () => {
      h.starts += 1;
      return { recheckAll: () => {}, stop: () => {} };
    },
  };
});

afterEach(async () => {
  const watch = await import("../../src/workspace/mcpWatch");
  for (const key of ["k1", "k2"]) watch.dropSession(key);
});

test("a_failed_load_is_tried_again_with_the_next_problem", async () => {
  const watch = await import("../../src/workspace/mcpWatch");
  watch.setFromReady("k1", "/work/alpha", [row(SERVER, "failed")]);
  await settle();
  expect(h.loads).toBe(1);
  expect(h.starts).toBe(0);

  watch.setFromReady("k2", "/work/beta", [row(SERVER, "failed")]);
  await vi.waitFor(() => expect(h.starts).toBe(1));
  expect(h.loads).toBe(2);
});
