import type { PlanEntry, SlashCommand } from "../protocol.js";
import { clean, cut } from "./limits.js";
import {
  MAX_CHUNK_CHARS,
  MAX_COMMAND_DESCRIPTION_CHARS,
  MAX_COMMAND_HINT_CHARS,
  MAX_COMMAND_NAME_CHARS,
  MAX_COMMANDS,
  MAX_LOCATIONS,
  MAX_MODE_ID_CHARS,
  MAX_NOTICE_CHARS,
  MAX_PATH_CHARS,
  MAX_PLAN_ENTRIES,
  MAX_PLAN_ENTRY_CHARS,
  MAX_RAW_INPUT_CHARS,
  MAX_RESULT_CHARS,
  MAX_TITLE_CHARS,
  MAX_TOOL_CONTENT_ITEMS,
  MAX_TOOL_ID_CHARS,
} from "./types.js";

export const isObject = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

const capped = (v: unknown, max: number): string | null =>
  typeof v === "string" ? clean(cut(v, max)) : null;

/** A chunk's text; `null` for content that is not text. */
export function decodeChunk(content: unknown): string | null {
  if (!isObject(content) || content.type !== "text" || typeof content.text !== "string")
    return null;
  return clean(cut(content.text, MAX_CHUNK_CHARS));
}

export function decodeToolId(v: unknown): string | null {
  const id = typeof v === "string" ? cut(v, MAX_TOOL_ID_CHARS) : "";
  return id === "" ? null : id;
}

export function decodeTitle(v: unknown): string | null {
  return capped(v, MAX_TITLE_CHARS);
}

const KINDS = new Set([
  "read",
  "edit",
  "delete",
  "move",
  "search",
  "execute",
  "think",
  "fetch",
  "switch_mode",
  "other",
]);

export function decodeKind(v: unknown): string {
  return typeof v === "string" && KINDS.has(v) ? v : "other";
}

const decodePath = (v: unknown): string | null => {
  const path = capped(v, MAX_PATH_CHARS);
  return path === "" ? null : path;
};

export type Diff = { path: string; oldText: string | null; newText: string };
export type ToolContent = { diffs: Diff[]; texts: string[] };

/** The first `MAX_TOOL_CONTENT_ITEMS` items: diffs, and text blocks of `content` items. */
export function decodeToolContent(v: unknown): ToolContent | null {
  if (!Array.isArray(v)) return null;
  const out: ToolContent = { diffs: [], texts: [] };
  for (const item of v.slice(0, MAX_TOOL_CONTENT_ITEMS)) {
    if (!isObject(item)) continue;
    if (item.type === "diff") {
      const path = decodePath(item.path);
      const old = item.oldText;
      if (path === null || typeof item.newText !== "string") continue;
      if (old !== undefined && old !== null && typeof old !== "string") continue;
      out.diffs.push({
        path,
        oldText: typeof old === "string" ? old : null,
        newText: item.newText,
      });
    } else if (item.type === "content") {
      const block = item.content;
      if (isObject(block) && block.type === "text" && typeof block.text === "string")
        out.texts.push(clean(cut(block.text, MAX_RESULT_CHARS)));
    }
  }
  return out;
}

/** The first valid path of the first `MAX_LOCATIONS` locations; `undefined` when not a list. */
export function decodeFirstLocation(v: unknown): string | null | undefined {
  if (!Array.isArray(v)) return undefined;
  for (const loc of v.slice(0, MAX_LOCATIONS)) {
    const path = isObject(loc) ? decodePath(loc.path) : null;
    if (path !== null) return path;
  }
  return null;
}

/** The raw input as JSON text when it is at most `MAX_RAW_INPUT_CHARS`; else `null`. */
export function decodeRawInput(v: unknown): string | null {
  if (v === undefined) return null;
  let text: string | undefined;
  try {
    text = JSON.stringify(v);
  } catch {
    return null;
  }
  if (typeof text !== "string") return null;
  return cut(text, MAX_RAW_INPUT_CHARS).length === text.length ? text : null;
}

export function resultText(texts: string[]): string {
  return cut(texts.join("\n\n"), MAX_RESULT_CHARS);
}

const STATUSES: ReadonlyMap<string, PlanEntry["status"]> = new Map([
  ["pending", "pending"],
  ["in_progress", "inProgress"],
  ["completed", "completed"],
]);
const PRIORITIES = new Set(["high", "medium", "low"]);

export function decodePlan(v: unknown): PlanEntry[] | null {
  if (!Array.isArray(v)) return null;
  const out: PlanEntry[] = [];
  for (const e of v) {
    if (out.length >= MAX_PLAN_ENTRIES) break;
    if (!isObject(e) || typeof e.content !== "string") continue;
    if (typeof e.priority !== "string" || !PRIORITIES.has(e.priority)) continue;
    const status = (typeof e.status === "string" && STATUSES.get(e.status)) || "pending";
    out.push({
      content: clean(cut(e.content, MAX_PLAN_ENTRY_CHARS)),
      priority: e.priority as PlanEntry["priority"],
      status,
    });
  }
  return out;
}

export function decodeCommands(v: unknown): SlashCommand[] | null {
  if (!Array.isArray(v)) return null;
  const out: SlashCommand[] = [];
  for (const c of v) {
    if (out.length >= MAX_COMMANDS) break;
    const name = isObject(c) ? capped(c.name, MAX_COMMAND_NAME_CHARS) : null;
    if (!isObject(c) || !name) continue;
    const input = isObject(c.input) ? c.input : {};
    out.push({
      name,
      description: capped(c.description, MAX_COMMAND_DESCRIPTION_CHARS) ?? "",
      argumentHint: capped(input.hint, MAX_COMMAND_HINT_CHARS) ?? "",
    });
  }
  return out;
}

const count = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v) && v >= 0;

export type Usage = { used: number; size: number | null; costUsd: number | undefined };

export function decodeUsage(u: Record<string, unknown>): Usage | null {
  if (!count(u.used)) return null;
  const cost = isObject(u.cost) ? u.cost : {};
  return {
    used: u.used,
    size: count(u.size) ? u.size : null,
    costUsd: cost.currency === "USD" && count(cost.amount) ? cost.amount : undefined,
  };
}

export function decodeNotice(u: Record<string, unknown>): string | null {
  const title = capped(u.title, MAX_NOTICE_CHARS);
  if (!title) return null;
  const description = capped(u.description, MAX_NOTICE_CHARS);
  return description ? cut(`${title}: ${description}`, MAX_NOTICE_CHARS) : title;
}

/** An id sent back to the agent: whole or left out, never cut or cleaned. */
export const exactId = (v: unknown, max: number): string | null => {
  if (typeof v !== "string" || v === "" || clean(v) !== v) return null;
  return cut(v, max) === v ? v : null;
};

export function decodeModeId(v: unknown): string | null {
  return exactId(v, MAX_MODE_ID_CHARS);
}
