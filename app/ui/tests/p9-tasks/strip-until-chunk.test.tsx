import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { resetApi } from "../workspace/helpers";
import { chips, pushReady, pushTask, stubWindow, task } from "./fake-tasks";

const gate = vi.hoisted(() => {
  let open: () => void = () => {};
  const held = new Promise<void>((resolve) => {
    open = resolve;
  });
  return { held, open: () => open() };
});

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/chat/tasks/TasksPanel", async (importOriginal) => {
  await gate.held;
  return importOriginal();
});
vi.mock("../../src/chat/tasks/TasksBar", async (importOriginal) => {
  await gate.held;
  return importOriginal();
});

await import("../../src/api");

beforeEach(() => {
  resetApi();
  stubWindow();
});

afterEach(cleanup);

test("the_strip_shows_until_the_chunk_loads", async () => {
  render(<ChatView sessionKey="s-1" title="Chat" cwd="/fake/project" />);
  pushReady();
  pushTask(task({ taskId: "t1", description: "Fake build" }));

  expect(screen.getByRole("button", { name: "1 task running" })).toBeInTheDocument();
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 100));
  });
  expect(screen.getByRole("button", { name: "1 task running" })).toBeInTheDocument();
  expect(chips()).toHaveLength(0);
  expect(screen.queryByRole("list", { name: "Tasks" })).not.toBeInTheDocument();

  await act(async () => {
    gate.open();
    await gate.held;
  });
  await waitFor(() => expect(chips()).toHaveLength(1));
  expect(chips()[0]).toHaveAccessibleName(/^Shell: Fake build/);
});
