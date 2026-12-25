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

const prompts = () => mocks.agentPrompt.mock.calls.map((c) => c[1] as string);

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

test("a_failed_stop_does_not_pause_the_queue_later", async () => {
  await startRunning();
  mocks.agentInterrupt = vi.fn().mockRejectedValue(new Error("fake stop failure"));
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Interrupt" }));
  });
  await send("queued after the failed stop");
  expect(rows()).toHaveLength(1);

  push(turnEnd(false));
  await act(async () => {});
  expect(prompts()).toEqual(["first", "queued after the failed stop"]);
});
