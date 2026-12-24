import type {
  AgentEvent,
  AgentResponse,
  McpLive,
  PermissionMode,
  PluginsReloaded,
  StartParams,
} from "./protocol.js";

export interface AgentSession {
  prompt(text: string): Promise<void>;
  interrupt(): Promise<void>;
  setMode(mode: PermissionMode): Promise<void>;
  setModel?(model: string): Promise<void>;
  setEffort?(level: string): Promise<void>;
  mcpStatus?(): Promise<McpLive[]>;
  mcpReconnect?(name: string): Promise<void>;
  mcpToggle?(name: string, enabled: boolean): Promise<void>;
  reloadPlugins?(force: boolean): Promise<PluginsReloaded>;
  respond(requestId: string, r: AgentResponse): void;
  close(): Promise<void>;
}

export interface AgentBackend {
  start(p: StartParams, emit: (e: AgentEvent) => void): Promise<AgentSession>;
}
