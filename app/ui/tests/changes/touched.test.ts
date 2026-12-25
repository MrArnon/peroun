import { expect, test } from "vitest";
import { EDIT_TOOLS, touchedFiles } from "../../src/changes/touched";
import type { ChatItem } from "../../src/chat/reducer";

const tool = (name: string, input: unknown, id = name): ChatItem =>
  ({ kind: "tool", toolUseId: `t-${id}`, name, input, result: null }) as ChatItem;

test("edit_tools_give_paths", () => {
  expect([...EDIT_TOOLS].sort()).toEqual(["Edit", "MultiEdit", "NotebookEdit", "Write"]);
  const items = [
    tool("Write", { file_path: "/repo/src/a.ts", content: "x" }, "w1"),
    tool("Edit", { file_path: "/repo/src/a.ts", old_string: "x", new_string: "y" }),
    tool("MultiEdit", { file_path: "/repo/b.md", edits: [] }),
    tool("NotebookEdit", { notebook_path: "/repo/n.ipynb", new_source: "x" }),
    tool("Read", { file_path: "/repo/c.ts" }),
    tool("Write", { file_path: "/elsewhere/x.txt", content: "x" }, "w2"),
  ];
  expect(touchedFiles(items, "/repo")).toEqual({
    inside: ["b.md", "n.ipynb", "src/a.ts"],
    outside: ["/elsewhere/x.txt"],
  });
});

test("windows_paths", () => {
  const items = [tool("Write", { file_path: "C:\\repo\\src\\a.ts", content: "x" })];
  expect(touchedFiles(items, "C:\\repo")).toEqual({ inside: ["src/a.ts"], outside: [] });
});

test("bad_inputs_are_skipped", () => {
  const items = [
    tool("Write", { file_path: 42, content: "x" }, "w1"),
    tool("Edit", { old_string: "x", new_string: "y" }),
    tool("NotebookEdit", { notebook_path: null }),
    tool("MultiEdit", null),
    tool("Write", null, "w2"),
  ];
  expect(touchedFiles(items, "/repo")).toEqual({ inside: [], outside: [] });
});
