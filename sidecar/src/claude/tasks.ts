import { cleanLine } from "../clean.js";
import type { TaskInfo, TaskStatus } from "../protocol.js";

export const MAX_TASKS = 200;

const MAX_TASK_ID = 200;
const MAX_DESCRIPTION = 200;
const MAX_SUMMARY = 2000;
const MAX_NAME = 100;

const STATUSES: readonly TaskStatus[] = [
  "pending",
  "running",
  "paused",
  "completed",
  "failed",
  "stopped",
  "killed",
];

type Dict = Record<string, unknown>;

const isDict = (v: unknown): v is Dict => typeof v === "object" && v !== null;
const str = (v: unknown): string | undefined => (typeof v === "string" ? v : undefined);
const count = (v: unknown): number | undefined =>
  typeof v === "number" && Number.isFinite(v) ? v : undefined;
const status = (v: unknown): TaskStatus | undefined => STATUSES.find((s) => s === v);
const FRAMES = new Set(["task_started", "task_progress", "task_updated", "task_notification"]);

export function isTaskId(v: unknown): v is string {
  return (
    typeof v === "string" &&
    v.length > 0 &&
    v.length <= MAX_TASK_ID &&
    !Array.from(v).some((ch) => {
      const c = ch.codePointAt(0) ?? 0;
      return c < 0x20 || (c >= 0x7f && c <= 0x9f);
    })
  );
}

function blank(taskId: string): TaskInfo {
  return {
    taskId,
    status: "running",
    description: "",
    kind: "other",
    subagentType: null,
    toolUseId: null,
    backgrounded: false,
    lastToolName: null,
    summary: null,
    tokens: null,
    toolUses: null,
    durationMs: null,
    typeWord: null,
    workflowName: null,
    ambient: false,
    parentTaskId: null,
  };
}

function applyUsage(task: TaskInfo, usage: unknown): boolean {
  if (!isDict(usage)) return false;
  task.tokens = count(usage.total_tokens) ?? task.tokens;
  task.toolUses = count(usage.tool_uses) ?? task.toolUses;
  task.durationMs = count(usage.duration_ms) ?? task.durationMs;
  return true;
}

function setSummary(task: TaskInfo, v: unknown): void {
  const text = str(v);
  if (text !== undefined) task.summary = cleanLine(text, MAX_SUMMARY);
}

function applyStarted(task: TaskInfo, frame: Dict): void {
  task.status = "running";
  task.description = cleanLine(str(frame.description) ?? "", MAX_DESCRIPTION);
  const subagentType = str(frame.subagent_type);
  task.subagentType = subagentType === undefined ? null : cleanLine(subagentType, MAX_NAME);
  task.kind =
    frame.task_type === "local_agent" || subagentType !== undefined
      ? "subagent"
      : frame.task_type === "local_bash"
        ? "shell"
        : "other";
  task.backgrounded = frame.is_backgrounded === true;
}

function applyUpdated(task: TaskInfo, patch: unknown): void {
  if (!isDict(patch)) return;
  task.status = status(patch.status) ?? task.status;
  const description = str(patch.description);
  if (description !== undefined) task.description = cleanLine(description, MAX_DESCRIPTION);
  if (typeof patch.is_backgrounded === "boolean") task.backgrounded = patch.is_backgrounded;
  setSummary(task, patch.summary);
  if (task.summary === null) setSummary(task, patch.error);
}

function applyProgress(task: TaskInfo, frame: Dict): void {
  const tool = str(frame.last_tool_name);
  if (tool !== undefined) task.lastToolName = cleanLine(tool, MAX_NAME);
  setSummary(task, frame.summary);
  applyUsage(task, frame.usage);
}

function applyNotification(task: TaskInfo, frame: Dict): void {
  task.status = status(frame.status) ?? task.status;
  setSummary(task, frame.summary);
  if (!applyUsage(task, frame.usage)) task.durationMs = count(frame.duration_ms) ?? task.durationMs;
}

function makeRoom(tasks: Map<string, TaskInfo>): void {
  if (tasks.size < MAX_TASKS) return;
  let victim: string | undefined;
  for (const [id, task] of tasks) {
    if (task.status !== "running" && task.status !== "pending" && task.status !== "paused") {
      victim = id;
      break;
    }
  }
  tasks.delete(victim ?? (tasks.keys().next().value as string));
}

/** Merges one task frame into `tasks` and answers a copy of the merged record. */
export function applyTaskFrame(tasks: Map<string, TaskInfo>, frame: Dict): TaskInfo | null {
  // Ids go back to the agent as they came, so one that cannot round-trip is never shown.
  const taskId = frame.task_id;
  if (!isTaskId(taskId) || !FRAMES.has(str(frame.subtype) ?? "")) return null;
  let task = tasks.get(taskId);
  if (!task) {
    makeRoom(tasks);
    task = blank(taskId);
    tasks.set(taskId, task);
  }
  const toolUseId = frame.tool_use_id;
  if (isTaskId(toolUseId) && (frame.subtype === "task_started" || task.toolUseId === null)) {
    task.toolUseId = toolUseId;
  }
  switch (frame.subtype) {
    case "task_started":
      applyStarted(task, frame);
      break;
    case "task_progress":
      applyProgress(task, frame);
      break;
    case "task_updated":
      applyUpdated(task, frame.patch);
      break;
    case "task_notification":
      applyNotification(task, frame);
      break;
  }
  return { ...task };
}
