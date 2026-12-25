import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import { ChatView } from "../../src/chat/ChatView";
import { clearQueue, setPaused } from "../../src/chat/queue";
import { createChatStore } from "../../src/chat/sessionStore";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

const KEY = "s-1";

let store: ReturnType<typeof createChatStore>;

const ready: AgentEvent = {
  kind: "ready",
  agentSessionId: "fake-agent-1",
  model: "fake-model",
  permissionMode: "default",
  cwd: "/fake/work",
  mcpServers: [],
  slashCommands: [],
};

const turnEnd = (isError: boolean): AgentEvent => ({ kind: "turnEnd", isError, durationMs: 1 });

const push = (event: AgentEvent) =>
  act(() => {
    store.dispatch(KEY, event);
  });

const box = () => screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;

async function send(text: string) {
  fireEvent.change(box(), { target: { value: text } });
  await act(async () => {
    fireEvent.keyDown(box(), { key: "Enter" });
  });
}

const queueList = () => screen.queryByRole("list", { name: "Queued messages" });

const rows = () => {
  const list = queueList();
  return list ? within(list).getAllByRole("listitem") : [];
};

async function startRunning() {
  await send("first");
  expect(mocks.agentPrompt).toHaveBeenCalledTimes(1);
}

beforeEach(async () => {
  resetApi();
  store = createChatStore();
  render(<ChatView sessionKey={KEY} title="Fake chat" cwd="/fake/work" store={store} />);
  await act(async () => {});
  push(ready);
});

afterEach(() => {
  cleanup();
  clearQueue(KEY);
  setPaused(KEY, false);
});

const removeButtons = () => screen.getAllByRole("button", { name: "Remove queued message" });
const editButtons = () => screen.getAllByRole("button", { name: "Edit queued message" });

test("remove_moves_focus_to_the_next_row_then_the_message_box", async () => {
  await startRunning();
  await send("alpha");
  await send("beta");
  removeButtons()[0].focus();
  await act(async () => {
    fireEvent.click(removeButtons()[0]);
  });
  expect(rows()).toHaveLength(1);
  expect(editButtons()[0]).toHaveFocus();

  removeButtons()[0].focus();
  await act(async () => {
    fireEvent.click(removeButtons()[0]);
  });
  expect(queueList()).toBeNull();
  expect(box()).toHaveFocus();
});

test("clear_and_send_next_leave_focus_in_the_message_box", async () => {
  await startRunning();
  await send("alpha");
  await send("beta");
  push(turnEnd(true));
  await act(async () => {});
  const sendNext = screen.getByRole("button", { name: "Send next" });
  sendNext.focus();
  await act(async () => {
    fireEvent.click(sendNext);
  });
  expect(box()).toHaveFocus();

  push(turnEnd(true));
  await act(async () => {});
  const clear = screen.getByRole("button", { name: "Clear" });
  clear.focus();
  await act(async () => {
    fireEvent.click(clear);
  });
  expect(queueList()).toBeNull();
  expect(box()).toHaveFocus();
});
