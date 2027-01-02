// `bypassPermissions` is left out on purpose: Peroun never offers or sends it.
export const PERMISSION_MODES = ["auto", "plan", "acceptEdits", "default", "dontAsk"] as const;

export type PermissionMode = (typeof PERMISSION_MODES)[number];

export const isPermissionMode = (v: unknown): v is PermissionMode =>
  typeof v === "string" && (PERMISSION_MODES as readonly string[]).includes(v);

export type Method =
  | "initialize"
  | "session/start"
  | "session/prompt"
  | "session/interrupt"
  | "session/setMode"
  | "session/setModel"
  | "session/setEffort"
  | "session/respond"
  | "session/close"
  | "session/mcpStatus"
  | "session/mcpReconnect"
  | "session/mcpToggle"
  | "session/reloadPlugins"
  | "session/rewindFiles"
  | "session/fork"
  | "session/stopTask"
  | "session/backgroundTasks"
  | "session/setAgentMode"
  | "session/setConfig"
  | "session/authenticate"
  | "agent/listSessions"
  | "agent/describe"
  | "config/resolve";

export const MCP_LIVE_STATUSES = [
  "connected",
  "failed",
  "needs-auth",
  "pending",
  "disabled",
  "unknown",
] as const;

export type McpLiveStatus = (typeof MCP_LIVE_STATUSES)[number];

/** One server as an open session sees it; never its configuration. */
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

export type Request = { jsonrpc: "2.0"; id: number; method: Method; params: unknown };

/** `program` is an absolute path. */
export type AgentLaunch = {
  program: string;
  args: string[];
  name: string;
  /** Set over the agent's environment after `unset` and `unsetPrefixes` are removed. */
  env?: Record<string, string>;
  unset?: string[];
  unsetPrefixes?: string[];
  /** The agent connection's profile id, when the session runs on one. */
  connection?: string;
};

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
  /** A terminal method's arguments and variables; the core keeps them from the page. */
  args: string[];
  env: Record<string, string>;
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
  /** The agent answers `auth/status`, and `logout`. */
  authStatus: boolean;
  logout: boolean;
};

/** The `agent/process` notification: an agent program started or ended. */
export type ProcessReport = { pid: number; startMs: number; running: boolean };

/** One source the agent's settings merge read; the managed tier has no path. */
export type ConfigTier = { source: string; path: string | null; keys: string[] };

export type ConfigProvenance = {
  tiers: ConfigTier[];
  effective: {
    model: string | null;
    envModel: string | null;
    defaultMode: string | null;
    outputStyle: string | null;
    disableAllHooks: boolean;
    managedHooksOnly: boolean;
    managedRulesOnly: boolean;
  };
  error: string | null;
};

export type StartParams = {
  sessionKey: string;
  cwd: string;
  /** Required without `agent`. */
  claudePath?: string;
  agent?: AgentLaunch;
  resumeId?: string;
  permissionMode?: PermissionMode;
  settings?: object;
  stripAuthEnv?: boolean;
  keepEnv?: string[];
  env?: Record<string, string>;
  /** The agent's own configuration folder, for an account connection. */
  configDir?: string;
  /** The session's connection id; `"inherit"` for the owner's own settings. */
  connection?: string;
};

export type ImageMediaType = "image/png" | "image/jpeg" | "image/gif" | "image/webp";

export const IMAGE_MEDIA_TYPES: readonly ImageMediaType[] = [
  "image/png",
  "image/jpeg",
  "image/gif",
  "image/webp",
];

/** `data` is base64 without a `data:` prefix. */
export type PromptImage = { mediaType: ImageMediaType; data: string };

export type PromptParams = {
  sessionKey: string;
  text: string;
  uuid?: string;
  images?: PromptImage[];
};

export type RewindResult = {
  canRewind: boolean;
  error: string | null;
  filesChanged: string[];
  /** Every file the agent listed, including any left out of `filesChanged`. */
  filesTotal: number;
  insertions: number;
  deletions: number;
  skipped: number;
};

export type ForkResult = { agentSessionId: string | null };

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

export type AgentResponse =
  | { kind: "permission"; decision: "allowOnce" | "allowAlways" | "deny"; message?: string }
  | { kind: "question"; answers: Record<string, string> }
  | { kind: "plan"; approve: boolean; feedback?: string };

export type RespondParams = { sessionKey: string; requestId: string; response: AgentResponse };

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

export const EFFORT_LEVELS = ["low", "medium", "high", "xhigh", "max"] as const;

export const isEffortLevel = (v: unknown): v is string =>
  typeof v === "string" && (EFFORT_LEVELS as readonly string[]).includes(v);

export type ModelOption = {
  value: string;
  displayName: string;
  description: string;
  effortLevels: string[];
  /** The model id an alias row such as the agent's "default" stands for. */
  resolvedModel?: string;
};

export type SlashCommand = { name: string; description: string; argumentHint: string };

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
      /** `false` when the agent offers no one-time allow; absent means it does. */
      canAllowOnce?: false;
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

export type EventNotification = {
  jsonrpc: "2.0";
  method: "session/event";
  params: { sessionKey: string; event: AgentEvent };
};

export type ProcessNotification = {
  jsonrpc: "2.0";
  method: "agent/process";
  params: ProcessReport;
};

export function encode(msg: object): string {
  return `${JSON.stringify(msg)}\n`;
}

export const MAX_LINE_LENGTH = 16 * 1024 * 1024;

const HEAD_LENGTH = 256;
const REQUEST_ID = /^\s*\{\s*(?:"jsonrpc"\s*:\s*"2\.0"\s*,\s*)?"id"\s*:\s*(\d{1,15})\s*,/;

/** The id of a request line, read from its start only, as the core writes it. */
export function requestIdOf(head: string): number | null {
  const m = REQUEST_ID.exec(head);
  return m ? Number(m[1]) : null;
}

export function createLineDecoder(
  onMessage: (m: unknown) => void,
  onError: (line: string) => void,
  onTooLong: (head: string) => void = () => {},
): (chunk: string) => void {
  let buffer = "";
  let scanned = 0;
  let skipping = false;
  const tooLong = (line: string) => {
    onError("line too long");
    onTooLong(line.slice(0, HEAD_LENGTH));
  };
  return (chunk) => {
    buffer += chunk;
    let nl = buffer.indexOf("\n", scanned);
    while (nl >= 0) {
      const line = buffer.slice(0, nl).replace(/\r$/, "");
      buffer = buffer.slice(nl + 1);
      scanned = 0;
      if (skipping) {
        skipping = false;
      } else if (line.length > MAX_LINE_LENGTH) {
        tooLong(line);
      } else if (line.trim() !== "") {
        try {
          onMessage(JSON.parse(line));
        } catch {
          onError(line);
        }
      }
      nl = buffer.indexOf("\n");
    }
    scanned = buffer.length;
    if (buffer.length > MAX_LINE_LENGTH) {
      if (!skipping) tooLong(buffer);
      buffer = "";
      scanned = 0;
      skipping = true;
    }
  };
}
