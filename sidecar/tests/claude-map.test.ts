import { expect, test } from "vitest";
import { createMapState, mapMessage } from "../src/claude/map.js";
import type { AgentEvent } from "../src/protocol.js";

const map = (m: unknown, state = createMapState()): AgentEvent[] => mapMessage(m as never, state);

test("init_maps_to_ready", () => {
  const events = map({
    type: "system",
    subtype: "init",
    session_id: "sess-1",
    model: "model-x",
    cwd: "/tmp/work",
    permissionMode: "default",
    mcp_servers: [{ name: "docs", status: "connected" }],
    slash_commands: ["compact", "review"],
  });
  expect(events).toEqual([
    {
      kind: "ready",
      agentSessionId: "sess-1",
      model: "model-x",
      permissionMode: "default",
      cwd: "/tmp/work",
      mcpServers: [{ name: "docs", status: "connected" }],
      slashCommands: ["compact", "review"],
    },
  ]);
});

test("text_deltas_and_assistant_blocks", () => {
  const state = createMapState();
  expect(
    map(
      { type: "stream_event", event: { type: "message_start", message: { id: "msg-1" } } },
      state,
    ),
  ).toEqual([]);
  expect(
    map(
      {
        type: "stream_event",
        event: {
          type: "content_block_delta",
          index: 0,
          delta: { type: "text_delta", text: "Hel" },
        },
      },
      state,
    ),
  ).toEqual([{ kind: "textDelta", messageId: "msg-1", text: "Hel", index: 0 }]);

  const events = map(
    {
      type: "assistant",
      message: {
        id: "msg-1",
        content: [
          { type: "thinking", thinking: "pondering" },
          { type: "text", text: "Hello" },
          { type: "tool_use", id: "tu-1", name: "Read", input: { path: "a.txt" } },
        ],
      },
    },
    state,
  );
  expect(events).toEqual([
    {
      kind: "assistantMessage",
      messageId: "msg-1",
      blocks: [
        { type: "thinking", text: "pondering" },
        { type: "text", text: "Hello" },
        { type: "toolUse", id: "tu-1", name: "Read", input: { path: "a.txt" } },
      ],
      nextIndex: 3,
    },
  ]);
});

test("tool_results_map_per_block", () => {
  const events = map({
    type: "user",
    message: {
      content: [
        { type: "tool_result", tool_use_id: "tu-1", content: "plain output" },
        {
          type: "tool_result",
          tool_use_id: "tu-2",
          content: [
            { type: "text", text: "line one" },
            { type: "text", text: "line two" },
          ],
          is_error: true,
        },
      ],
    },
  });
  expect(events).toEqual([
    { kind: "toolResult", toolUseId: "tu-1", text: "plain output", isError: false },
    { kind: "toolResult", toolUseId: "tu-2", text: "line one\nline two", isError: true },
  ]);
});

test("blocked_prompt_maps_to_prompt_blocked", () => {
  const events = map({
    type: "result",
    subtype: "success",
    is_error: false,
    num_turns: 0,
    duration_ms: 5,
    result: "UserPromptSubmit operation blocked by hook:  no secrets allowed \n",
  });
  expect(events).toHaveLength(2);
  expect(events[0]).toEqual({ kind: "promptBlocked", reason: "no secrets allowed" });
  expect(events[1]?.kind).toBe("turnEnd");

  const normal = map({
    type: "result",
    subtype: "success",
    is_error: false,
    num_turns: 2,
    duration_ms: 1200,
    total_cost_usd: 0.25,
    result: "done",
  });
  expect(normal).toEqual([
    { kind: "turnEnd", isError: false, durationMs: 1200, costUsd: 0.25, text: "done" },
  ]);

  const noCost = map({
    type: "result",
    subtype: "error_during_execution",
    is_error: true,
    num_turns: 1,
    duration_ms: 7,
  });
  expect(noCost).toHaveLength(1);
  expect(noCost[0]).toMatchObject({ kind: "turnEnd", isError: true, durationMs: 7 });
  expect(noCost[0]).not.toHaveProperty("costUsd");
});

test("unknown_message_maps_to_other", () => {
  expect(map({ type: "system", subtype: "compact_boundary" })).toEqual([
    { kind: "other", type: "system/compact_boundary" },
  ]);
  expect(map({ type: "tool_progress", tool_use_id: "tu-1" })).toEqual([
    { kind: "other", type: "tool_progress" },
  ]);
});
