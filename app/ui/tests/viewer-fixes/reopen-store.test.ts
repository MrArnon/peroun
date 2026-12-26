import { expect, test } from "vitest";
import { initialWorkspace, reduce, type ViewerTab } from "../../src/workspace/store";

test("opening the same file and line again counts as a new open", () => {
  const open = { type: "openViewer", path: "/r/a.ts", line: 3, mode: "file", cwd: "/r" } as const;
  const viewers = (s: ReturnType<typeof initialWorkspace>) =>
    s.tabs.filter((t): t is ViewerTab => t.kind === "viewer");
  const first = reduce(initialWorkspace(), open);
  const again = reduce(first, open);
  expect(viewers(again)).toHaveLength(1);
  expect(viewers(again)[0].opened).not.toBe(viewers(first)[0].opened);
  expect(viewers(reduce(again, open))[0].opened).not.toBe(viewers(again)[0].opened);
});
