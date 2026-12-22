---
id: P2-T06
title: "Sidecar protocol and backend interface"
plan: plan-2-chat-and-agents
status: in-progress
depends_on: [P2-T01]
test_commit: 7d947e5
feat_commit: null
---

# P2-T06: Sidecar protocol and backend interface

**Files:** `sidecar/{package.json,tsconfig.json}`, `sidecar/src/{protocol.ts,backend.ts,server.ts,main.ts,mock-backend.ts}`;
Tests: `sidecar/tests/{protocol.test.ts,server.test.ts}`.

**Interfaces (Produces):**

```ts
// protocol.ts — JSON-RPC 2.0, one JSON object per line
type Request = { jsonrpc: "2.0"; id: number; method: Method; params: unknown };
type Method = "initialize" | "session/start" | "session/prompt" | "session/interrupt"
  | "session/setMode" | "session/respond" | "session/close";
type StartParams = { sessionKey: string; cwd: string; claudePath: string;
  resumeId?: string; permissionMode?: PermissionMode; settings?: object; env?: Record<string,string> };
type PromptParams = { sessionKey: string; text: string };
type RespondParams = { sessionKey: string; requestId: string; response: AgentResponse };
type AgentResponse =
  | { kind: "permission"; decision: "allowOnce" | "allowAlways" | "deny"; message?: string }
  | { kind: "question"; answers: Record<string, string> }
  | { kind: "plan"; approve: boolean; feedback?: string };
// notification from the sidecar
type EventNotification = { jsonrpc: "2.0"; method: "session/event"; params: { sessionKey: string; event: AgentEvent } };
type AgentEvent =
  | { kind: "ready"; agentSessionId: string; model: string; permissionMode: string; cwd: string;
      mcpServers: { name: string; status: string }[]; slashCommands: string[] }
  | { kind: "userMessage"; text: string }
  | { kind: "textDelta"; messageId: string; text: string }
  | { kind: "assistantMessage"; messageId: string; blocks: Block[] }
  | { kind: "toolResult"; toolUseId: string; text: string; isError: boolean }
  | { kind: "permissionRequest"; requestId: string; toolName: string; input: unknown;
      canAllowAlways: boolean; reason?: string }
  | { kind: "questionRequest"; requestId: string; questions: Question[] }
  | { kind: "planRequest"; requestId: string; plan: string }
  | { kind: "requestCancelled"; requestId: string }
  | { kind: "promptBlocked"; reason: string }
  | { kind: "notice"; text: string }
  | { kind: "modeChanged"; mode: string }
  | { kind: "turnEnd"; isError: boolean; durationMs: number; costUsd?: number; text?: string }
  | { kind: "error"; message: string }
  | { kind: "closed"; reason: string }
  | { kind: "other"; type: string };
type Block = { type: "text"; text: string } | { type: "thinking"; text: string }
  | { type: "toolUse"; id: string; name: string; input: unknown };
type Question = { question: string; header: string; multiSelect: boolean;
  options: { label: string; description: string }[] };
// backend.ts
interface AgentBackend {
  start(p: StartParams, emit: (e: AgentEvent) => void): Promise<AgentSession>;
}
interface AgentSession {
  prompt(text: string): Promise<void>;   // returns once queued
  interrupt(): Promise<void>;
  setMode(mode: PermissionMode): Promise<void>;
  respond(requestId: string, r: AgentResponse): void;
  close(): Promise<void>;
}
export function encode(msg: object): string;                       // JSON + "\n"
export function createLineDecoder(onMessage: (m: unknown) => void, onError: (line: string) => void): (chunk: string) => void;
export function createServer(backend: AgentBackend, write: (line: string) => void): { handle(line: string): Promise<void> };
```

**Behaviour:** The server answers every request with a result or a JSON-RPC error (`-32601`
unknown method, `-32602` bad params, `-32000` backend error with its message); `initialize`
returns `{ protocolVersion: 1, backends: ["claude"] }`. Unknown `sessionKey` → `-32602`.
`session/close` ends the session and the server emits `closed`. Lines that are not JSON are
reported through `onError` and do not stop the decoder; a message split across chunks is joined.
`main.ts` wires stdin/stdout to the server with the Claude backend; stdout carries protocol lines
only (logs go to stderr). `mock-backend.ts` is a scriptable backend for tests.

**Tests:** `encode_appends_newline`, `decoder_joins_split_chunks`, `decoder_reports_bad_line_and_continues`,
`initialize_reports_protocol`, `unknown_method_error`, `bad_params_error`, `start_prompt_events_flow`,
`respond_routes_to_session`, `close_emits_closed`, `unknown_session_key_error`.
