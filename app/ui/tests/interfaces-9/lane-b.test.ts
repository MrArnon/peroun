// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";
import type { TaskInfo, TaskKind } from "../../src/agent-types";

const src: string = fileURLToPath(new URL("../../src/", import.meta.url));
const read = (rel: string): string => readFileSync(`${src}${rel}`, "utf8");

test("tool_card_rules_are_lane_b_s_file", () => {
  expect(read("chat/ToolCard.tsx")).toMatch(/import\s+["']\.\/tool-card\.css["']/);
  expect(read("chat/tool-card.css")).toMatch(/(^|\n)\.tool-card[\s{.:,[]/);
});

test("task_info_has_the_new_fields", () => {
  const kinds: TaskKind[] = ["shell", "subagent", "workflow", "monitor", "other"];
  const fields: Pick<TaskInfo, "kind" | "typeWord" | "workflowName" | "ambient" | "parentTaskId"> =
    { kind: "other", typeWord: null, workflowName: null, ambient: false, parentTaskId: null };
  const filled: Pick<TaskInfo, "typeWord" | "workflowName" | "ambient" | "parentTaskId"> = {
    typeWord: "fake-word",
    workflowName: "fake-workflow",
    ambient: true,
    parentTaskId: "tfake-parent",
  };
  expect(kinds).toContain(fields.kind);
  expect(filled.ambient).toBe(true);
});
