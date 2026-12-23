import type { AgentBackend, AgentSession } from "./backend.js";
import type { AgentEvent, AgentResponse, PermissionMode, StartParams } from "./protocol.js";

export interface MockSession extends AgentSession {
  prompts: string[];
  responses: { requestId: string; response: AgentResponse }[];
  modes: string[];
  models: string[];
  efforts: string[];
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
        responses: [],
        modes: [],
        models: [],
        efforts: [],
        interrupted: 0,
        closed: false,
        emit,
        async prompt(text: string) {
          session.prompts.push(text);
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
