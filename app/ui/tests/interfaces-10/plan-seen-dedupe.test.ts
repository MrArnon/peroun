import { afterEach, expect, test, vi } from "vitest";
import type { PlanLimit } from "../../src/agent-types";
import { forgetPlan, notePlan, onPlanSeen, planSeen } from "../../src/chat/planSeen";

const limit = (over: Partial<PlanLimit> = {}): PlanLimit => ({
  window: "fiveHour",
  label: null,
  usedPercent: 10,
  status: "allowed",
  resetsAt: null,
  seenAt: 1,
  ...over,
});

afterEach(() => {
  forgetPlan("fake-dedupe");
});

test("one_event_with_a_window_twice_keeps_the_last", () => {
  const week = limit({ window: "sevenDay" });
  const first = limit({ usedPercent: 20 });
  const last = limit({ usedPercent: 30, seenAt: 2 });
  notePlan("fake-dedupe", { kind: "planLimits", limits: [first, week, last] });
  expect(planSeen("fake-dedupe").limits).toEqual([week, last]);
});

test("listeners_come_and_go_per_session", () => {
  const a = vi.fn();
  const b = vi.fn();
  const offA = onPlanSeen("fake-dedupe", a);
  const offB = onPlanSeen("fake-dedupe", b);
  offA();
  notePlan("fake-dedupe", { kind: "planLimits", limits: [limit()] });
  expect(a).not.toHaveBeenCalled();
  expect(b).toHaveBeenCalledTimes(1);
  offB();
  offB();
  const c = vi.fn();
  const offC = onPlanSeen("fake-dedupe", c);
  notePlan("fake-dedupe", { kind: "planAccess", access: "usage", plan: null });
  expect(b).toHaveBeenCalledTimes(1);
  expect(c).toHaveBeenCalledTimes(1);
  offC();
});
