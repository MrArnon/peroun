import { expect, test } from "vitest";
import { createMapper } from "../src/acp/map.js";
import type { AgentEvent } from "../src/protocol.js";

const PROTOTYPE_KEYS = ["toString", "constructor", "hasOwnProperty", "__proto__", "valueOf"];

const mapped = (updates: unknown[]): AgentEvent[] => {
  const out: AgentEvent[] = [];
  const mapper = createMapper((e) => out.push(JSON.parse(JSON.stringify(e))));
  mapper.startPeriod(false);
  for (const u of updates) mapper.update(u);
  mapper.endPeriod();
  return out;
};

test("plan_statuses_outside_the_spec_become_pending", () => {
  const entries = [...PROTOTYPE_KEYS, "in_progress", "done", ""].map((status, i) => ({
    content: `fake step ${i}`,
    priority: "high",
    status,
  }));
  entries.push({ content: "fake no status", priority: "low" } as never);
  const [plan] = mapped([JSON.parse(JSON.stringify({ sessionUpdate: "plan", entries }))]);
  expect(plan?.kind).toBe("plan");
  const statuses = (plan as Extract<AgentEvent, { kind: "plan" }>).entries.map((e) => e.status);
  expect(statuses).toEqual([
    ...PROTOTYPE_KEYS.map(() => "pending"),
    "inProgress",
    "pending",
    "pending",
    "pending",
  ]);
});

test("tool_kinds_named_like_prototype_keys_get_the_plain_name", () => {
  const updates = PROTOTYPE_KEYS.map((kind, i) => ({
    sessionUpdate: "tool_call",
    toolCallId: `fake-${i}`,
    title: "fake",
    kind,
  }));
  const names = mapped(updates)
    .filter((e) => e.kind === "assistantMessage")
    .map((e) => (e.blocks[0] as { name: string }).name);
  expect(names).toEqual(PROTOTYPE_KEYS.map(() => "Tool"));
});
