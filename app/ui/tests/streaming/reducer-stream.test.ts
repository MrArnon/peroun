import { expect, test } from "vitest";
import { PREVIEW_CHARS, thinkingPreview } from "../../src/chat/preview";
import { type ChatState, initialChatState, reduce } from "../../src/chat/reducer";

type Action = Parameters<typeof reduce>[1];

function run(actions: Action[], from: ChatState = initialChatState()): ChatState {
  return actions.reduce<ChatState>((state, action) => reduce(state, action), from);
}

const assistants = (state: ChatState) => state.items.filter((item) => item.kind === "assistant");

test("later_block_delta_after_a_finished_block_streams", () => {
  const state = run([
    {
      kind: "assistantMessage",
      messageId: "m1",
      blocks: [{ type: "text", text: "A" }],
      nextIndex: 1,
    },
    { kind: "textDelta", messageId: "m1", text: "B", index: 1 },
  ]);
  expect(state.items).toHaveLength(1);
  expect(state.items[0]).toMatchObject({
    kind: "assistant",
    messageId: "m1",
    text: "A\n\nB",
    streaming: true,
    deltaIndex: 1,
  });

  const more = reduce(state, { kind: "textDelta", messageId: "m1", text: "C", index: 1 });
  expect(more.items[0]).toMatchObject({ text: "A\n\nBC", streaming: true });
});

test("late_delta_for_a_finished_block_is_ignored", () => {
  const done = run([
    {
      kind: "assistantMessage",
      messageId: "m1",
      blocks: [
        { type: "thinking", text: "plan" },
        { type: "text", text: "A" },
      ],
      nextIndex: 2,
    },
  ]);
  expect(done.items[0]).toMatchObject({
    text: "A",
    thinking: "plan",
    streaming: false,
    nextIndex: 2,
  });

  const stale = reduce(done, { kind: "textDelta", messageId: "m1", text: "x", index: 1 });
  expect(stale.items).toEqual(done.items);

  const unindexed = reduce(stale, { kind: "textDelta", messageId: "m1", text: "y" });
  expect(unindexed.items).toEqual(done.items);

  const staleThinking = reduce(unindexed, {
    kind: "textDelta",
    messageId: "m1",
    text: "z",
    index: 0,
    thinking: true,
  });
  expect(staleThinking.items).toEqual(done.items);
});

test("new_block_starts_a_new_paragraph", () => {
  const split = run([
    { kind: "textDelta", messageId: "m1", text: "A", index: 0 },
    { kind: "textDelta", messageId: "m1", text: "B", index: 2 },
  ]);
  expect(split.items[0]).toMatchObject({ text: "A\n\nB", streaming: true, deltaIndex: 2 });

  const joined = run([
    { kind: "textDelta", messageId: "m2", text: "A", index: 0 },
    { kind: "textDelta", messageId: "m2", text: "B", index: 0 },
  ]);
  expect(joined.items[0]).toMatchObject({ text: "AB", streaming: true, deltaIndex: 0 });
});

test("thinking_delta_goes_to_thinking", () => {
  const thought = run([
    { kind: "textDelta", messageId: "m1", text: "weighing", index: 0, thinking: true },
    { kind: "textDelta", messageId: "m1", text: " options", index: 0, thinking: true },
  ]);
  expect(thought.items).toHaveLength(1);
  expect(thought.items[0]).toMatchObject({
    kind: "assistant",
    messageId: "m1",
    thinking: "weighing options",
    text: "",
    streaming: true,
    deltaIndex: 0,
  });

  const answered = reduce(thought, { kind: "textDelta", messageId: "m1", text: "Yes", index: 1 });
  expect(answered.items[0]).toMatchObject({ thinking: "weighing options", text: "Yes" });
});

test("turn_end_ends_streaming", () => {
  const streaming = run([
    { kind: "userPrompt", text: "go" },
    { kind: "textDelta", messageId: "m1", text: "one", index: 0 },
    { kind: "textDelta", messageId: "m2", text: "two", index: 0, thinking: true },
  ]);
  expect(assistants(streaming)).toHaveLength(2);
  expect(assistants(streaming).every((item) => item.kind === "assistant" && item.streaming)).toBe(
    true,
  );

  const ended = reduce(streaming, { kind: "turnEnd", isError: false, durationMs: 9 });
  expect(assistants(ended)).toHaveLength(2);
  for (const item of assistants(ended)) expect(item).toMatchObject({ streaming: false });
  expect(assistants(ended)[0]).toMatchObject({ text: "one" });
  expect(assistants(ended)[1]).toMatchObject({ thinking: "two" });

  const closed = reduce(streaming, { kind: "closed", reason: "bye" });
  for (const item of assistants(closed)) expect(item).toMatchObject({ streaming: false });
});

test("thinking_preview_shapes_text", () => {
  expect(PREVIEW_CHARS).toBe(120);
  expect(thinkingPreview("a \n\n b")).toBe("a b");
  expect(thinkingPreview("  \tleading and trailing\r\n ")).toBe("leading and trailing");

  const long = Array.from({ length: 300 }, (_, i) => String.fromCharCode(97 + (i % 26))).join("");
  expect(thinkingPreview(long)).toBe(`…${long.slice(-120)}`);

  const exact = "x".repeat(120);
  expect(thinkingPreview(exact)).toBe(exact);
});
