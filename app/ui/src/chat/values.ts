import type { ModelOption } from "../agent-types";

export const DEFAULT_ROW = "default";

export const NOT_REPORTED = "not reported";

/** What runs: the agent's "default" row is named by the model it resolves to. */
export function modelName(models: ModelOption[], current: string | null): string | null {
  if (current === null) return null;
  const row = models.find((m) => m.value === current);
  if (!row) return current;
  if (row.value !== DEFAULT_ROW) return row.displayName;
  const resolved = row.resolvedModel;
  if (!resolved) return row.displayName;
  const same = models.find((m) => m.value !== DEFAULT_ROW && m.resolvedModel === resolved);
  return same?.displayName ?? resolved;
}

const EFFORT_NAMES: Record<string, string> = {
  low: "Low",
  medium: "Medium",
  high: "High",
  xhigh: "Extra high",
  max: "Max",
};

export function effortName(level: string): string {
  if (Object.hasOwn(EFFORT_NAMES, level)) return EFFORT_NAMES[level];
  return level.charAt(0).toUpperCase() + level.slice(1);
}
