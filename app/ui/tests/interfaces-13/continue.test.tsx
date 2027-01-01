import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import { ChatView } from "../../src/chat/ChatView";
import { clearQueue, enqueue, setPaused } from "../../src/chat/queue";
import { createChatStore } from "../../src/chat/sessionStore";
import { mocks, resetApi } from "../workspace/helpers";
import { install13 } from "./helpers";

type Send = (text: string) => void;

const h = vi.hoisted(() => ({ senders: new Map<string, (text: string) => void>() }));

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/chat/limitContinue", () => ({
  registerSender: (key: string, send: (text: string) => void) => {
    h.senders.set(key, send);
    return () => {
      if (h.senders.get(key) === send) h.senders.delete(key);
    };
  },
}));

await import("../../src/api");

const KEY = "s-fake-13";

const ready: AgentEvent = {
  kind: "ready",
  agentSessionId: "fake-agent-13",
  model: "fake-model",
  permissionMode: "default",
  cwd: "/fake/work",
  mcpServers: [],
  slashCommands: [],
};

let store: ReturnType<typeof createChatStore>;

const prompts = () => mocks.agentPrompt.mock.calls.map((c) => c[1] as string);

const queued = () => {
  const list = screen.queryByRole("list", { name: "Queued messages" });
  return list
    ? within(list)
        .getAllByRole("listitem")
        .map((r) => r.textContent ?? "")
    : [];
};

const sender = () =>
  waitFor(() => {
    const send = h.senders.get(KEY);
    expect(send, "ChatView registers its sender").toBeDefined();
    return send as Send;
  });

beforeEach(async () => {
  resetApi();
  install13();
  h.senders.clear();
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

test("a_paused_queue_does_not_hold_the_continue", async () => {
  act(() => {
    enqueue(KEY, { text: "fake held message", attachments: [] });
    setPaused(KEY, true);
  });
  const send = await sender();

  await act(async () => send("Continue."));
  expect(prompts()).toEqual(["Continue."]);
  expect(mocks.agentPrompt).toHaveBeenLastCalledWith(
    KEY,
    "Continue.",
    expect.objectContaining({ attachments: [] }),
  );

  await act(async () => send("fake second continue"));
  expect(prompts()).toEqual(["Continue."]);
  expect(queued().some((t) => t.includes("fake second continue"))).toBe(true);
});

test("a_paused_queue_does_not_hold_the_continue: a running turn enqueues", async () => {
  const box = screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;
  fireEvent.change(box, { target: { value: "fake first" } });
  await act(async () => {
    fireEvent.keyDown(box, { key: "Enter" });
  });
  expect(prompts()).toEqual(["fake first"]);
  const send = await sender();
  await act(async () => send("Continue."));
  expect(prompts()).toEqual(["fake first"]);
  expect(queued().some((t) => t.includes("Continue."))).toBe(true);

  await act(async () => {
    store.dispatch(KEY, { kind: "turnEnd", isError: false, durationMs: 1 });
  });
  expect(prompts()).toEqual(["fake first", "Continue."]);
});
