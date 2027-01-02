export type AgentResponse =
  | { kind: "permission"; decision: "allowOnce" | "allowAlways" | "deny"; message?: string }
  | { kind: "question"; answers: Record<string, string> }
  | { kind: "plan"; approve: boolean; feedback?: string };

export type Block =
  | { type: "text"; text: string }
  | { type: "thinking"; text: string }
  | { type: "toolUse"; id: string; name: string; input: unknown };

export type Question = {
  question: string;
  header: string;
  multiSelect: boolean;
  options: { label: string; description: string }[];
};

export type ModelOption = {
  value: string;
  displayName: string;
  description: string;
  effortLevels: string[];
  /** The model id an alias row such as the agent's "default" stands for. */
  resolvedModel?: string;
};

export type SlashCommand = { name: string; description: string; argumentHint: string };

export type ImageMediaType = "image/png" | "image/jpeg" | "image/gif" | "image/webp";

export type TaskStatus =
  "pending" | "running" | "paused" | "completed" | "failed" | "stopped" | "killed";

export type TaskKind = "shell" | "subagent" | "workflow" | "monitor" | "other";

export type TaskInfo = {
  taskId: string;
  status: TaskStatus;
  description: string;
  kind: TaskKind;
  subagentType: string | null;
  toolUseId: string | null;
  backgrounded: boolean;
  lastToolName: string | null;
  summary: string | null;
  tokens: number | null;
  toolUses: number | null;
  durationMs: number | null;
  typeWord: string | null;
  workflowName: string | null;
  ambient: boolean;
  parentTaskId: string | null;
};

export type Attachment = {
  id: string;
  kind: "image" | "file" | "folder";
  name: string;
  path: string | null;
  mediaType: ImageMediaType | null;
  bytes: number;
  width: number | null;
  height: number | null;
  previewDataUrl: string | null;
};

export type SentImage = { name: string; mediaType: ImageMediaType; bytes: number };

export type Feature =
  "images" | "agentModes" | "options" | "rewind" | "fork" | "mcp" | "plugins" | "tasks" | "effort";

export type AgentMode = { id: string; name: string; description: string | null };

export type ConfigValue = { value: string; name: string; description: string | null };

export type ConfigOption =
  | {
      type: "select";
      id: string;
      name: string;
      description: string | null;
      category: string | null;
      current: string;
      values: ConfigValue[];
    }
  | {
      type: "boolean";
      id: string;
      name: string;
      description: string | null;
      category: string | null;
      current: boolean;
    };

export type AuthMethod = {
  id: string;
  name: string;
  description: string | null;
  terminal: boolean;
};

export type PlanEntry = {
  content: string;
  priority: "high" | "medium" | "low";
  status: "pending" | "inProgress" | "completed";
};

export type ListedSession = {
  sessionId: string;
  cwd: string;
  title: string | null;
  updatedMs: number | null;
};

export type Listing = {
  supported: boolean;
  sessions: ListedSession[];
  truncated: boolean;
  dropped: number;
};

export type AgentDescription = {
  protocolVersion: number;
  name: string | null;
  version: string | null;
  loadSession: boolean;
  listSessions: boolean;
  resumeSession: boolean;
  closeSession: boolean;
  images: boolean;
  authMethods: AuthMethod[];
  authStatus: boolean;
  logout: boolean;
};

export type AuthStatus = {
  state:
    | "authenticated"
    | "unauthenticated"
    | "notRequired"
    | "unknown"
    | "notDeclared"
    | "notChecked";
  account: string | null;
};
// `login`: the tab runs a login command, not the agent itself.
export type TerminalOpened = { ptyId: string; title: string; login?: boolean };
export type AccountStatus = {
  state: "signedIn" | "signedOut" | "unknown" | "notChecked";
  kind: "subscription" | "organization" | "console" | "key" | null;
  routed: string | null;
};
export type AccountChoice = { id: string; label: string };
/** A table row and the connection kind it offers on this system. */
export type AgentAccountRow = {
  id: string;
  command: string;
  kind: "folder" | "own" | null;
  ready: boolean;
  missing: string | null;
  unavailable: string | null;
  why: string | null;
  step: string | null;
  signOut: string | null;
};
export type ChooserFocus =
  { to: "default" } | { to: "connection"; id: string } | { to: "agent"; id: string };
export type SignInPhase = "url" | "done" | "failed" | "fallback" | "codeRefused";
export type AccountSignInEvent = {
  loginId: string;
  // `url` is the address the agent printed: the page that shows a code.
  phase: SignInPhase;
  url?: string;
  message?: string;
  ptyId?: string;
  // On the `url` event: the agent said it could not open the browser.
  noBrowser?: boolean;
};
export type SignInTabState = {
  address: string | null;
  atPrompt: boolean;
  refused: boolean;
  ended: boolean;
  code: number | null;
};
// The plain login's choice when the login's help lists no option.
export const PLAIN_CHOICE = "plain";

