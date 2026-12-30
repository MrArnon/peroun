// What Peroun last saw of each agent's sign-in this window, for agents that cannot say themselves.
import type { AgentEvent } from "../agent-types";

export type SeenState = "signedIn" | "notSignedIn" | "signedOut" | "notChecked";

const seen = new Map<string, SeenState>();

export function noteAuth(agentId: string, event: AgentEvent): void {
  const k = event.kind;
  if (k === "ready" || k === "authRequired")
    seen.set(agentId, k === "ready" ? "signedIn" : "notSignedIn");
}

export const noteSignedOut = (agentId: string) => void seen.set(agentId, "signedOut");

export const seenState = (agentId: string): SeenState => seen.get(agentId) ?? "notChecked";
