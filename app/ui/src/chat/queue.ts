import { useSyncExternalStore } from "react";
import type { OutgoingMessage } from "./outgoing";

export const MAX_QUEUED = 10;
export type Queued = { id: string; message: OutgoingMessage };
export type QueueState = { items: Queued[]; paused: boolean };

const EMPTY: QueueState = { items: [], paused: false };
const queues = new Map<string, QueueState>();
const listeners = new Set<() => void>();

export const queueOf = (key: string): QueueState => queues.get(key) ?? EMPTY;

function put(key: string, items: Queued[], paused = queueOf(key).paused) {
  queues.set(key, { items, paused });
  for (const l of [...listeners]) l();
}

export function enqueue(key: string, message: OutgoingMessage): boolean {
  const { items } = queueOf(key);
  if (items.length >= MAX_QUEUED) return false;
  put(key, [...items, { id: crypto.randomUUID(), message }]);
  return true;
}

export function updateQueued(key: string, id: string, text: string) {
  put(
    key,
    queueOf(key).items.map((q) => (q.id === id ? { id, message: { ...q.message, text } } : q)),
  );
}

export function removeQueued(key: string, id: string): Queued | null {
  const { items } = queueOf(key);
  const found = items.find((q) => q.id === id) ?? null;
  if (found)
    put(
      key,
      items.filter((q) => q !== found),
    );
  return found;
}

export const takeNext = (key: string): Queued | null =>
  removeQueued(key, queueOf(key).items[0]?.id ?? "");

export function setPaused(key: string, paused: boolean) {
  put(key, queueOf(key).items, paused);
}

export function clearQueue(key: string): Queued[] {
  const { items } = queueOf(key);
  put(key, [], false);
  return items;
}

export function moveQueue(from: string, to: string) {
  const items = clearQueue(from);
  if (items.length) put(to, [...queueOf(to).items, ...items], true);
}

const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => {
    listeners.delete(l);
  };
};

export const useQueue = (key: string): QueueState =>
  useSyncExternalStore(subscribe, () => queueOf(key));
