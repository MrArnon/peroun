import { useSyncExternalStore } from "react";
import type { Attachment } from "../../agent-types";

export const MAX_ATTACHMENTS = 10;

const NONE: Attachment[] = [];
const store = new Map<string, Attachment[]>();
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
  setPendingAttachments(key, NONE);
}

export function usePendingAttachments(key: string): [Attachment[], (l: Attachment[]) => void] {
  const list = useSyncExternalStore(subscribe, () => pendingAttachments(key));
  return [list, (l) => setPendingAttachments(key, l)];
}
