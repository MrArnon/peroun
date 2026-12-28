import { useSyncExternalStore } from "react";

// For the window: repository folder + "\0" + path in it, to the fingerprints accepted.
const marks = new Map<string, Set<string>>();
const listeners = new Set<() => void>();
let version = 0;

export const acceptKey = (repo: { cwd: string; path: string } | null | undefined) =>
  repo ? `${repo.cwd}\0${repo.path}` : null;

export const isAccepted = (key: string | null, fingerprint: string) =>
  key != null && (marks.get(key)?.has(fingerprint) ?? false);

export function setAccepted(key: string | null, fingerprints: string[], on: boolean) {
  if (key == null) return;
  const set = marks.get(key) ?? new Set<string>();
  for (const f of fingerprints) {
    if (on) set.add(f);
    else set.delete(f);
  }
  if (set.size > 0) marks.set(key, set);
  else marks.delete(key);
  version++;
  for (const l of listeners) l();
}

const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => {
    listeners.delete(l);
  };
};

/** Re-renders on any accept or undo. */
export const useAccepts = () => useSyncExternalStore(subscribe, () => version);
