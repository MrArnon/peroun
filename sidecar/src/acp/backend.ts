import type { AgentBackend } from "../backend.js";
import { type ConnectionDeps, RpcError } from "./connection.js";
import { NOT_AVAILABLE } from "./types.js";

const BACKEND_ERROR = -32000;

export function createAcpBackend(
  _deps?: ConnectionDeps & { env?: NodeJS.ProcessEnv },
): AgentBackend {
  return {
    start: async () => {
      throw new RpcError(BACKEND_ERROR, NOT_AVAILABLE);
    },
  };
}
