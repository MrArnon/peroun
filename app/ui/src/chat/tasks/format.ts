import type { TaskInfo, TaskStatus } from "../../agent-types";

export { isActive } from "./active";

export function elapsed(ms: number): string {
  const s = Math.round(ms / 1000);
  if (s < 60) return `${s} s`;
  if (s < 3600) {
    const rest = s % 60;
    return rest ? `${Math.floor(s / 60)} min ${rest} s` : `${s / 60} min`;
  }
  const min = Math.floor((s % 3600) / 60);
  const h = `${Math.floor(s / 3600)} h`;
  return min ? `${h} ${min} min` : h;
}

export function tokens(n: number): string {
  if (n < 1000) return `${n} tokens`;
  if (n < 1_000_000) return `${(n / 1000).toFixed(1)}k tokens`;
  return `${(n / 1_000_000).toFixed(1)}M tokens`;
}

export const toolUses = (n: number): string => `${n} tool ${n === 1 ? "use" : "uses"}`;

const WORDS: Record<TaskStatus, string> = {
  pending: "Waiting",
  running: "Running",
  paused: "Paused",
  completed: "Finished",
  failed: "Failed",
  stopped: "Stopped",
  killed: "Stopped",
};

export const statusWord = (s: TaskStatus): string => WORDS[s];

export function kindLine(t: TaskInfo): string {
  if (t.kind === "shell") return "Shell command";
  if (t.kind === "subagent") return t.subagentType ? `Subagent: ${t.subagentType}` : "Subagent";
  return "Task";
}
