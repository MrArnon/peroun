import type { AgentEvent, Block, SlashCommand, TaskInfo } from "../protocol.js";
import { planLimitEvents } from "./planLimits.js";
import { applyTaskFrame, MAX_TASKS } from "./tasks.js";

type HeldBlock = { type: string; key: string; block: Block | null };

export type MapState = {
  messageId?: string;
  mode?: string;
  /** Raw blocks delivered so far per message id; the agent sends one message per block. */
  held: Map<string, HeldBlock[]>;
  /** How many content blocks the stream has opened per message id. */
  started: Map<string, number>;
  /** The model of the latest init frame. */
  model?: string;
  /** Tokens the main loop's context holds, from the usage the agent sends with its messages. */
  usedTokens: number | null;
  /** The current model's context window, from the latest turn result. */
  windowTokens: number | null;
  /** The latest record per task id. */
  tasks: Map<string, TaskInfo>;
  /** Tool names by call id, newest last; a task frame names only its call. */
  toolNames: Map<string, string>;
};

export function createMapState(): MapState {
  return {
    held: new Map(),
    started: new Map(),
    usedTokens: null,
    windowTokens: null,
    tasks: new Map(),
    toolNames: new Map(),
  };
}

const num = (v: unknown): number => (typeof v === "number" && Number.isFinite(v) ? v : 0);

function contextUsage(state: MapState): AgentEvent[] {
  return state.usedTokens === null
    ? []
    : [{ kind: "contextUsage", usedTokens: state.usedTokens, windowTokens: state.windowTokens }];
}

/** The model changed, so its window is unknown until the next turn result. */
export function forgetWindow(state: MapState): AgentEvent[] {
  state.windowTokens = null;
  return contextUsage(state);
}

type Dict = Record<string, unknown>;

const BLOCKED_PREFIX = "UserPromptSubmit operation blocked by hook:";

const isDict = (v: unknown): v is Dict => typeof v === "object" && v !== null;
const str = (v: unknown): string | undefined => (typeof v === "string" ? v : undefined);
const list = (v: unknown): unknown[] => (Array.isArray(v) ? v : []);

function otherEvent(m: Dict): AgentEvent {
  const type = str(m.type) ?? "unknown";
  const subtype = str(m.subtype);
  return { kind: "other", type: subtype ? `${type}/${subtype}` : type };
}

function mapInit(m: Dict): AgentEvent {
  return {
    kind: "ready",
    agentSessionId: str(m.session_id) ?? "",
    model: str(m.model) ?? "",
    permissionMode: str(m.permissionMode) ?? "",
    cwd: str(m.cwd) ?? "",
    mcpServers: list(m.mcp_servers)
      .filter(isDict)
      .map((s) => ({ name: str(s.name) ?? "", status: str(s.status) ?? "" })),
    slashCommands: list(m.slash_commands).filter((c): c is string => typeof c === "string"),
  };
}

// An older agent can list a name twice; typing it runs the built-in row, so that one is kept.
export function commandList(v: unknown): SlashCommand[] {
  const rows = new Map<string, SlashCommand>();
  for (const c of list(v).filter(isDict)) {
    const name = str(c.name);
    if (!name || (rows.has(name) && c.builtin !== true)) continue;
    rows.set(name, {
      name,
      description: str(c.description) ?? "",
      argumentHint: str(c.argumentHint) ?? "",
    });
  }
  return [...rows.values()];
}

const MAX_HOOK_TEXT = 4000;

const MAX_HOOK_CONTEXT = 16000;

const clip = (v: string, max = MAX_HOOK_TEXT): string => v.trim().slice(0, max);

function mapHook(m: Dict): AgentEvent {
  const outcome = m.outcome === "error" || m.outcome === "cancelled" ? m.outcome : "success";
  const raw = (str(m.output) || str(m.stdout) || "").trim();
  const event: Extract<AgentEvent, { kind: "hook" }> = {
    kind: "hook",
    event: str(m.hook_event) ?? "",
    name: str(m.hook_name) ?? "",
    outcome,
  };
  if (typeof m.exit_code === "number") event.exitCode = m.exit_code;
  if (outcome !== "success") {
    const failure = clip(str(m.stderr)?.trim() || raw);
    if (failure) event.output = failure;
    return event;
  }
  let parsed: unknown;
  try {
    parsed = raw.startsWith("{") ? JSON.parse(raw) : undefined;
  } catch {
    parsed = undefined;
  }
  if (isDict(parsed)) {
    const message = str(parsed.systemMessage);
    const context = isDict(parsed.hookSpecificOutput)
      ? str(parsed.hookSpecificOutput.additionalContext)
      : undefined;
    if (message) event.message = clip(message);
    if (context) event.context = clip(context, MAX_HOOK_CONTEXT);
  } else if (raw) {
    event.output = clip(raw);
  }
  return event;
}

