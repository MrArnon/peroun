import { expect, test } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import { type ChatState, initialChatState, reduce } from "../../src/chat/reducer";

type Action = Parameters<typeof reduce>[1];

function run(actions: Action[], from: ChatState = initialChatState()): ChatState {
  return actions.reduce<ChatState>((state, action) => reduce(state, action), from);
}

function toolItems(state: ChatState) {
  return state.items.filter((item) => item.kind === "tool");
}

test("streaming_then_final_message", () => {
  const streaming = run([
    { kind: "textDelta", messageId: "m1", text: "Hel" },
    { kind: "textDelta", messageId: "m1", text: "lo" },
  ]);
  expect(streaming.items).toHaveLength(1);
  expect(streaming.items[0]).toMatchObject({
    kind: "assistant",
    messageId: "m1",
    text: "Hello",
    streaming: true,
  });

  const final = reduce(streaming, {
    kind: "assistantMessage",
    messageId: "m1",
    blocks: [
      { type: "thinking", text: "pondering" },
      { type: "text", text: "Hello there" },
      { type: "text", text: "Second paragraph" },
    ],
  });
  expect(final.items).toHaveLength(1);
  expect(final.items[0]).toMatchObject({
    kind: "assistant",
    messageId: "m1",
    text: "Hello there\n\nSecond paragraph",
    thinking: "pondering",
    streaming: false,
  });
});

test("tool_result_completes_card_by_id", () => {
  const state = run([
    {
      kind: "assistantMessage",
      messageId: "m1",
      blocks: [
        { type: "text", text: "Reading" },
        { type: "toolUse", id: "t1", name: "Read", input: { file_path: "/tmp/a.txt" } },
      ],
    },
  ]);
  expect(state.items.map((item) => item.kind)).toEqual(["assistant", "tool"]);
  expect(state.items[1]).toMatchObject({
    kind: "tool",
    toolUseId: "t1",
    name: "Read",
    input: { file_path: "/tmp/a.txt" },
    result: null,
  });

  const done = reduce(state, {
    kind: "toolResult",
    toolUseId: "t1",
    text: "file body",
    isError: false,
  });
  expect(done.items[1]).toMatchObject({
    kind: "tool",
    toolUseId: "t1",
    result: { text: "file body", isError: false },
  });
});

test("parallel_tool_calls_complete_independently", () => {
  const state = run([
    {
      kind: "assistantMessage",
      messageId: "m1",
      blocks: [
        { type: "toolUse", id: "a", name: "Read", input: { file_path: "/a" } },
        { type: "toolUse", id: "b", name: "Grep", input: { pattern: "x" } },
        { type: "toolUse", id: "c", name: "Bash", input: { command: "ls" } },
      ],
    },
    { kind: "toolResult", toolUseId: "b", text: "boom", isError: true },
  ]);
  const tools = toolItems(state);
  expect(tools.map((t) => t.kind === "tool" && t.toolUseId)).toEqual(["a", "b", "c"]);
  expect(tools[0]).toMatchObject({ result: null });
  expect(tools[1]).toMatchObject({ result: { text: "boom", isError: true } });
  expect(tools[2]).toMatchObject({ result: null });

  const after = reduce(state, { kind: "toolResult", toolUseId: "a", text: "ok", isError: false });
  const afterTools = toolItems(after);
  expect(afterTools[0]).toMatchObject({ result: { text: "ok", isError: false } });
  expect(afterTools[1]).toMatchObject({ result: { text: "boom", isError: true } });
  expect(afterTools[2]).toMatchObject({ result: null });
});

test("blocked_prompt_item", () => {
  const state = run([
    { kind: "userPrompt", text: "first question" },
    { kind: "userPrompt", text: "do the forbidden thing" },
    { kind: "promptBlocked", reason: "policy says no" },
  ]);
  const last = state.items[state.items.length - 1];
  expect(last).toEqual({
    kind: "blocked",
    reason: "policy says no",
    prompt: "do the forbidden thing",
  });
});

test("request_lifecycle", () => {
  const permission: AgentEvent = {
    kind: "permissionRequest",
    requestId: "r1",
    toolName: "Bash",
    input: { command: "ls" },
    canAllowAlways: true,
  };
  const plan: AgentEvent = { kind: "planRequest", requestId: "r2", plan: "step one" };

  const pending = run([permission, plan]);
  expect(pending.items).toHaveLength(2);
  expect(pending.items[0]).toEqual({
    kind: "request",
    requestId: "r1",
    event: permission,
    status: "pending",
    summary: null,
  });
  expect(pending.items[1]).toMatchObject({ kind: "request", requestId: "r2", status: "pending" });

  const answered = reduce(pending, { kind: "answered", requestId: "r1", summary: "Allowed once" });
  expect(answered.items[0]).toMatchObject({
    kind: "request",
    requestId: "r1",
    status: "answered",
    summary: "Allowed once",
  });
  expect(answered.items[1]).toMatchObject({ requestId: "r2", status: "pending" });

  const cancelled = reduce(answered, { kind: "requestCancelled", requestId: "r2" });
  expect(cancelled.items[1]).toMatchObject({ requestId: "r2", status: "cancelled" });
  expect(cancelled.items[0]).toMatchObject({ requestId: "r1", status: "answered" });
});

test("turn_end_clears_running", () => {
  const running = reduce(initialChatState(), { kind: "userPrompt", text: "go" });
  expect(running.running).toBe(true);
  expect(running.items[0]).toMatchObject({ kind: "user", text: "go" });

  const ended = reduce(running, { kind: "turnEnd", isError: false, durationMs: 12 });
  expect(ended.running).toBe(false);
  expect(ended.closed).toBe(false);

  const again = reduce(ended, { kind: "userPrompt", text: "more" });
  expect(again.running).toBe(true);
  const closed = reduce(again, { kind: "closed", reason: "bye" });
  expect(closed.running).toBe(false);
  expect(closed.closed).toBe(true);

  const ready = reduce(initialChatState(), {
    kind: "ready",
    agentSessionId: "s",
    model: "m",
    permissionMode: "plan",
    cwd: "/tmp/x",
    mcpServers: [],
    slashCommands: ["compact", "clear"],
  });
  expect(ready.mode).toBe("plan");
  expect(ready.slashCommands).toEqual(["compact", "clear"]);
  expect(reduce(ready, { kind: "modeChanged", mode: "acceptEdits" }).mode).toBe("acceptEdits");
});
