import { createContext } from "react";
import type { AgentInfo } from "../api";
import { withMarks } from "../changes/visible";
import "./agents.css";

export type Agents = {
  list: readonly AgentInfo[];
  /** The agent of a live session, by its key or agent session id; none for the default agent. */
  of(id: string | null | undefined): string | undefined;
};

export const AgentsContext = createContext<Agents>({ list: [], of: () => undefined });

export { withMarks };

export const agentName = (list: readonly AgentInfo[], id: string) =>
  list.find((a) => a.id === id)?.name ?? null;

export function AgentBadge({ agentId, name }: { agentId: string; name: string | null }) {
  return (
    <code className="agent-badge" title="Agent">
      {withMarks(name ?? agentId)}
    </code>
  );
}