function mapSystem(m: Dict, state: MapState): AgentEvent[] {
  switch (m.subtype) {
    case "init": {
      const ready = mapInit(m);
      if (ready.kind !== "ready") return [ready];
      state.mode = ready.permissionMode;
      const changed = state.model !== undefined && state.model !== ready.model;
      state.model = ready.model;
      return changed ? [ready, ...forgetWindow(state)] : [ready];
    }
    case "compact_boundary": {
      const meta = isDict(m.compact_metadata) ? m.compact_metadata : {};
      if (typeof meta.post_tokens !== "number") return [otherEvent(m)];
      state.usedTokens = meta.post_tokens;
      return [otherEvent(m), ...contextUsage(state)];
    }
    case "informational": {
      const text = str(m.content);
      return text ? [{ kind: "notice", text }] : [otherEvent(m)];
    }
    case "hook_response":
      return [mapHook(m)];
    case "task_started":
    case "task_progress":
    case "task_updated":
    case "task_notification": {
      const task = applyTaskFrame(state.tasks, m, state.toolNames);
      return task ? [{ kind: "task", task }] : [otherEvent(m)];
    }
    case "commands_changed":
      return Array.isArray(m.commands)
        ? [{ kind: "commands", commands: commandList(m.commands) }]
        : [otherEvent(m)];
    case "local_command_output": {
      const text = str(m.content);
      return text ? [{ kind: "notice", text }] : [otherEvent(m)];
    }
    case "api_retry":
      return isDict(m.usage_limit) && !Array.isArray(m.usage_limit)
        ? planLimitEvents(m)
        : [otherEvent(m)];
    case "status": {
      const error = str(m.compact_error);
      if (error) return [{ kind: "notice", text: error }];
      const mode = str(m.permissionMode);
      if (mode && mode !== state.mode) {
        state.mode = mode;
        return [{ kind: "modeChanged", mode }];
      }
      return [otherEvent(m)];
    }
    default:
      return [otherEvent(m)];
  }
}

const isSubagent = (m: Dict): boolean =>
  typeof m.parent_tool_use_id === "string" && m.parent_tool_use_id !== "";

function mapStreamEvent(m: Dict, state: MapState): AgentEvent[] {
  // A subagent's stream would otherwise write into the main reply.
  if (isSubagent(m)) return [];
  const ev = m.event;
  if (!isDict(ev)) return [otherEvent(m)];
  if (ev.type === "message_start") {
    const id = isDict(ev.message) ? str(ev.message.id) : undefined;
    if (id) state.messageId = id;
    return [];
  }
  if (ev.type === "content_block_start") {
    const id = state.messageId;
    if (id !== undefined && typeof ev.index === "number") {
      state.started.set(id, Math.max(state.started.get(id) ?? 0, ev.index + 1));
    }
    return [];
  }
  if (ev.type !== "content_block_delta" || !isDict(ev.delta)) return [];
  const thinking = ev.delta.type === "thinking_delta";
  if (!thinking && ev.delta.type !== "text_delta") return [];
  const text = str(thinking ? ev.delta.thinking : ev.delta.text);
  if (text === undefined) return [otherEvent(m)];
  const event: Extract<AgentEvent, { kind: "textDelta" }> = {
    kind: "textDelta",
    messageId: state.messageId ?? "",
    text,
  };
  if (typeof ev.index === "number") event.index = ev.index;
  if (thinking) event.thinking = true;
  return [event];
}

function heldBlock(b: unknown): HeldBlock {
  if (!isDict(b)) return { type: "", key: "", block: null };
  const type = str(b.type) ?? "";
  if (type === "text") {
    const text = str(b.text) ?? "";
    return { type, key: text, block: { type: "text", text } };
  }
  if (type === "thinking") {
    const text = str(b.thinking) ?? "";
    return { type, key: text, block: { type: "thinking", text } };
  }
  if (type === "tool_use") {
    const id = str(b.id) ?? "";
    return {
      type,
      key: id,
      block: { type: "toolUse", id, name: str(b.name) ?? "", input: b.input },
    };
  }
  return { type, key: "", block: null };
}

// A repeat or an extension of what is held replaces it; anything else is the next block. A
// single block the stream has opened but not yet delivered is new even when it repeats an
// earlier block word for word.
function merge(held: HeldBlock[], incoming: HeldBlock[], started: number): HeldBlock[] {
  if (incoming.length === 1 && held.length < started) return [...held, ...incoming];
  const agree = held.every(
    (h, i) => i >= incoming.length || (h.type === incoming[i]?.type && h.key === incoming[i]?.key),
  );
  if (!agree) return [...held, ...incoming];
  return incoming.length > held.length ? incoming : held;
}

