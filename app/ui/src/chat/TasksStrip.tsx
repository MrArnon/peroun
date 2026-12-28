import type { TaskInfo } from "../agent-types";
import { isActive } from "./tasks/active";

// The strip renders in TasksSlot; a separate component here cost initial-chunk bytes.

// Sessions whose strip is open; each keeps its state for the window's life.
// No prototype, so a key such as "constructor" does not read as open.
export const openStrips: Record<string, boolean> = Object.create(null);

/** The strip's text, such as "3 tasks running" or "1 task finished"; ambient tasks do not count. */
export function stripLabel(tasks: TaskInfo[]): string {
  const counted = tasks.filter((t) => !t.ambient);
  const active = counted.filter((t) => isActive(t.status)).length;
  const n = active || counted.length;
  return n ? `${n} task${n > 1 ? "s" : ""} ${active ? "running" : "finished"}` : "Tasks";
}
