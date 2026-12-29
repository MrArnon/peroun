// The last plan limits a connection's sessions reported, for its row in Connections.
import type { PlanLimit } from "../../agent-types";

const MAX = 16;
const key = (connection: string) => `peroun.planLimits.${connection}`;

export function readLastKnown(connection: string): { limits: PlanLimit[]; seenAt: number } | null {
  try {
    const got = JSON.parse(localStorage.getItem(key(connection)) ?? "null");
    if (!Array.isArray(got?.limits) || typeof got.seenAt !== "number") return null;
    return { limits: got.limits.slice(-MAX), seenAt: got.seenAt };
  } catch {
    return null;
  }
}

export function writeLastKnown(connection: string, limits: PlanLimit[]): void {
  try {
    localStorage.setItem(
      key(connection),
      JSON.stringify({ limits: limits.slice(-MAX), seenAt: Date.now() }),
    );
  } catch {
    // Display data only: a refused storage shows "Not reported yet".
  }
}
