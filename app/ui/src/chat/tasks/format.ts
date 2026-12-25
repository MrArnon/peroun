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

const oneDecimal = (n: number): string => n.toFixed(1).replace(/\.0$/, "");

export function tokens(n: number): string {
  if (n < 1000) return `${n} tokens`;
  // 999_950 would round up to "1000.0k".
  if (n < 999_950) return `${oneDecimal(n / 1000)}k tokens`;
  return `${oneDecimal(n / 1_000_000)}M tokens`;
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
