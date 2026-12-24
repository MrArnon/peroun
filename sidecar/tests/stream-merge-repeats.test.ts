import { expect, test } from "vitest";
import { createMapState, mapMessage } from "../src/claude/map.js";
import type { AgentEvent } from "../src/protocol.js";

type State = ReturnType<typeof createMapState>;

const map = (m: unknown, state: State): AgentEvent[] => mapMessage(m, state);

const stream = (event: unknown) => ({ type: "stream_event", parent_tool_use_id: null, event });
const blockStart = (index: number) => stream({ type: "content_block_start", index });
const assistant = (content: unknown[]) => ({
  type: "assistant",
  parent_tool_use_id: null,
  message: { id: "m1", content },
});
const text = (t: string) => ({ type: "text", text: t });
const tool = (id: string) => ({ type: "tool_use", id, name: "Read", input: {} });

const last = (events: AgentEvent[]) =>
  events.find((e) => e.kind === "assistantMessage") as Extract<
    AgentEvent,
    { kind: "assistantMessage" }
  >;

test("a_block_that_repeats_an_earlier_one_is_kept", () => {
  const state = createMapState();
  map(stream({ type: "message_start", message: { id: "m1" } }), state);
  const raw = [text("Checking."), tool("t1"), text("Checking."), tool("t2")];
  let out: AgentEvent[] = [];
  for (const [i, block] of raw.entries()) {
    map(blockStart(i), state);
    out = map(assistant([block]), state);
  }
  expect(last(out).nextIndex).toBe(4);
  expect(last(out).blocks.map((b) => (b.type === "toolUse" ? b.id : b.text))).toEqual([
    "Checking.",
    "t1",
    "Checking.",
    "t2",
  ]);
});

test("a_block_delivered_twice_still_merges", () => {
  const state = createMapState();
  map(stream({ type: "message_start", message: { id: "m1" } }), state);
  map(blockStart(0), state);
  map(assistant([text("Once.")]), state);
  const again = last(map(assistant([text("Once.")]), state));
  expect(again.nextIndex).toBe(1);
  expect(again.blocks).toEqual([{ type: "text", text: "Once." }]);
});
