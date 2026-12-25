import type { TranscriptSource } from "./store";

export const MAX_CLOSED = 10;

export type ClosedTab =
  | { kind: "chat"; agentSessionId: string; cwd: string; title: string }
  | { kind: "transcript"; session: TranscriptSource }
  | { kind: "changes"; key: string; cwd: string };

const closed: ClosedTab[] = [];

export function pushClosed(t: ClosedTab): void {
  if (closed.push(t) > MAX_CLOSED) closed.shift();
}

export function popClosed(): ClosedTab | null {
  return closed.pop() ?? null;
}

export function closedCount(): number {
  return closed.length;
}
