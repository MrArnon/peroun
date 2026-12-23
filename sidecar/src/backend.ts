import type { AgentEvent, AgentResponse, PermissionMode, StartParams } from "./protocol.js";

export interface AgentSession {
  prompt(text: string): Promise<void>;
  interrupt(): Promise<void>;
  setMode(mode: PermissionMode): Promise<void>;
  setModel?(model: string): Promise<void>;
  setEffort?(level: string): Promise<void>;
  respond(requestId: string, r: AgentResponse): void;
  close(): Promise<void>;
}

export interface AgentBackend {
  start(p: StartParams, emit: (e: AgentEvent) => void): Promise<AgentSession>;
}
