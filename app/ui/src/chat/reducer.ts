import type {
  AgentEvent,
  AgentMode,
  AgentResponse,
  AuthMethod,
  ConfigOption,
  Feature,
  ModelOption,
  PlanEntry,
  SentImage,
  SlashCommand,
  TaskInfo,
} from "../agent-types";
import { isActive } from "./tasks/active";

const MAX_HOOK_ENTRIES = 50;

export type HookEntry = Omit<Extract<AgentEvent, { kind: "hook" }>, "kind">;

type RequestEvent = Extract<
  AgentEvent,
  { kind: "permissionRequest" | "questionRequest" | "planRequest" }
>;

type UserExtras = {
  uuid?: string;
  images?: (SentImage & { previewDataUrl?: string })[];
  files?: { kind: "file" | "folder"; name: string }[];
};

export type ChatItem =
  | ({ kind: "user"; text: string } & UserExtras)
  | {
      kind: "assistant";
      messageId: string;
      text: string;
      thinking: string;
      streaming: boolean;
      /** How many raw blocks the agent has delivered for this message. */
      nextIndex?: number;
      /** The stream block the latest delta belonged to. */
      deltaIndex?: number;
      /** The latest delta was thinking, so thinking is what streams now. */
      deltaThinking?: boolean;
    }
  | {
      kind: "tool";
      toolUseId: string;
      name: string;
      input: unknown;
      result: { text: string; isError: boolean } | null;
    }
  | {
      kind: "request";
      requestId: string;
      event: RequestEvent;
      status: "pending" | "answered" | "cancelled";
      summary: string | null;
    }
  | { kind: "blocked"; reason: string; prompt: string | null }
  | { kind: "notice"; text: string; output?: string }
  | { kind: "hooks"; entries: HookEntry[]; more: number }
  | { kind: "plan"; entries: PlanEntry[] }
  /** `n` differs from any earlier sign-in item's, so a repeated request shows as a new card. */
  | { kind: "signIn"; methods: AuthMethod[]; n: number; account?: string };

export type ChatState = {
  items: ChatItem[];
  running: boolean;
  closed: boolean;
  mode: string | null;
  /** The session started without a requested mode, so its mode came from the user's settings. */
  modeFromSettings?: boolean;
  /** Why the agent did not start in the requested mode. */
  modeNote?: string;
  /** Counts the agent's mode refusals, so one that repeats the last note still shows as new. */
  modeRefusals?: number;
  /** Counts sign-in requests, so a repeated one gets a new card. */
  signIns?: number;
  /** The mode the session was started with; null when the user's settings decide. */
  requestedMode?: string | null;
  slashCommands: string[];
  /** The agent's own list with descriptions; preferred over the names from `ready`. */
  commands?: SlashCommand[];
  /** What the agent offers this session; absent until it reports them. */
  models?: ModelOption[];
  model?: string | null;
  effort?: string | null;
  /** Picks the agent has not taken yet; each kind clears with the agent's own report of it. */
  pendingOptions?: Partial<Record<OptionKind, true>>;
  /** The mode shown before a pick that waits, put back if the agent never takes it. */
  modeBefore?: { mode: string | null; fromSettings?: boolean };
  /** The agent has answered: its model list or its init frame arrived. */
  agentAnswered?: boolean;
  /** Messages the agent never got, for the message box; cleared once taken. */
  returnedTexts?: string[];
  pendingResults?: Record<string, { text: string; isError: boolean }>;
  /** How full the context window is, from the usage the agent sends; absent until it does. */
  context?: { usedTokens: number; windowTokens: number | null };
  tasks?: Record<string, TaskInfo>;
  lastTurn?: "ok" | "error";
  agentModes: { current: string | null; modes: AgentMode[]; configId: string | null } | null;
  options: ConfigOption[];
  /** What the session can do; null means everything. */
  features: Feature[] | null;
  agent: { name: string; version: string } | null;
};

export type ChatAction =
  | AgentEvent
  | ({ kind: "userPrompt"; text: string } & UserExtras)
  | { kind: "answered"; requestId: string; summary: string }
  | { kind: "responded"; requestId: string; response: AgentResponse }
  | { kind: "promptFailed" }
  | { kind: "modeRequested"; mode: string | null }
  | { kind: "returnedTaken" }
  | { kind: "clearFinishedTasks" };

export type OptionKind = "mode" | "model" | "effort";

