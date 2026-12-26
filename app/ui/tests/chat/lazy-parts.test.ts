import { expect, test, vi } from "vitest";

const loads = vi.hoisted(() => ({ queue: 0, question: 0, diff: 0 }));

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/chat/QueueList", () => {
  loads.queue++;
  return { QueueList: () => null };
});
vi.mock("../../src/chat/QuestionCard", () => {
  loads.question++;
  return { QuestionCard: () => null };
});
vi.mock("../../src/chat/DiffView", () => {
  loads.diff++;
  return { DiffView: () => null };
});

test("chat_parts_do_not_load_with_the_chat", async () => {
  await import("../../src/chat/ChatView");
  await import("../../src/chat/MessageList");
  await import("../../src/chat/ToolCard");
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(loads).toEqual({ queue: 0, question: 0, diff: 0 });
});
