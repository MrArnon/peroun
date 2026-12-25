import type { AgentEvent } from "../agent-types";
import type { AgentHistoryEntry, HostEntry, LiveSession } from "../api";

export const HOUR = 3_600_000;
const ROOT = "/work/demo";
export const dir = (name: string) => `${ROOT}/${name}`;

export const live = (
  name: string,
  state: LiveSession["state"],
  profileId: string | null = null,
  permissionMode: string | null = "auto",
): LiveSession => ({
  key: `demo-${name}`,
  cwd: dir(name),
  resumeId: null,
  agentSessionId: `demo-session-${name}`,
  profileId,
  permissionMode,
  state,
});

export const chatTab = (name: string) => `chat:demo-${name}`;

export function history(...events: (AgentEvent | HostEntry)[]): AgentHistoryEntry[] {
  return events.map((event, n) => ({ seq: n + 1, event }));
}

export const ready = (name: string, permissionMode = "auto"): AgentEvent => ({
  kind: "ready",
  agentSessionId: `demo-${name}`,
  model: "demo-medium",
  permissionMode,
  cwd: dir(name),
  mcpServers: [],
  slashCommands: [],
});
