import type { AgentBackend } from "../backend.js";

export function createClaudeBackend(): AgentBackend {
  return {
    start() {
      return Promise.reject(new Error("the Claude backend is not available yet"));
    },
  };
}
