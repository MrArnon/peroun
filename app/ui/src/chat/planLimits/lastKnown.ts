// The last plan limits a connection's sessions reported, for its row in Connections.
import type { PlanLimit } from "../../agent-types";

type Known = { limits: PlanLimit[]; seenAt: number };

const MAX = 16;
const key = (connection: string) => `peroun.planLimits.${connection}`;
const slot = (l: PlanLimit) => `${l.window}:${l.label}`;
const numOrNull = (v: unknown) => v === null || typeof v === "number";
const strOrNull = (v: unknown) => v === null || typeof v === "string";

function valid(l: unknown): l is PlanLimit {
  const v = l as Record<string, unknown> | null;
  return (
    typeof v?.window === "string" &&
    typeof v.seenAt === "number" &&
    numOrNull(v.usedPercent) &&
    numOrNull(v.resetsAt) &&
    strOrNull(v.label) &&
    strOrNull(v.status)
  );
}

export function readLastKnown(connection: string): Known | null {
  try {
    const got = JSON.parse(localStorage.getItem(key(connection)) ?? "null");
    if (!Array.isArray(got?.limits) || typeof got.seenAt !== "number") return null;
    return { limits: got.limits.filter(valid).slice(-MAX), seenAt: got.seenAt };
  } catch {
    return null;
  }
}

/** Keeps, per window, the newer of the stored and the reported value; older reports change nothing. */
export function writeLastKnown(connection: string, limits: PlanLimit[]): void {
  try {
    const merged = new Map((readLastKnown(connection)?.limits ?? []).map((l) => [slot(l), l]));
    let changed = false;
    for (const l of limits) {
      const had = merged.get(slot(l));
      if (had && had.seenAt >= l.seenAt) continue;
      merged.set(slot(l), l);
      changed = true;
    }
    if (!changed) return;
    const kept = [...merged.values()].sort((a, b) => a.seenAt - b.seenAt).slice(-MAX);
    localStorage.setItem(key(connection), JSON.stringify({ limits: kept, seenAt: Date.now() }));
  } catch {
    // Display data only: a refused storage shows "Not reported yet".
  }
}
