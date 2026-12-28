import { expect, test } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import { type ChatState, initialChatState, reduce } from "../../src/chat/reducer";
import { createChatStore } from "../../src/chat/sessionStore";
import { stateFromEvent } from "../../src/workspace/store";

type Action = Parameters<typeof reduce>[1];

const run = (events: Record<string, unknown>[], from: ChatState = initialChatState()) =>
  events.reduce<ChatState>((s, e) => reduce(s, e as Action), from);

const notice = { kind: "notice", text: "Could not set the mode: fake refusal" };

test("returned_prompts_leave_the_session_ready", () => {
  const event = { kind: "promptsReturned", prompts: [{ text: "fake held" }] } as AgentEvent;
  expect(stateFromEvent(event)).toBe("ready");
});

test("a_failed_pending_mode_restores_the_earlier_mode", () => {
  const before = run([
    { kind: "modeRequested", mode: null },
    { kind: "settingsMode", mode: "acceptEdits" },
  ]);
  const queued = run([{ kind: "optionsQueued", mode: "plan" }], before);
  expect(queued.mode).toBe("plan");
  expect(queued.pendingOptions?.mode).toBe(true);

  const failed = run([notice, { kind: "optionsQueued" }], queued);
  expect(failed.mode).toBe("acceptEdits");
  expect(failed.modeFromSettings).toBe(true);
  expect(failed.pendingOptions?.mode).toBeUndefined();
});

test("a_failed_pending_mode_with_nothing_earlier_shows_no_mode", () => {
  const failed = run([{ kind: "optionsQueued", mode: "plan" }, notice, { kind: "optionsQueued" }]);
  expect(failed.mode).toBeNull();
  expect(failed.pendingOptions?.mode).toBeUndefined();
  const shown = run([{ kind: "settingsMode", mode: "acceptEdits" }], failed);
  expect(shown.mode).toBe("acceptEdits");
});

test("a_failed_pending_mode_with_the_real_mode_shows_it", () => {
  const failed = run([
    { kind: "optionsQueued", mode: "plan" },
    notice,
    { kind: "modeChanged", mode: "acceptEdits" },
  ]);
  expect(failed.mode).toBe("acceptEdits");
  expect(failed.pendingOptions?.mode).toBeUndefined();
});

test("a_second_pick_keeps_the_mode_from_before_the_first", () => {
  const failed = run([
    { kind: "settingsMode", mode: "acceptEdits" },
    { kind: "optionsQueued", mode: "plan" },
    { kind: "optionsQueued", mode: "bypassPermissions", model: "fake-model" },
    notice,
    { kind: "optionsQueued" },
  ]);
  expect(failed.mode).toBe("acceptEdits");
  expect(failed.pendingOptions).toEqual({ model: true });
});

test("hydrate_does_not_put_returned_texts_back_in_the_box", () => {
  const store = createChatStore();
  store.hydrate("k1", [
    { seq: 1, event: { kind: "userPrompt", text: "fake held", uuid: "uuid-fake-0001" } },
    {
      seq: 2,
      event: { kind: "promptsReturned", prompts: [{ uuid: "uuid-fake-0001", text: "fake held" }] },
    },
  ]);
  expect(store.get("k1").returnedTexts).toBeUndefined();
});

test("a_live_return_during_hydrate_still_reaches_the_box", () => {
  const store = createChatStore();
  store.dispatch(
    "k1",
    { kind: "promptsReturned", prompts: [{ uuid: "uuid-fake-0002", text: "fake live" }] },
    3,
  );
  store.hydrate("k1", [{ seq: 1, event: { kind: "userPrompt", text: "fake old" } }]);
  expect(store.get("k1").returnedTexts).toEqual(["fake live"]);
});