const OPTION_KINDS: OptionKind[] = ["mode", "model", "effort"];

function settled(state: ChatState, kinds: OptionKind[]): ChatState["pendingOptions"] {
  if (!state.pendingOptions) return undefined;
  const left = { ...state.pendingOptions };
  for (const k of kinds) delete left[k];
  return Object.keys(left).length > 0 ? left : undefined;
}

export function summarizeResponse(r: AgentResponse): string {
  if (r.kind === "permission") {
    return r.decision === "allowOnce"
      ? "Allowed once"
      : r.decision === "allowAlways"
        ? "Always allowed"
        : "Denied";
  }
  if (r.kind === "plan") return r.approve ? "Approved" : "Rejected";
  return "Answered";
}

export const closedNotice = (reason: string) => `Session closed: ${reason}`;

export function initialChatState(): ChatState {
  return {
    items: [],
    running: false,
    closed: false,
    mode: null,
    slashCommands: [],
    agentModes: null,
    options: [],
    features: null,
    agent: null,
  };
}

function findAssistant(items: ChatItem[], messageId: string): number {
  return items.findIndex((i) => i.kind === "assistant" && i.messageId === messageId);
}

const endStreaming = (items: ChatItem[]): ChatItem[] =>
  items.map((i) => (i.kind === "assistant" && i.streaming ? { ...i, streaming: false } : i));

function updateRequest(
  state: ChatState,
  requestId: string,
  patch: { status: "answered" | "cancelled"; summary?: string },
): ChatState {
  return {
    ...state,
    items: state.items.map((i) =>
      i.kind === "request" && i.requestId === requestId
        ? { ...i, status: patch.status, summary: patch.summary ?? i.summary }
        : i,
    ),
  };
}

// A closed session runs nothing, so its active tasks go; clearing keeps only those.
const tasksThat = (tasks: ChatState["tasks"], active: boolean) =>
  Object.fromEntries(Object.entries(tasks ?? {}).filter(([, t]) => isActive(t.status) === active));

