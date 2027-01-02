import type { AgentDescription } from "../agent-types";

/** The descriptions this app run made, by agent id. */
export const described = new Map<string, AgentDescription>();

/** False only once an agent's description says it can neither load nor resume a session. */
export function canResume(agentId: string | null | undefined): boolean {
  const d = agentId ? described.get(agentId) : undefined;
  return !d || d.loadSession || d.resumeSession;
}
