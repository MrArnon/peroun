import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { TaskInfo } from "../../src/agent-types";
import TasksPanel from "../../src/chat/tasks/TasksPanel";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

afterEach(cleanup);

const done: TaskInfo = {
  taskId: "t1",
  status: "completed",
  description: "Fake build",
  kind: "shell",
  subagentType: null,
  toolUseId: null,
  backgrounded: false,
  lastToolName: null,
  summary: Array.from({ length: 10 }, (_, i) => `fake line ${i + 1}`).join("\n"),
  tokens: null,
  toolUses: null,
  durationMs: null,
  typeWord: null,
  workflowName: null,
  ambient: false,
  parentTaskId: null,
};

test("folded_summary_is_clamped_until_shown", () => {
  render(<TasksPanel sessionKey="s-1" tasks={[done]} onClearFinished={() => {}} />);
  const summary = screen.getByText(/fake line 1\b/);
  expect(summary).toHaveClass("task-folded");
  fireEvent.click(screen.getByRole("button", { name: "Show more" }));
  expect(screen.getByText(/fake line 10/)).not.toHaveClass("task-folded");
});
