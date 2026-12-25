import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentEvent, Attachment } from "../../src/agent-types";
import { ChatView } from "../../src/chat/ChatView";
import { clearQueue, enqueue, setPaused } from "../../src/chat/queue";
import { createChatStore } from "../../src/chat/sessionStore";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

const KEY = "s-1";

let store: ReturnType<typeof createChatStore>;

const fakeAttachment: Attachment = {
  id: "att-fake-1",
  kind: "file",
  name: "fake-notes.txt",
  path: "/fake/work/fake-notes.txt",
  mediaType: null,
  bytes: 12,
  width: null,
  height: null,
  previewDataUrl: null,
};

const ready: AgentEvent = {
  kind: "ready",
  agentSessionId: "fake-agent-1",
  model: "fake-model",
  permissionMode: "default",
  cwd: "/fake/work",
  mcpServers: [],
  slashCommands: [],
};

const ask: AgentEvent = {
  kind: "permissionRequest",
  requestId: "req-fake-1",
  toolName: "Bash",
  input: { command: "echo fake" },
  canAllowAlways: false,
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

const rowFor = (text: string) => {
  const row = rows().find((r) => within(r).queryByText(text) !== null);
  if (!row) throw new Error(`no queued row with ${text}`);
  return row;
};

const announced = (text: string) =>
  Array.from(document.querySelectorAll('[role="status"], [role="alert"], [aria-live]')).some(
    (el) => el.textContent?.includes(text) ?? false,
  );

async function startRunning() {
  await send("first");
  expect(mocks.agentPrompt).toHaveBeenCalledTimes(1);
}

beforeEach(async () => {
  resetApi();
  mocks.attachmentRemove = vi.fn().mockResolvedValue(undefined);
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

test("send_while_running_queues", async () => {
  await startRunning();
  expect(queueList()).toBeNull();

  await send("next");
  expect(mocks.agentPrompt).toHaveBeenCalledTimes(1);
  expect(rows()).toHaveLength(1);
  const row = rowFor("next");
  expect(within(row).getByText("Queued")).toBeInTheDocument();
  expect(within(row).getByRole("button", { name: "Edit queued message" })).toBeInTheDocument();
  expect(within(row).getByRole("button", { name: "Remove queued message" })).toBeInTheDocument();
  expect(announced("Message queued")).toBe(true);
  expect(box().value).toBe("");
});

test("next_goes_when_the_turn_ends", async () => {
  await startRunning();
  const firstUuid = mocks.agentPrompt.mock.calls[0][2].uuid as string;
  await send("next");

  await act(async () => {
    store.dispatch(KEY, turnEnd(false));
  });
  expect(mocks.agentPrompt).toHaveBeenCalledTimes(2);
  expect(mocks.agentPrompt).toHaveBeenLastCalledWith(
    KEY,
    "next",
    expect.objectContaining({ uuid: expect.any(String), attachments: [] }),
  );
  const nextUuid = mocks.agentPrompt.mock.calls[1][2].uuid as string;
  expect(nextUuid).not.toBe(firstUuid);
  expect(queueList()).toBeNull();
  expect(announced("Sending queued message")).toBe(true);
});

test("order_is_kept", async () => {
  await startRunning();
  await send("alpha");
  await send("beta");
  expect(rows()).toHaveLength(2);
  expect(rows()[0]).toHaveTextContent("alpha");
  expect(rows()[1]).toHaveTextContent("beta");

  await act(async () => {
    store.dispatch(KEY, turnEnd(false));
  });
  expect(prompts()).toEqual(["first", "alpha"]);
  expect(rows()).toHaveLength(1);

  await act(async () => {
    store.dispatch(KEY, turnEnd(false));
  });
  expect(prompts()).toEqual(["first", "alpha", "beta"]);
  expect(queueList()).toBeNull();
});

test("pending_request_holds_the_queue", async () => {
  await startRunning();
  await send("next");
  push(ask);
  await act(async () => {
    store.dispatch(KEY, turnEnd(false));
  });
  expect(prompts()).toEqual(["first"]);
  expect(rows()).toHaveLength(1);

  await act(async () => {
    store.dispatch(KEY, {
      kind: "responded",
      requestId: "req-fake-1",
      response: { kind: "permission", decision: "allowOnce" },
    } as never);
  });
  expect(prompts()).toEqual(["first"]);

  await act(async () => {
    store.dispatch(KEY, { kind: "userPrompt", text: "a later turn" } as never);
  });
  await act(async () => {
    store.dispatch(KEY, turnEnd(false));
  });
  expect(prompts()).toEqual(["first", "next"]);
  expect(queueList()).toBeNull();
});

test("stop_pauses_and_sends_nothing", async () => {
  await startRunning();
  await send("alpha");
  await send("beta");

  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Interrupt" }));
  });
  expect(mocks.agentInterrupt).toHaveBeenCalledWith(KEY);
  expect(prompts()).toEqual(["first"]);

  await act(async () => {
    store.dispatch(KEY, turnEnd(true));
  });
  expect(prompts()).toEqual(["first"]);
  expect(screen.getByText("Queue paused")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Send next" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Clear" })).toBeInTheDocument();
  expect(rows()).toHaveLength(2);

  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Send next" }));
  });
  expect(prompts()).toEqual(["first", "alpha"]);
  expect(screen.queryByText("Queue paused")).toBeNull();
  expect(rows()).toHaveLength(1);

  await act(async () => {
    store.dispatch(KEY, turnEnd(false));
  });
  expect(prompts()).toEqual(["first", "alpha", "beta"]);
});

