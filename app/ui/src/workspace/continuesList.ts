import type { SessionRef } from "../agent-types";

let list: SessionRef[] = [];
const listeners = new Set<() => void>();

/** The continues queued for a plan limit's reset, as the activity report counts them. */
export function setContinues(next: SessionRef[]): void {
  list = next;
  for (const listener of listeners) listener();
}

export function continues(): SessionRef[] {
  return list;
}

export function subscribeContinues(fn: () => void): () => void {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
}
