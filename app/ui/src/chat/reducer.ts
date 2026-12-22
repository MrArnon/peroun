import type { AgentEvent } from "../agent-types";

type RequestEvent = Extract<
  AgentEvent,
  { kind: "permissionRequest" | "questionRequest" | "planRequest" }
>;

export type ChatItem =
  | { kind: "user"; text: string }
  | { kind: "assistant"; messageId: string; text: string; thinking: string; streaming: boolean }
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
  | { kind: "notice"; text: string };

export type ChatState = {
  items: ChatItem[];
  running: boolean;
  closed: boolean;
  mode: string | null;
  slashCommands: string[];
};

export type ChatAction =
  | AgentEvent
  | { kind: "userPrompt"; text: string }
  | { kind: "answered"; requestId: string; summary: string };

export function initialChatState(): ChatState {
  return { items: [], running: false, closed: false, mode: null, slashCommands: [] };
}

function findAssistant(items: ChatItem[], messageId: string): number {
  return items.findIndex((i) => i.kind === "assistant" && i.messageId === messageId);
}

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

export function reduce(state: ChatState, action: ChatAction): ChatState {
  switch (action.kind) {
    case "userPrompt":
      return {
        ...state,
        running: true,
        items: [...state.items, { kind: "user", text: action.text }],
      };
    case "answered":
      return updateRequest(state, action.requestId, {
        status: "answered",
        summary: action.summary,
      });
    case "requestCancelled":
      return updateRequest(state, action.requestId, { status: "cancelled" });
    case "ready":
      return { ...state, mode: action.permissionMode, slashCommands: action.slashCommands };
    case "modeChanged":
      return { ...state, mode: action.mode };
    case "turnEnd":
      return { ...state, running: false };
    case "closed":
      return { ...state, running: false, closed: true };
    case "textDelta": {
      const idx = findAssistant(state.items, action.messageId);
      if (idx < 0) {
        return {
          ...state,
          items: [
            ...state.items,
            {
              kind: "assistant",
              messageId: action.messageId,
              text: action.text,
              thinking: "",
              streaming: true,
            },
          ],
        };
      }
      const items = state.items.slice();
      const cur = items[idx];
      if (cur.kind === "assistant") items[idx] = { ...cur, text: cur.text + action.text };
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
      };
      const tools: ChatItem[] = action.blocks.flatMap((b) =>
        b.type === "toolUse"
          ? [{ kind: "tool" as const, toolUseId: b.id, name: b.name, input: b.input, result: null }]
          : [],
      );
      const idx = findAssistant(state.items, action.messageId);
      if (idx < 0) return { ...state, items: [...state.items, assistant, ...tools] };
      const items = state.items.slice();
      items.splice(idx, 1, assistant, ...tools);
      return { ...state, items };
    }
    case "toolResult":
      return {
        ...state,
        items: state.items.map((i) =>
          i.kind === "tool" && i.toolUseId === action.toolUseId
            ? { ...i, result: { text: action.text, isError: action.isError } }
            : i,
        ),
      };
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
    case "notice":
      return { ...state, items: [...state.items, { kind: "notice", text: action.text }] };
    case "error":
      return { ...state, items: [...state.items, { kind: "notice", text: action.message }] };
    default:
      return state;
  }
}
