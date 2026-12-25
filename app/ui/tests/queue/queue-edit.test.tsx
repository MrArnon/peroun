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

const file = (id: string): Attachment => ({
  id,
  kind: "file",
  name: "fake-notes.txt",
  path: "/fake/work/fake-notes.txt",
  mediaType: null,
  bytes: 12,
  width: null,
  height: null,
  previewDataUrl: null,
});

const ready: AgentEvent = {
  kind: "ready",
  agentSessionId: "fake-agent-1",
  model: "fake-model",
  permissionMode: "default",
  cwd: "/fake/work",
  mcpServers: [],
  slashCommands: [],
};

const box = () => screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;
const field = () => screen.getByRole("textbox", { name: "Queued message" }) as HTMLInputElement;
const prompts = () => mocks.agentPrompt.mock.calls.map((c) => c[1] as string);
const list = () => screen.queryByRole("list", { name: "Queued messages" });
const editButtons = () => screen.getAllByRole("button", { name: "Edit queued message" });

async function send(text: string) {
  fireEvent.change(box(), { target: { value: text } });
  await act(async () => {
    fireEvent.keyDown(box(), { key: "Enter" });
  });
}

const endTurn = () =>
  act(async () => {
    store.dispatch(KEY, { kind: "turnEnd", isError: false, durationMs: 1 });
  });

beforeEach(async () => {
  resetApi();
  mocks.attachmentRemove = vi.fn().mockResolvedValue(undefined);
  store = createChatStore();
  render(<ChatView sessionKey={KEY} title="Fake chat" cwd="/fake/work" store={store} />);
  await act(async () => {});
  act(() => {
    store.dispatch(KEY, ready);
  });
});

afterEach(() => {
  cleanup();
  clearQueue(KEY);
  setPaused(KEY, false);
});

test("a first row in edit holds the queue at the turn end", async () => {
  await send("first");
  await send("next");
  await act(async () => {
    fireEvent.click(editButtons()[0]);
  });
  fireEvent.change(field(), { target: { value: "next, edited" } });

  await endTurn();
  expect(prompts()).toEqual(["first"]);
  expect(field().value).toBe("next, edited");
  expect(screen.getByText("Queue paused")).toBeInTheDocument();

  await act(async () => {
    fireEvent.keyDown(field(), { key: "Enter" });
  });
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Send next" }));
  });
  expect(prompts()).toEqual(["first", "next, edited"]);
});

test("Enter while composing does not save", async () => {
  await send("first");
  await send("next");
  await act(async () => {
    fireEvent.click(editButtons()[0]);
  });
  fireEvent.change(field(), { target: { value: "draft" } });
  await act(async () => {
    fireEvent.keyDown(field(), { key: "Enter", isComposing: true });
  });
  expect(field().value).toBe("draft");
});

test("saving an empty row moves focus to the next row, then to the message box", async () => {
  await send("first");
  await send("alpha");
  await send("beta");
  await act(async () => {
    fireEvent.click(editButtons()[0]);
  });
  fireEvent.change(field(), { target: { value: "  " } });
  await act(async () => {
    fireEvent.keyDown(field(), { key: "Enter" });
  });
  expect(editButtons()).toHaveLength(1);
  expect(editButtons()[0]).toHaveFocus();

  await act(async () => {
    fireEvent.click(editButtons()[0]);
  });
  fireEvent.change(field(), { target: { value: "" } });
  await act(async () => {
    fireEvent.keyDown(field(), { key: "Enter" });
  });
  expect(list()).toBeNull();
  expect(box()).toHaveFocus();
});

test("one attachment is singular, two are plural", async () => {
  await send("first");
  act(() => {
    enqueue(KEY, { text: "one file", attachments: [file("att-fake-1")] });
    enqueue(KEY, { text: "two files", attachments: [file("att-fake-2"), file("att-fake-3")] });
  });
  const rows = within(list() as HTMLElement).getAllByRole("listitem");
  expect(within(rows[0]).getByText("+1 attachment")).toBeInTheDocument();
  expect(within(rows[1]).getByText("+2 attachments")).toBeInTheDocument();
});

test("emptying the last row focuses the message box, not a pending card's field", async () => {
  await send("first");
  await send("only");
  act(() => {
    store.dispatch(KEY, {
      kind: "permissionRequest",
      requestId: "req-fake-1",
      toolName: "Bash",
      input: { command: "echo fake" },
      canAllowAlways: false,
    });
  });
  await act(async () => {
    fireEvent.click(editButtons()[0]);
  });
  fireEvent.change(field(), { target: { value: "" } });
  await act(async () => {
    fireEvent.keyDown(field(), { key: "Enter" });
  });
  expect(list()).toBeNull();
  expect(box()).toHaveFocus();
});

test("Send next waits while the first row is in edit", async () => {
  await send("first");
  await send("next");
  await act(async () => {
    store.dispatch(KEY, { kind: "turnEnd", isError: true, durationMs: 1 });
  });
  const sendNext = () => screen.getByRole("button", { name: "Send next" });
  expect(sendNext()).toBeEnabled();
  await act(async () => {
    fireEvent.click(editButtons()[0]);
  });
  expect(sendNext()).toBeDisabled();
  await act(async () => {
    fireEvent.keyDown(field(), { key: "Escape" });
  });
  expect(sendNext()).toBeEnabled();
});