export type PlanLimit = {
  window: "fiveHour" | "sevenDay" | "sevenDayModel" | "overage" | "other";
  /** The agent's own word or model name, else null. */
  label: string | null;
  usedPercent: number | null;
  status: "allowed" | "warning" | "reached" | null;
  /** Unix seconds. */
  resetsAt: number | null;
  /** Milliseconds. */
  seenAt: number;
};

export type AgentEvent =
  | {
      kind: "ready";
      agentSessionId: string;
      model: string;
      permissionMode: string;
      cwd: string;
      mcpServers: { name: string; status: string }[];
      slashCommands: string[];
      agent?: { name: string; version: string };
      features?: Feature[];
    }
  | { kind: "userMessage"; text: string }
  | { kind: "textDelta"; messageId: string; text: string; index?: number; thinking?: true }
  | { kind: "assistantMessage"; messageId: string; blocks: Block[]; nextIndex?: number }
  | { kind: "toolResult"; toolUseId: string; text: string; isError: boolean }
  | {
      kind: "permissionRequest";
      requestId: string;
      toolName: string;
      input: unknown;
      canAllowAlways: boolean;
      canAllowOnce?: boolean;
      reason?: string;
      autoModeUnchecked?: boolean;
    }
  | { kind: "questionRequest"; requestId: string; questions: Question[] }
  | { kind: "planRequest"; requestId: string; plan: string }
  | { kind: "requestCancelled"; requestId: string }
  | { kind: "promptBlocked"; reason: string }
  | { kind: "notice"; text: string }
  | {
      kind: "hook";
      event: string;
      name: string;
      outcome: "success" | "error" | "cancelled";
      message?: string;
      context?: string;
      output?: string;
      exitCode?: number;
    }
  | { kind: "modeChanged"; mode: string }
  | { kind: "settingsMode"; mode: string }
  | { kind: "contextUsage"; usedTokens: number; windowTokens: number | null }
  | { kind: "models"; models: ModelOption[]; current: string | null; effort: string | null }
  | { kind: "commands"; commands: SlashCommand[] }
  | { kind: "modeUnavailable"; requested: string; actual: string; reason: string }
  | { kind: "turnEnd"; isError: boolean; durationMs: number; costUsd?: number; text?: string }
  | { kind: "error"; message: string; output?: string }
  | { kind: "closed"; reason: string }
  | { kind: "task"; task: TaskInfo }
  | { kind: "toolUpdate"; toolUseId: string; name: string; input: unknown }
  | { kind: "plan"; entries: PlanEntry[] }
  | { kind: "agentModes"; current: string | null; modes: AgentMode[]; configId: string | null }
  | { kind: "configOptions"; options: ConfigOption[] }
  | { kind: "authRequired"; methods: AuthMethod[]; account?: string }
  | { kind: "optionsQueued"; mode?: string; model?: string; effort?: string }
  | { kind: "promptsReturned"; prompts: { uuid?: string; text: string }[] }
  | { kind: "planAccess"; access: "plan" | "usage" | "unknown"; plan: string | null }
  | { kind: "planLimits"; limits: PlanLimit[] }
  | { kind: "other"; type: string };

export type McpLiveStatus =
  "connected" | "failed" | "needs-auth" | "pending" | "disabled" | "unknown";

export type McpLive = {
  name: string;
  status: McpLiveStatus;
  source: string | null;
  scope: string | null;
  error: string | null;
  toolCount: number;
  serverVersion: string | null;
};

export type PluginsReloaded = {
  held: boolean;
  errorCount: number;
  mcpAdded: string[];
  mcpRemoved: string[];
};

export type SessionRef = {
  /** The agent's session id when known, else the live key. */
  key: string;
  name: string;
  kind: "chat" | "terminal";
  state: "working" | "waiting" | "continue";
  /** A continue's send time in ms. */
  at: number | null;
};

export type ActivityReport = {
  sessions: SessionRef[];
  keepAwake: boolean;
  displaySleep: boolean;
  quitGuard: boolean;
};

export type PowerView = { held: boolean; working: number; note: string | null };

export type NodeStatus = {
  state: "ok" | "missing" | "tooOld" | "pastEndOfLife" | "endingSoon" | "unreadable";
  path: string | null;
  version: string | null;
  major: number | null;
  endOfLife: string | null;
  searched: string[];
};

export type Interrupted = {
  agentId: string;
  folder: string;
  profileId: string | null;
  agentSessionId: string;
  startedAt: number;
  quit: boolean;
};