test("edit_and_remove", async () => {
  await startRunning();
  await send("next");

  const row = rowFor("next");
  await act(async () => {
    fireEvent.click(within(row).getByRole("button", { name: "Edit queued message" }));
  });
  const field = screen.getByRole("textbox", { name: "Queued message" }) as HTMLInputElement;
  expect(field.value).toBe("next");
  expect(field).toHaveFocus();
  expect(screen.getByRole("button", { name: "Save" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();

  fireEvent.change(field, { target: { value: "next, edited" } });
  await act(async () => {
    fireEvent.keyDown(field, { key: "Enter" });
  });
  expect(screen.queryByRole("textbox", { name: "Queued message" })).toBeNull();
  const edited = rowFor("next, edited");
  expect(within(edited).getByRole("button", { name: "Edit queued message" })).toHaveFocus();
  expect(mocks.agentPrompt).toHaveBeenCalledTimes(1);

  await act(async () => {
    enqueue(KEY, { text: "with a file", attachments: [fakeAttachment] });
  });
  expect(rows()).toHaveLength(2);
  const withFile = rowFor("with a file");
  expect(within(withFile).getByText(/\+1 attachment/)).toBeInTheDocument();

  await act(async () => {
    fireEvent.click(within(withFile).getByRole("button", { name: "Remove queued message" }));
  });
  expect(mocks.attachmentRemove).toHaveBeenCalledWith(KEY, "att-fake-1");
  expect(rows()).toHaveLength(1);
  expect(rows()[0]).toHaveTextContent("next, edited");
});

test("full_queue_keeps_the_text", async () => {
  await startRunning();
  for (let i = 1; i <= 10; i++) {
    await send(`queued ${i}`);
  }
  expect(rows()).toHaveLength(10);

  await send("one too many");
  expect(box().value).toBe("one too many");
  expect(rows()).toHaveLength(10);
  expect(announced("Up to 10 queued messages.")).toBe(true);
  expect(mocks.agentPrompt).toHaveBeenCalledTimes(1);
});

test("idle_with_a_queue_appends", async () => {
  await startRunning();
  await send("alpha");
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Interrupt" }));
  });
  await act(async () => {
    store.dispatch(KEY, turnEnd(true));
  });
  expect(screen.getByText("Queue paused")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Interrupt" })).toBeNull();

  await send("beta");
  expect(prompts()).toEqual(["first"]);
  expect(rows()).toHaveLength(2);
  expect(rows()[0]).toHaveTextContent("alpha");
  expect(rows()[1]).toHaveTextContent("beta");
});

test("closed_session_sends_nothing", async () => {
  await startRunning();
  await send("alpha");
  await send("beta");

  await act(async () => {
    store.dispatch(KEY, { kind: "closed", reason: "fake exit" });
  });
  expect(prompts()).toEqual(["first"]);

  await act(async () => {
    store.dispatch(KEY, turnEnd(false));
  });
  expect(prompts()).toEqual(["first"]);
});

test("queued_text_is_inert", async () => {
  await startRunning();
  await send("<b>x</b>");

  const list = queueList();
  expect(list).not.toBeNull();
  const row = rowFor("<b>x</b>");
  expect(row.querySelector("b")).toBeNull();
  expect(list?.querySelector("b")).toBeNull();
});
