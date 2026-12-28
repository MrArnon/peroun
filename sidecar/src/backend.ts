import type {
  AgentDescription,
  AgentEvent,
  AgentLaunch,
  AgentResponse,
  ForkResult,
  Listing,
  McpLive,
  PermissionMode,
  PluginsReloaded,
  PromptImage,
  RewindResult,
  StartParams,
} from "./protocol.js";

export type OptionAnswer = { queued: boolean } | void;

export interface AgentSession {
  prompt(text: string, extra?: { uuid?: string; images?: PromptImage[] }): Promise<void>;
  interrupt(): Promise<void>;
  setMode(mode: PermissionMode): Promise<OptionAnswer>;
  setModel?(model: string): Promise<OptionAnswer>;
  setEffort?(level: string): Promise<OptionAnswer>;
  mcpStatus?(): Promise<McpLive[]>;
  mcpReconnect?(name: string): Promise<void>;
  mcpToggle?(name: string, enabled: boolean): Promise<void>;
  reloadPlugins?(force: boolean): Promise<PluginsReloaded>;
  rewindFiles?(uuid: string, dryRun: boolean): Promise<RewindResult>;
  fork?(uuid: string): Promise<ForkResult>;
  stopTask?(taskId: string): Promise<void>;
  backgroundTasks?(toolUseId: string): Promise<boolean>;
  setAgentMode?(modeId: string): Promise<void>;
  setConfig?(configId: string, value: string | boolean): Promise<void>;
  authenticate?(methodId: string): Promise<void>;
  respond(requestId: string, r: AgentResponse): void;
  /** `quitting`: the sidecar is ending, so the session ends without waiting for the agent. */
  close(opts?: { quitting?: boolean }): Promise<void>;
}

export interface AgentBackend {
  start(p: StartParams, emit: (e: AgentEvent) => void): Promise<AgentSession>;
}

export interface AgentTools {
  listSessions(agent: AgentLaunch, cwd: string): Promise<Listing>;
  describe(agent: AgentLaunch, cwd: string): Promise<AgentDescription>;
}
