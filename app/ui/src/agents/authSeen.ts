// What Peroun last saw of each agent's sign-in, for agents that cannot say themselves.
import type { AgentEvent } from "../agent-types";

export type SeenState = "signedIn" | "notSignedIn" | "signedOut" | "notChecked";

export function noteAuth(_agentId: string, _event: AgentEvent): void {}

export function seenState(_agentId: string): SeenState {
  return "notChecked";
}
