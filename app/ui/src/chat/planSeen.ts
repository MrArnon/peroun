// The plan access and limits each session last reported, for the plan-limits line.
import type { AgentEvent, PlanLimit } from "../agent-types";

export type PlanState = {
  access: "plan" | "usage" | "unknown" | null;
  plan: string | null;
  limits: PlanLimit[];
};

const MAX_LIMITS = 16;
const EMPTY: PlanState = { access: null, plan: null, limits: [] };
const seen = new Map<string, PlanState>();
const told = new Map<string, Set<() => void>>();
const tell = (sessionKey: string) =>
  told.get(sessionKey)?.forEach((cb) => {
    cb();
  });

export function notePlan(sessionKey: string, event: AgentEvent): void {
  const was = planSeen(sessionKey);
  if (event.kind === "planAccess") {
    seen.set(sessionKey, { ...was, access: event.access, plan: event.plan });
  } else if (event.kind === "planLimits") {
    // A window is its kind and label; a new value replaces the one it had.
    const kept = was.limits.filter(
      (o) => !event.limits.some((l) => l.window === o.window && l.label === o.label),
    );
    seen.set(sessionKey, { ...was, limits: [...kept, ...event.limits].slice(-MAX_LIMITS) });
  } else return;
  tell(sessionKey);
}

export function planSeen(sessionKey: string): PlanState {
  return seen.get(sessionKey) ?? EMPTY;
}

export function onPlanSeen(sessionKey: string, cb: () => void): () => void {
  told.set(sessionKey, (told.get(sessionKey) ?? new Set()).add(cb));
  return () => told.get(sessionKey)?.delete(cb);
}

export function forgetPlan(sessionKey: string): void {
  seen.delete(sessionKey);
  tell(sessionKey);
}
