import { createContext } from "react";
import type { AgentInfo } from "../api";
import "./agents.css";

export type Agents = {
  list: readonly AgentInfo[];
  /** The agent of a live session, by its key or agent session id; none for the default agent. */
  of(id: string | null | undefined): string | undefined;
};

export const AgentsContext = createContext<Agents>({ list: [], of: () => undefined });

export const agentName = (list: readonly AgentInfo[], id: string) =>
  list.find((a) => a.id === id)?.name ?? null;

// Hidden and bidirectional characters show as marks, so text from an agent cannot disguise itself.
const HIDDEN = /[\p{Cc}\p{Cf}\p{Default_Ignorable_Code_Point}\p{Zl}\p{Zp}]/gu;
const mark = (c: string) =>
  `<U+${(c.codePointAt(0) ?? 0).toString(16).toUpperCase().padStart(4, "0")}>`;
export const withMarks = (text: string) => text.replace(HIDDEN, mark);

export function AgentBadge({ agentId, name }: { agentId: string; name: string | null }) {
  return (
    <code className="agent-badge" title="Agent">
      {withMarks(name ?? agentId)}
    </code>
  );
}
