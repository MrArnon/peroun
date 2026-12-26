import type { AgentDescription, AgentLaunch, Listing } from "../protocol.js";
import { type ConnectionDeps, RpcError } from "./connection.js";
import { NOT_AVAILABLE } from "./types.js";

const BACKEND_ERROR = -32000;

/** The agent's own sessions for `cwd`, from a short-lived process. */
export async function listSessions(
  _agent: AgentLaunch,
  _cwd: string,
  _deps?: ConnectionDeps,
): Promise<Listing> {
  throw new RpcError(BACKEND_ERROR, NOT_AVAILABLE);
}

/** What the agent says about itself in `initialize`. */
export async function describe(
  _agent: AgentLaunch,
  _cwd: string,
  _deps?: ConnectionDeps,
): Promise<AgentDescription> {
  throw new RpcError(BACKEND_ERROR, NOT_AVAILABLE);
}
