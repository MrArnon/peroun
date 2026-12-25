import type { TaskStatus } from "../../agent-types";

// Apart from the format helpers, so the initial chunk does not carry them.
export const isActive = (s: TaskStatus): boolean =>
  s === "pending" || s === "running" || s === "paused";
