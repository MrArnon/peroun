import { useSyncExternalStore } from "react";
import type { Attachment } from "../../agent-types";

export const MAX_ATTACHMENTS = 10;

const NONE: Attachment[] = [];
const store = new Map<string, Attachment[]>();
const clears = new Map<string, number>();
const listeners = new Set<() => void>();

const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => {
    listeners.delete(l);
  };
};

export function pendingAttachments(key: string): Attachment[] {
  return store.get(key) ?? NONE;
}

export function setPendingAttachments(key: string, list: Attachment[]): void {
  if (list.length) store.set(key, list);
  else store.delete(key);
  for (const l of listeners) l();
}

export function clearPendingAttachments(key: string): void {
  clears.set(key, clearCount(key) + 1);
  setPendingAttachments(key, NONE);
}

/** Changes on every clear, so an add that finishes later can tell its message is gone. */
export const clearCount = (key: string) => clears.get(key) ?? 0;

export function usePendingAttachments(key: string): [Attachment[], (l: Attachment[]) => void] {
  const list = useSyncExternalStore(subscribe, () => pendingAttachments(key));
  return [list, (l) => setPendingAttachments(key, l)];
}
