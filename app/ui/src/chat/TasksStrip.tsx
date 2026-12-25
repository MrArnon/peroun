import type { TaskInfo } from "../agent-types";
import { isActive } from "./tasks/active";

// The strip renders in TasksSlot; a separate component here cost initial-chunk bytes.

// Sessions whose strip is open; each keeps its state for the window's life.
// No prototype, so a key such as "constructor" does not read as open.
export const openStrips: Record<string, boolean> = Object.create(null);

/** The strip's text, such as "3 tasks running" or "1 task finished". */
export function stripLabel(tasks: TaskInfo[]): string {
  const active = tasks.filter((t) => isActive(t.status)).length;
  const n = active || tasks.length;
  return `${n} task${n > 1 ? "s" : ""} ${active ? "running" : "finished"}`;
}
