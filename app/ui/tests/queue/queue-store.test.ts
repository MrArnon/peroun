import { afterEach, expect, test } from "vitest";
import type { Attachment } from "../../src/agent-types";
import {
  clearQueue,
  enqueue,
  MAX_QUEUED,
  moveQueue,
  queueOf,
  removeQueued,
  setPaused,
  takeNext,
  updateQueued,
} from "../../src/chat/queue";
import { type ChatState, initialChatState, reduce } from "../../src/chat/reducer";

type Action = Parameters<typeof reduce>[1];

const KEYS = ["full-1", "take-1", "s-1", "s-2"];

const msg = (text: string, attachments: Attachment[] = []) => ({ text, attachments });

function run(actions: Action[], from: ChatState = initialChatState()): ChatState {
  return actions.reduce<ChatState>((state, action) => reduce(state, action), from);
}

afterEach(() => {
  for (const key of KEYS) {
    clearQueue(key);
    setPaused(key, false);
  }
});

test("enqueue_until_full", () => {
  expect(MAX_QUEUED).toBe(10);
  for (let i = 0; i < 10; i++) {
    expect(enqueue("full-1", msg(`fake message ${i}`))).toBe(true);
  }
  expect(enqueue("full-1", msg("one too many"))).toBe(false);
  expect(queueOf("full-1").items).toHaveLength(10);
  expect(queueOf("full-1").items.map((q) => q.message.text)).not.toContain("one too many");
});

test("take_edit_remove", () => {
  enqueue("take-1", msg("first"));
  enqueue("take-1", msg("second"));
  enqueue("take-1", msg("third"));

  const taken = takeNext("take-1");
  expect(taken?.message.text).toBe("first");
  expect(queueOf("take-1").items.map((q) => q.message.text)).toEqual(["second", "third"]);

  const second = queueOf("take-1").items[0];
  updateQueued("take-1", second.id, "second, edited");
  expect(queueOf("take-1").items.map((q) => q.message.text)).toEqual(["second, edited", "third"]);
  expect(queueOf("take-1").items[0].id).toBe(second.id);

  const third = queueOf("take-1").items[1];
  const removed = removeQueued("take-1", third.id);
  expect(removed?.id).toBe(third.id);
  expect(removed?.message.text).toBe("third");
  expect(queueOf("take-1").items.map((q) => q.message.text)).toEqual(["second, edited"]);
  expect(removeQueued("take-1", "no-such-id")).toBeNull();

  expect(takeNext("take-1")?.message.text).toBe("second, edited");
  expect(takeNext("take-1")).toBeNull();
});

test("move_pauses", () => {
  enqueue("s-1", msg("carried one"));
  enqueue("s-1", msg("carried two"));
  moveQueue("s-1", "s-2");

  const moved = queueOf("s-2");
  expect(moved.items.map((q) => q.message.text)).toEqual(["carried one", "carried two"]);
  expect(moved.paused).toBe(true);
  expect(queueOf("s-1").items).toEqual([]);
});

test("last_turn_in_state", () => {
  const prompt: Action = { kind: "userPrompt", text: "fake prompt" };
  expect(initialChatState().lastTurn).toBeUndefined();

  const ok = run([prompt, { kind: "turnEnd", isError: false, durationMs: 1 }]);
  expect(ok.lastTurn).toBe("ok");

  const failed = run([prompt, { kind: "turnEnd", isError: true, durationMs: 1 }]);
  expect(failed.lastTurn).toBe("error");

  const refused = run([prompt, { kind: "promptFailed" }]);
  expect(refused.lastTurn).toBe("error");

  expect(reduce(failed, prompt).lastTurn).toBeUndefined();
  expect(reduce(ok, prompt).lastTurn).toBeUndefined();
});
