import { expect, test } from "vitest";
import { createMapState, mapMessage } from "../src/claude/map.js";
import type { AgentEvent } from "../src/protocol.js";

type State = ReturnType<typeof createMapState>;

const map = (m: unknown, state: State): AgentEvent[] => mapMessage(m as never, state);

const assistant = (id: string, content: unknown[], parent: string | null = null) => ({
  type: "assistant",
  parent_tool_use_id: parent,
  message: { id, content },
});

const stream = (event: unknown, parent: string | null = null) => ({
  type: "stream_event",
  parent_tool_use_id: parent,
  event,
});

const start = (id: string) => ({ type: "message_start", message: { id } });

const delta = (index: number, d: unknown) => ({ type: "content_block_delta", index, delta: d });

const thinking = (text: string) => ({ type: "thinking", thinking: text, signature: "sig" });
const text = (t: string) => ({ type: "text", text: t });
const toolUse = (id: string) => ({ type: "tool_use", id, name: "Read", input: { path: "a.txt" } });

const result = {
  type: "result",
  subtype: "success",
  is_error: false,
  num_turns: 1,
  duration_ms: 5,
  result: "ok",
};

test("per_block_messages_merge_by_id", () => {
  const state = createMapState();
  expect(map(assistant("m1", [thinking("plan")]), state)).toEqual([
    {
      kind: "assistantMessage",
      messageId: "m1",
      blocks: [{ type: "thinking", text: "plan" }],
      nextIndex: 1,
    },
  ]);
  expect(map(assistant("m1", [text("Hello")]), state)).toEqual([
    {
      kind: "assistantMessage",
      messageId: "m1",
      blocks: [
        { type: "thinking", text: "plan" },
        { type: "text", text: "Hello" },
      ],
      nextIndex: 2,
    },
  ]);
});

test("four_block_reply_keeps_every_block_in_order", () => {
  const state = createMapState();
  const raw = [thinking("think"), text("A"), toolUse("t1"), text("B")];
  const out = raw.map((block) => map(assistant("m1", [block]), state));
  expect(out.map((events) => events.map((e) => e.kind))).toEqual([
    ["assistantMessage"],
    ["assistantMessage"],
    ["assistantMessage"],
    ["assistantMessage"],
  ]);
  expect(out.map((events) => (events[0] as { nextIndex?: number }).nextIndex)).toEqual([
    1, 2, 3, 4,
  ]);
  expect(out[3]).toEqual([
    {
      kind: "assistantMessage",
      messageId: "m1",
      blocks: [
        { type: "thinking", text: "think" },
        { type: "text", text: "A" },
        { type: "toolUse", id: "t1", name: "Read", input: { path: "a.txt" } },
        { type: "text", text: "B" },
      ],
      nextIndex: 4,
    },
  ]);
});

test("repeated_message_is_not_duplicated", () => {
  const state = createMapState();
  map(assistant("m1", [text("same")]), state);
  expect(map(assistant("m1", [text("same")]), state)).toEqual([
    {
      kind: "assistantMessage",
      messageId: "m1",
      blocks: [{ type: "text", text: "same" }],
      nextIndex: 1,
    },
  ]);

  const other = createMapState();
  map(assistant("m2", [thinking("why")]), other);
  expect(map(assistant("m2", [thinking("why"), text("because")]), other)).toEqual([
    {
      kind: "assistantMessage",
      messageId: "m2",
      blocks: [
        { type: "thinking", text: "why" },
        { type: "text", text: "because" },
      ],
      nextIndex: 2,
    },
  ]);
});

test("result_forgets_held_blocks", () => {
  const state = createMapState();
  map(assistant("m1", [text("old")]), state);
  const ended = map(result, state);
  expect(ended.map((e) => e.kind)).toContain("turnEnd");
  expect(map(assistant("m1", [text("new")]), state)).toEqual([
    {
      kind: "assistantMessage",
      messageId: "m1",
      blocks: [{ type: "text", text: "new" }],
      nextIndex: 1,
    },
  ]);
});

test("thinking_deltas_are_mapped", () => {
  const state = createMapState();
  expect(map(stream(start("m1")), state)).toEqual([]);

  expect(map(stream(delta(0, { type: "thinking_delta", thinking: "weighing" })), state)).toEqual([
    { kind: "textDelta", messageId: "m1", text: "weighing", index: 0, thinking: true },
  ]);

  const textEvents = map(stream(delta(1, { type: "text_delta", text: "Hi" })), state);
  expect(textEvents).toEqual([{ kind: "textDelta", messageId: "m1", text: "Hi", index: 1 }]);
  expect(textEvents[0]).not.toHaveProperty("thinking");

  expect(map(stream(delta(0, { type: "signature_delta", signature: "abc" })), state)).toEqual([]);
  expect(map(stream(delta(2, { type: "input_json_delta", partial_json: '{"pa' })), state)).toEqual(
    [],
  );
});

test("subagent_stream_events_stay_out_of_the_reply", () => {
  const state = createMapState();
  expect(map(stream(start("m1")), state)).toEqual([]);
  expect(map(stream(start("m9"), "tool-9"), state)).toEqual([]);
  expect(map(stream(delta(0, { type: "text_delta", text: "sub" }), "tool-9"), state)).toEqual([]);
  expect(
    map(stream(delta(0, { type: "thinking_delta", thinking: "sub thought" }), "tool-9"), state),
  ).toEqual([]);
  expect(map(stream(delta(0, { type: "text_delta", text: "main" })), state)).toEqual([
    { kind: "textDelta", messageId: "m1", text: "main", index: 0 },
  ]);
});
