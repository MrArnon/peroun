import { expect, test, vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import { createChatStore } from "../../src/chat/sessionStore";

const delta = (text: string): AgentEvent => ({ kind: "textDelta", messageId: "m1", text });
const ask: AgentEvent = {
  kind: "permissionRequest",
  requestId: "r1",
  toolName: "Bash",
  input: {},
  canAllowAlways: false,
};

test("events_are_kept_per_session_and_duplicates_dropped", () => {
  const store = createChatStore();
  const seen = vi.fn();
  store.subscribe("a", seen);
  store.dispatch("a", delta("one"), 1);
  store.dispatch("a", delta("one"), 1);
  store.dispatch("b", { kind: "notice", text: "other" }, 2);
  expect(store.get("a").items).toEqual([
    { kind: "assistant", messageId: "m1", text: "one", thinking: "", streaming: true },
  ]);
  expect(store.get("b").items).toHaveLength(1);
  expect(seen).toHaveBeenCalledTimes(1);
  expect(store.get("a")).toBe(store.get("a"));
});

test("hydrate_rebuilds_prompts_pending_and_answered_requests", () => {
  const store = createChatStore();
  store.hydrate("a", [
    { seq: 1, event: { kind: "userPrompt", text: "hello" } },
    { seq: 2, event: ask },
    { seq: 3, event: { ...ask, requestId: "r2" } },
    {
      seq: 4,
      event: {
        kind: "responded",
        requestId: "r1",
        response: { kind: "permission", decision: "deny" },
      },
    },
  ]);
  const s = store.get("a");
  expect(s.running).toBe(true);
  expect(s.items[0]).toEqual({ kind: "user", text: "hello" });
  const requests = s.items.filter((i) => i.kind === "request");
  expect(requests.map((r) => (r.kind === "request" ? [r.status, r.summary] : null))).toEqual([
    ["answered", "Denied"],
    ["pending", null],
  ]);
});

test("events_seen_before_history_are_applied_after_it_once", () => {
  const store = createChatStore();
  store.dispatch("a", { kind: "notice", text: "old" }, 2);
  store.dispatch("a", { kind: "notice", text: "new" }, 3);
  store.hydrate("a", [
    { seq: 1, event: { kind: "userPrompt", text: "hi" } },
    { seq: 2, event: { kind: "notice", text: "old" } },
  ]);
  const texts = store.get("a").items.map((i) => ("text" in i ? i.text : ""));
  expect(texts).toEqual(["hi", "old", "new"]);
  store.dispatch("a", { kind: "notice", text: "new" }, 3);
  expect(store.get("a").items).toHaveLength(3);
});

test("host_state_marks_a_cut_history_running", () => {
  const store = createChatStore();
  store.hydrate("a", [{ seq: 9, event: ask }], "waiting");
  expect(store.get("a").running).toBe(true);
  store.hydrate(
    "b",
    [
      { seq: 1, event: { kind: "userPrompt", text: "x" } },
      { seq: 2, event: { kind: "turnEnd", isError: false, durationMs: 1 } },
    ],
    "running",
  );
  expect(store.get("b").running).toBe(false);
  store.settle("c", "running");
  expect(store.get("c").running).toBe(true);
});

test("closed_shows_the_reason_and_cancels_pending_requests", () => {
  const store = createChatStore();
  store.dispatch("a", ask, 1);
  store.dispatch("a", { kind: "closed", reason: "agent process exited" }, 2);
  store.dispatch("a", { kind: "closed", reason: "again" }, 3);
  const items = store.get("a").items;
  expect(items[0]).toMatchObject({ kind: "request", status: "cancelled" });
  expect(items.slice(1)).toEqual([
    { kind: "notice", text: "Session closed: agent process exited" },
  ]);
});

test("carry_starts_a_restarted_session_from_the_old_transcript", () => {
  const store = createChatStore();
  store.dispatch("old", { kind: "userPrompt", text: "before" });
  store.dispatch("old", { kind: "closed", reason: "gone" }, 1);
  store.dispatch("new", { kind: "notice", text: "early" }, 2);
  store.carry("old", "new", "Session restarted");
  const s = store.get("new");
  expect(s.closed).toBe(false);
  expect(s.running).toBe(false);
  expect(s.items.map((i) => ("text" in i ? i.text : i.kind))).toEqual([
    "before",
    "Session closed: gone",
    "early",
    "Session restarted",
  ]);
});
