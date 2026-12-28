import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { TaskInfo } from "../../src/agent-types";
import { TasksSlot } from "../../src/chat/TasksSlot";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

afterEach(cleanup);

const running: TaskInfo = {
  taskId: "t1",
  status: "running",
  description: "Fake build",
  kind: "shell",
  subagentType: null,
  toolUseId: null,
  backgrounded: false,
  lastToolName: null,
  summary: null,
  tokens: null,
  toolUses: null,
  durationMs: null,
  typeWord: null,
  workflowName: null,
  ambient: false,
  parentTaskId: null,
};

const strip = (key: string) =>
  render(<TasksSlot sessionKey={key} tasks={[running]} onClearFinished={() => {}} />);

test("strip_state_is_kept_per_session", async () => {
  const first = strip("fake-a");
  fireEvent.click(screen.getByRole("button", { name: "1 task running" }));
  await screen.findByRole("list", { name: "Tasks" });
  first.unmount();

  strip("fake-a");
  expect(screen.getByRole("button", { name: "1 task running" })).toHaveAttribute(
    "aria-expanded",
    "true",
  );
  fireEvent.click(screen.getByRole("button", { name: "1 task running" }));
  cleanup();

  strip("fake-a");
  expect(screen.getByRole("button", { name: "1 task running" })).toHaveAttribute(
    "aria-expanded",
    "false",
  );
  cleanup();

  strip("fake-b");
  expect(screen.getByRole("button", { name: "1 task running" })).toHaveAttribute(
    "aria-expanded",
    "false",
  );
});

test("strip_starts_closed_for_a_key_named_like_an_object_method", () => {
  strip("constructor");
  expect(screen.getByRole("button", { name: "1 task running" })).toHaveAttribute(
    "aria-expanded",
    "false",
  );
});
