import { useSyncExternalStore } from "react";

export const COLLAPSED_KEY = "peroun.collapsedGroups";
export const HIDDEN_KEY = "peroun.hiddenGroups";
export const EXPANDED_KEY = "peroun.expandedGroups";
export const COLLAPSE_DEFAULT_KEY = "peroun.collapseGroupsByDefault";
export const HIDDEN_SESSIONS_KEY = "peroun.hiddenSessions";

const EMPTY: readonly string[] = [];
const listeners = new Set<() => void>();
const cache = new Map<string, { raw: string | null; list: readonly string[] }>();

function parse(raw: string | null): readonly string[] {
  if (raw === null) return EMPTY;
  try {
    const v: unknown = JSON.parse(raw);
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : EMPTY;
  } catch {
    return EMPTY;
  }
}

function read(key: string): readonly string[] {
  let raw: string | null = null;
  try {
    raw = localStorage.getItem(key);
  } catch {}
  const hit = cache.get(key);
  if (hit && hit.raw === raw) return hit.list;
  const list = parse(raw);
  cache.set(key, { raw, list });
  return list;
}

function write(key: string, list: readonly string[]): boolean {
  let stored = true;
  try {
    localStorage.setItem(key, JSON.stringify(list));
  } catch {
    stored = false;
  }
  for (const l of listeners) l();
  return stored;
}

function subscribe(fn: () => void) {
  listeners.add(fn);
  window.addEventListener("storage", fn);
  return () => {
    listeners.delete(fn);
    window.removeEventListener("storage", fn);
  };
}

export function useGroupList(key: string) {
  const list = useSyncExternalStore(subscribe, () => read(key));
  return {
    list,
    /** add and remove return false when the list did not change, for example when storing failed. */
    add: (label: string): boolean => {
      const cur = read(key);
      return !cur.includes(label) && write(key, [...cur, label]);
    },
    remove: (label: string): boolean => {
      const cur = read(key);
      return (
        cur.includes(label) &&
        write(
          key,
          cur.filter((l) => l !== label),
        )
      );
    },
  };
}

export function collapseByDefault(): boolean {
  try {
    return localStorage.getItem(COLLAPSE_DEFAULT_KEY) !== "false";
  } catch {
    return true;
  }
}

export function setCollapseByDefault(on: boolean): void {
  try {
    localStorage.setItem(COLLAPSE_DEFAULT_KEY, on ? "true" : "false");
  } catch {}
  for (const l of listeners) l();
}

export function useCollapseByDefault(): boolean {
  return useSyncExternalStore(subscribe, collapseByDefault);
}

export type GroupPrefs = {
  collapseByDefault: boolean;
  collapsed: readonly string[];
  expanded: readonly string[];
  /** Collapsed until opened whatever the setting says; only the expanded list applies. */
  startsCollapsed?: boolean;
};

export function isGroupCollapsed(key: string, prefs: GroupPrefs): boolean {
  return prefs.collapseByDefault || prefs.startsCollapsed
    ? !prefs.expanded.includes(key)
    : prefs.collapsed.includes(key);
}