function keepToolName(names: Map<string, string>, id: string, name: string): void {
  names.delete(id);
  names.set(id, name);
  if (names.size > MAX_TASKS) names.delete(names.keys().next().value as string);
}

function mapAssistant(m: Dict, state: MapState): AgentEvent[] {
  const message = isDict(m.message) ? m.message : {};
  const messageId = str(message.id) ?? state.messageId ?? "";
  const incoming = list(message.content).map(heldBlock);
  const held = merge(state.held.get(messageId) ?? [], incoming, state.started.get(messageId) ?? 0);
  state.held.set(messageId, held);
  const blocks = held.flatMap((h) => (h.block ? [h.block] : []));
  for (const b of blocks)
    if (b.type === "toolUse" && b.id) keepToolName(state.toolNames, b.id, b.name);
  const events: AgentEvent[] = [
    { kind: "assistantMessage", messageId, blocks, nextIndex: held.length },
  ];
  // A subagent's context is its own; only the main loop fills the bar.
  if (!isSubagent(m) && isDict(message.usage)) {
    const u = message.usage;
    const used =
      num(u.input_tokens) +
      num(u.cache_creation_input_tokens) +
      num(u.cache_read_input_tokens) +
      num(u.output_tokens);
    if (used > 0) {
      state.usedTokens = used;
      events.push(...contextUsage(state));
    }
  }
  return events;
}

function resultText(content: unknown): string {
  if (typeof content === "string") return content;
  return list(content)
    .filter(isDict)
    .map((c) => str(c.text))
    .filter((t): t is string => t !== undefined)
    .join("\n");
}

function mapUser(m: Dict): AgentEvent[] {
  const message = isDict(m.message) ? m.message : {};
  const events: AgentEvent[] = [];
  for (const b of list(message.content)) {
    if (!isDict(b) || b.type !== "tool_result") continue;
    events.push({
      kind: "toolResult",
      toolUseId: str(b.tool_use_id) ?? "",
      text: resultText(b.content),
      isError: b.is_error === true,
    });
  }
  return events.length > 0 ? events : [otherEvent(m)];
}

function windowOf(modelUsage: unknown, model: string | undefined): number | null {
  if (!isDict(modelUsage)) return null;
  const size = (e: unknown) =>
    isDict(e) && num(e.contextWindow) > 0 ? num(e.contextWindow) : null;
  // The current model's own entry decides, even without a window: another entry's window
  // (a subagent's, a compaction model's) would be the wrong denominator.
  if (model !== undefined && model in modelUsage) return size(modelUsage[model]);
  let best: { tokens: number; window: number | null } | null = null;
  for (const e of Object.values(modelUsage)) {
    if (!isDict(e)) continue;
    const tokens =
      num(e.inputTokens) + num(e.cacheReadInputTokens) + num(e.cacheCreationInputTokens);
    if (!best || tokens > best.tokens) best = { tokens, window: size(e) };
  }
  return best?.window ?? null;
}

function mapResult(m: Dict, state: MapState): AgentEvent[] {
  const windowTokens = windowOf(m.modelUsage, state.model);
  if (windowTokens !== null) state.windowTokens = windowTokens;
  const usage = windowTokens === null ? [] : contextUsage(state);
  const errors = list(m.errors)
    .filter((e): e is string => typeof e === "string")
    .join("\n");
  const text = str(m.result) ?? (errors || undefined);
  const turnEnd: AgentEvent = {
    kind: "turnEnd",
    isError: m.is_error === true,
    durationMs: typeof m.duration_ms === "number" ? m.duration_ms : 0,
    ...(typeof m.total_cost_usd === "number" ? { costUsd: m.total_cost_usd } : {}),
    ...(text !== undefined ? { text } : {}),
  };
  if (m.num_turns === 0 && text?.startsWith(BLOCKED_PREFIX)) {
    return [
      { kind: "promptBlocked", reason: text.slice(BLOCKED_PREFIX.length).trim() },
      ...usage,
      turnEnd,
    ];
  }
  return [...usage, turnEnd];
}

export function mapMessage(m: unknown, state: MapState): AgentEvent[] {
  if (!isDict(m)) return [{ kind: "other", type: "unknown" }];
  switch (m.type) {
    case "system":
      return mapSystem(m, state);
    case "stream_event":
      return mapStreamEvent(m, state);
    case "assistant":
      return mapAssistant(m, state);
    case "user":
      return mapUser(m);
    case "rate_limit_event":
      return planLimitEvents(m);
    case "result":
      state.held.clear();
      state.started.clear();
      return mapResult(m, state);
    default:
      return [otherEvent(m)];
  }
}
