import type { AgentBackend, AgentSession } from "./backend.js";
import type {
  AgentEvent,
  AgentResponse,
  McpLive,
  PermissionMode,
  PluginsReloaded,
  PromptImage,
  StartParams,
} from "./protocol.js";

const MOCK_SERVERS: McpLive[] = [
  {
    name: "notes",
    status: "connected",
    source: "user",
    scope: "user",
    error: null,
    toolCount: 4,
    serverVersion: "1.0.0",
  },
  {
    name: "plugin:demo:echo",
    status: "failed",
    source: "plugin:demo",
    scope: "dynamic",
    error: "Connection closed",
    toolCount: 0,
    serverVersion: null,
  },
];

export interface MockSession extends AgentSession {
  prompts: string[];
  extras: ({ uuid?: string; images?: PromptImage[] } | undefined)[];
  responses: { requestId: string; response: AgentResponse }[];
  modes: string[];
  models: string[];
  efforts: string[];
  mcpCalls: unknown[][];
  interrupted: number;
  closed: boolean;
  emit(e: AgentEvent): void;
}

export interface MockBackend extends AgentBackend {
  started: StartParams[];
  sessions: MockSession[];
}

export function createMockBackend(): MockBackend {
  const backend: MockBackend = {
    started: [],
    sessions: [],
    async start(p, emit) {
      const session: MockSession = {
        prompts: [],
        extras: [],
        responses: [],
        modes: [],
        models: [],
        efforts: [],
        mcpCalls: [],
        interrupted: 0,
        closed: false,
        emit,
        async prompt(text: string, extra?: { uuid?: string; images?: PromptImage[] }) {
          session.prompts.push(text);
          session.extras.push(extra);
        },
        async interrupt() {
          session.interrupted += 1;
        },
        async setMode(mode: PermissionMode) {
          session.modes.push(mode);
        },
        async setModel(model: string) {
          session.models.push(model);
        },
        async setEffort(level: string) {
          session.efforts.push(level);
        },
        async mcpStatus() {
          return MOCK_SERVERS.map((s) => ({ ...s }));
        },
        async mcpReconnect(name: string) {
          session.mcpCalls.push(["reconnect", name]);
        },
        async mcpToggle(name: string, enabled: boolean) {
          session.mcpCalls.push(["toggle", name, enabled]);
        },
        async reloadPlugins(force: boolean): Promise<PluginsReloaded> {
          session.mcpCalls.push(["reload", force]);
          return { held: !force, errorCount: 0, mcpAdded: ["plugin:demo:echo"], mcpRemoved: [] };
        },
        respond(requestId, response) {
          session.responses.push({ requestId, response });
        },
        async close() {
          session.closed = true;
        },
      };
      backend.started.push(p);
      backend.sessions.push(session);
      return session;
    },
  };
  return backend;
}
