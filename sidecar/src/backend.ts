import type {
  AgentEvent,
  AgentResponse,
  ForkResult,
  McpLive,
  PermissionMode,
  PluginsReloaded,
  PromptImage,
  RewindResult,
  StartParams,
} from "./protocol.js";

export interface AgentSession {
  prompt(text: string, extra?: { uuid?: string; images?: PromptImage[] }): Promise<void>;
  interrupt(): Promise<void>;
  setMode(mode: PermissionMode): Promise<void>;
  setModel?(model: string): Promise<void>;
  setEffort?(level: string): Promise<void>;
  mcpStatus?(): Promise<McpLive[]>;
  mcpReconnect?(name: string): Promise<void>;
  mcpToggle?(name: string, enabled: boolean): Promise<void>;
  reloadPlugins?(force: boolean): Promise<PluginsReloaded>;
  rewindFiles?(uuid: string, dryRun: boolean): Promise<RewindResult>;
  fork?(uuid: string): Promise<ForkResult>;
  stopTask?(taskId: string): Promise<void>;
  backgroundTasks?(toolUseId?: string): Promise<boolean>;
  respond(requestId: string, r: AgentResponse): void;
  close(): Promise<void>;
}

export interface AgentBackend {
  start(p: StartParams, emit: (e: AgentEvent) => void): Promise<AgentSession>;
}