export function reduce(state: ChatState, action: ChatAction): ChatState {
  switch (action.kind) {
    case "userPrompt": {
      const { kind, uuid, ...sent } = action;
      // An id names one message, so a repeat of it cannot be rewound or forked from.
      const repeat = state.items.some((i) => i.kind === "user" && i.uuid === uuid);
      return {
        ...state,
        running: true,
        lastTurn: undefined,
        items: [...state.items, { ...sent, kind: "user", uuid: repeat ? undefined : uuid }],
      };
    }
    case "userMessage":
      return { ...state, items: [...state.items, { kind: "user", text: action.text }] };
    case "answered":
      return updateRequest(state, action.requestId, {
        status: "answered",
        summary: action.summary,
      });
    case "responded":
      return updateRequest(state, action.requestId, {
        status: "answered",
        summary: summarizeResponse(action.response),
      });
    case "requestCancelled":
      return updateRequest(state, action.requestId, { status: "cancelled" });
    case "ready":
      return {
        ...state,
        agentAnswered: true,
        mode: action.permissionMode || null,
        slashCommands: action.slashCommands,
        features: action.features ?? null,
        agent: action.agent ?? null,
        items: state.items.filter((i) => i.kind !== "signIn"),
      };
    case "commands":
      return { ...state, commands: action.commands };
    case "contextUsage":
      return {
        ...state,
        context: { usedTokens: action.usedTokens, windowTokens: action.windowTokens },
      };
    case "models":
      return {
        ...state,
        agentAnswered: true,
        models: action.models,
        model: action.current,
        effort: action.effort,
        pendingOptions: settled(state, ["model", "effort"]),
      };
    case "modeChanged":
      return {
        ...state,
        mode: action.mode,
        modeFromSettings: false,
        modeNote: undefined,
        pendingOptions: settled(state, ["mode"]),
      };
    case "optionsQueued": {
      const next = { ...state, pendingOptions: { ...state.pendingOptions } };
      // A queue without the mode after a mode was waiting: the agent did not take it.
      if (action.mode === undefined && state.pendingOptions?.mode) {
        delete next.pendingOptions.mode;
        next.mode = state.modeBefore?.mode ?? null;
        next.modeFromSettings = state.modeBefore?.fromSettings;
      } else if (action.mode !== undefined && !state.pendingOptions?.mode) {
        next.modeBefore = { mode: state.mode, fromSettings: state.modeFromSettings };
      }
      for (const k of OPTION_KINDS) {
        const value = action[k];
        if (value === undefined) continue;
        next[k] = value;
        next.pendingOptions[k] = true;
      }
      if (action.mode !== undefined) next.modeFromSettings = false;
      return next;
    }
    case "promptsReturned": {
      const ids = new Set(action.prompts.flatMap((p) => (p.uuid === undefined ? [] : [p.uuid])));
      return {
        ...state,
        running: false,
        items: state.items.filter((i) => !(i.kind === "user" && i.uuid && ids.has(i.uuid))),
        returnedTexts: [...(state.returnedTexts ?? []), ...action.prompts.map((p) => p.text)],
      };
    }
    case "returnedTaken":
      return { ...state, returnedTexts: undefined };
    case "modeRequested":
      // A note that arrived before the request belongs to the mode already reported.
      return {
        ...state,
        requestedMode: action.mode,
        // A requested mode shows at once; the agent's report replaces it.
        mode: state.mode ?? action.mode,
        modeFromSettings: action.mode === null,
        modeNote: state.mode === null ? undefined : state.modeNote,
      };
    case "settingsMode":
      if (state.pendingOptions?.mode) return state;
      return state.mode === null ? { ...state, mode: action.mode, modeFromSettings: true } : state;
    case "modeUnavailable":
      return {
        ...state,
        mode: action.actual || state.mode,
        modeNote: action.reason,
        modeRefusals: (state.modeRefusals ?? 0) + 1,
      };
    case "promptFailed":
      return { ...state, running: false, lastTurn: "error" };
    case "turnEnd":
      return {
        ...state,
        running: false,
        lastTurn: action.isError ? "error" : "ok",
        items: endStreaming(state.items),
      };
    case "closed": {
      if (state.closed) return state;
      // Nothing can answer a request once its session is gone.
      const items = endStreaming(state.items).map((i) =>
        i.kind === "request" && i.status === "pending" ? { ...i, status: "cancelled" as const } : i,
      );
      return {
        ...state,
        running: false,
        closed: true,
        items: [...items, { kind: "notice", text: closedNotice(action.reason) }],
        tasks: tasksThat(state.tasks, false),
      };
    }
    case "textDelta": {
      const field = action.thinking ? "thinking" : "text";
      const idx = findAssistant(state.items, action.messageId);
      if (idx < 0) {
        return {
          ...state,
          items: [
            ...state.items,
            {
              kind: "assistant",
              messageId: action.messageId,
              text: "",
              thinking: "",
              [field]: action.text,
              streaming: true,
              deltaIndex: action.index,
              deltaThinking: action.thinking === true ? true : undefined,
            },
          ],
        };
      }
      const cur = state.items[idx];
      if (cur?.kind !== "assistant") return state;
      // A finished message only takes deltas for blocks it has not delivered yet.
      if (
        !cur.streaming &&
        !(
          typeof action.index === "number" &&
          typeof cur.nextIndex === "number" &&
          action.index >= cur.nextIndex
        )
      ) {
        return state;
      }
      const before = cur[field];
      const newBlock =
        before !== "" && typeof action.index === "number" && action.index !== cur.deltaIndex;
      const items = state.items.slice();
      items[idx] = {
        ...cur,
        [field]: before + (newBlock ? "\n\n" : "") + action.text,
        streaming: true,
        deltaIndex: action.index,
        deltaThinking: action.thinking === true ? true : undefined,
      };
      return { ...state, items };
    }
    case "assistantMessage": {
      const text = action.blocks.flatMap((b) => (b.type === "text" ? [b.text] : [])).join("\n\n");
      const thinking = action.blocks
        .flatMap((b) => (b.type === "thinking" ? [b.text] : []))
        .join("\n\n");
      const assistant: ChatItem = {
        kind: "assistant",
        messageId: action.messageId,
        text,
        thinking,
        streaming: false,
        nextIndex: action.nextIndex,
      };
      const tools: ChatItem[] = action.blocks.flatMap((b) =>
        b.type === "toolUse"
          ? [{ kind: "tool" as const, toolUseId: b.id, name: b.name, input: b.input, result: null }]
          : [],
      );
      const toolIds = new Set(tools.flatMap((t) => (t.kind === "tool" ? [t.toolUseId] : [])));
      const previous = new Map<string, ChatItem>();
      const pending = { ...state.pendingResults };
      const kept = state.items.filter((i) => {
        if (i.kind === "tool" && toolIds.has(i.toolUseId)) {
          previous.set(i.toolUseId, i);
          return false;
        }
        return true;
      });
      const merged = tools.map((t) => {
        if (t.kind !== "tool") return t;
        const old = previous.get(t.toolUseId);
        if (old?.kind === "tool") return { ...t, result: old.result };
        const buffered = Object.hasOwn(pending, t.toolUseId) ? pending[t.toolUseId] : undefined;
        if (buffered) {
          delete pending[t.toolUseId];
          return { ...t, result: buffered };
        }
        return t;
      });
      const idx = findAssistant(kept, action.messageId);
      const items = kept.slice();
      if (idx < 0) items.push(assistant, ...merged);
      else items.splice(idx, 1, assistant, ...merged);
      return { ...state, items, pendingResults: pending };
    }
    case "toolResult": {
      if (!state.items.some((i) => i.kind === "tool" && i.toolUseId === action.toolUseId)) {
        return {
          ...state,
          pendingResults: {
            ...state.pendingResults,
            [action.toolUseId]: { text: action.text, isError: action.isError },
          },
        };
      }
      return {
        ...state,
        items: state.items.map((i) =>
          i.kind === "tool" && i.toolUseId === action.toolUseId
            ? { ...i, result: { text: action.text, isError: action.isError } }
            : i,
        ),
      };
    }
    case "permissionRequest":
    case "questionRequest":
    case "planRequest":
      return {
        ...state,
        items: [
          ...state.items,
          {
            kind: "request",
            requestId: action.requestId,
            event: action,
            status: "pending",
            summary: null,
          },
        ],
      };
    case "promptBlocked": {
      const lastUser = [...state.items].reverse().find((i) => i.kind === "user");
      return {
        ...state,
        items: [
          ...state.items,
          {
            kind: "blocked",
            reason: action.reason,
            prompt: lastUser?.kind === "user" ? lastUser.text : null,
          },
        ],
      };
    }
    case "hook": {
      const { kind: _kind, ...entry } = action;
      const last = state.items[state.items.length - 1];
      if (last?.kind === "hooks") {
        const items = state.items.slice(0, -1);
        const full = last.entries.length >= MAX_HOOK_ENTRIES;
        items.push({
          kind: "hooks",
          entries: full ? last.entries : [...last.entries, entry],
          more: last.more + (full ? 1 : 0),
        });
        return { ...state, items };
      }
      return { ...state, items: [...state.items, { kind: "hooks", entries: [entry], more: 0 }] };
    }
    case "notice":
      return { ...state, items: [...state.items, { kind: "notice", text: action.text }] };
    case "error":
      return {
        ...state,
        items: [...state.items, { kind: "notice", text: action.message, output: action.output }],
      };
    case "toolUpdate":
      return {
        ...state,
        items: state.items.map((i) =>
          i.kind === "tool" && i.toolUseId === action.toolUseId
            ? { ...i, name: action.name, input: action.input }
            : i,
        ),
      };
    case "plan": {
      // One plan per turn: a later one replaces it, an empty one removes it.
      const items = state.items.slice();
      const kinds = items.map((i) => i.kind);
      const at = kinds.lastIndexOf("plan");
      const turn = at > kinds.lastIndexOf("user");
      const plan: ChatItem[] = action.entries.length
        ? [{ kind: "plan", entries: action.entries }]
        : [];
      if (turn) items.splice(at, 1, ...plan);
      else items.push(...plan);
      return { ...state, items };
    }
    case "authRequired": {
      const signIns = (state.signIns ?? 0) + 1;
      return {
        ...state,
        signIns,
        items: [
          ...state.items.filter((i) => i.kind !== "signIn"),
          {
            kind: "signIn",
            methods: action.methods,
            n: signIns,
            ...(action.account ? { account: action.account } : {}),
          },
        ],
      };
    }
    case "agentModes": {
      const { kind: _kind, ...agentModes } = action;
      return { ...state, agentModes };
    }
    case "configOptions":
      return { ...state, options: action.options };
    case "task":
      return { ...state, tasks: { ...state.tasks, [action.task.taskId]: action.task } };
    case "clearFinishedTasks":
      return {
        ...state,
        tasks: tasksThat(state.tasks, true),
      };
    default:
      return state;
  }
}
