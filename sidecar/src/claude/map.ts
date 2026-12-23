import type { AgentEvent, Block, SlashCommand } from "../protocol.js";

export type MapState = { messageId?: string; mode?: string };

export function createMapState(): MapState {
  return {};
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
      if (ready.kind === "ready") state.mode = ready.permissionMode;
      return [ready];
    }
    case "informational": {
      const text = str(m.content);
      return text ? [{ kind: "notice", text }] : [otherEvent(m)];
    }
    case "hook_response":
      return [mapHook(m)];
    case "commands_changed":
      return Array.isArray(m.commands)
        ? [{ kind: "commands", commands: commandList(m.commands) }]
        : [otherEvent(m)];
    case "local_command_output": {
      const text = str(m.content);
      return text ? [{ kind: "notice", text }] : [otherEvent(m)];
    }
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

function mapStreamEvent(m: Dict, state: MapState): AgentEvent[] {
  const ev = m.event;
  if (!isDict(ev)) return [otherEvent(m)];
  if (ev.type === "message_start") {
    const id = isDict(ev.message) ? str(ev.message.id) : undefined;
    if (id) state.messageId = id;
    return [];
  }
  if (ev.type === "content_block_delta" && isDict(ev.delta) && ev.delta.type === "text_delta") {
    const text = str(ev.delta.text);
    return text === undefined
      ? [otherEvent(m)]
      : [{ kind: "textDelta", messageId: state.messageId ?? "", text }];
  }
  // Other stream events (block start/stop, thinking and input-json deltas, message deltas) carry
  // nothing the final assistant message does not.
  return [];
}

function mapAssistant(m: Dict, state: MapState): AgentEvent[] {
  const message = isDict(m.message) ? m.message : {};
  const blocks: Block[] = [];
  for (const b of list(message.content)) {
    if (!isDict(b)) continue;
    if (b.type === "text") blocks.push({ type: "text", text: str(b.text) ?? "" });
    else if (b.type === "thinking") blocks.push({ type: "thinking", text: str(b.thinking) ?? "" });
    else if (b.type === "tool_use")
      blocks.push({
        type: "toolUse",
        id: str(b.id) ?? "",
        name: str(b.name) ?? "",
        input: b.input,
      });
  }
  return [
    { kind: "assistantMessage", messageId: str(message.id) ?? state.messageId ?? "", blocks },
  ];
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

function mapResult(m: Dict): AgentEvent[] {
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
    return [{ kind: "promptBlocked", reason: text.slice(BLOCKED_PREFIX.length).trim() }, turnEnd];
  }
  return [turnEnd];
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
    case "result":
      return mapResult(m);
    default:
      return [otherEvent(m)];
  }
}
