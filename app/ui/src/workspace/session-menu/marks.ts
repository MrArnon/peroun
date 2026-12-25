import { useSyncExternalStore } from "react";

export type SessionMarks = {
  name?: string;
  pinned?: boolean;
  archived?: boolean;
  unread?: boolean;
  at: number;
};
export type SessionFilter = "all" | "needsYou" | "running" | "unread" | "pinned" | "archived";
type All = Readonly<Record<string, SessionMarks>>;

export const META_KEY = "peroun.sessionMeta";

const listeners = new Set<() => void>();
let marks: All | undefined;

const load = (): All => {
  try {
    const v = JSON.parse(localStorage.getItem(META_KEY) as string);
    if (v.version === 1 && v.sessions instanceof Object) return v.sessions;
  } catch {}
  return {};
};

export const allMarks = (): All => {
  marks ??= load();
  return marks;
};

export const putMarks = (next: All) => {
  marks = next;
  for (const l of listeners) l();
};

addEventListener("storage", (e) => {
  if (e.key === META_KEY || e.key === null) putMarks(load());
});

const subscribe = (fn: () => void) => {
  listeners.add(fn);
  return () => void listeners.delete(fn);
};

export function sessionMarks(id: string): SessionMarks | undefined {
  return allMarks()[id];
}

export function useSessionMarks(): All {
  return useSyncExternalStore(subscribe, allMarks);
}

export function displayName(id: string | null | undefined, fallback: string): string {
  const name = id && allMarks()[id]?.name;
  return typeof name === "string" && name ? name : fallback;
}
