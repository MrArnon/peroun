import { expect, test } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import { type Attention, nextAttention } from "../../src/workspace/attention";

const permission: AgentEvent = {
  kind: "permissionRequest",
  requestId: "r1",
  toolName: "Bash",
  input: { command: "ls" },
  canAllowAlways: false,
};
const plan: AgentEvent = { kind: "planRequest", requestId: "r2", plan: "step one" };
const question: AgentEvent = { kind: "questionRequest", requestId: "r3", questions: [] };
const cancelled: AgentEvent = { kind: "requestCancelled", requestId: "r1" };
const answered = {
  kind: "answered",
  requestId: "r1",
  summary: "Allowed once",
} as unknown as AgentEvent;
const okEnd: AgentEvent = { kind: "turnEnd", isError: false, durationMs: 5 };
const badEnd: AgentEvent = { kind: "turnEnd", isError: true, durationMs: 5 };
const errorEvent = { kind: "error", message: "boom" } as unknown as AgentEvent;
const closedEvent: AgentEvent = { kind: "closed", reason: "agent process exited" };

test("request_sets_needs_you", () => {
  for (const event of [permission, plan, question]) {
    expect(nextAttention(null, event, false, 1)).toBe("needsYou");
    expect(nextAttention(null, event, true, 1)).toBe("needsYou");
  }
  expect(nextAttention("finished", permission, false, 1)).toBe("needsYou");
});

test("cancel_restores_previous", () => {
  expect(nextAttention(null, cancelled, false, 0)).toBeNull();
  expect(nextAttention(null, answered, false, 0)).toBeNull();
  expect(nextAttention(null, cancelled, true, 0)).toBeNull();
});

test("turn_end_unseen_is_finished", () => {
  expect(nextAttention(null, okEnd, false, 0)).toBe("finished");
});

test("turn_end_shown_is_none", () => {
  expect(nextAttention(null, okEnd, true, 0)).toBeNull();
});

test("error_unseen_is_failed", () => {
  for (const event of [badEnd, errorEvent, closedEvent]) {
    expect(nextAttention(null, event, false, 0)).toBe("failed");
  }
});

test("needs_you_wins_while_pending", () => {
  expect(nextAttention("needsYou", okEnd, false, 1)).toBe("needsYou");
  expect(nextAttention("needsYou", badEnd, false, 2)).toBe("needsYou");
  expect(nextAttention("needsYou", cancelled, false, 1)).toBe("needsYou");
  expect(nextAttention("needsYou", answered, false, 1)).toBe("needsYou");
});

test("showing_clears_finished_and_failed", () => {
  const states: Attention[] = ["finished", "failed"];
  for (const prev of states) {
    expect(nextAttention(prev, okEnd, true, 0)).toBeNull();
  }
});
