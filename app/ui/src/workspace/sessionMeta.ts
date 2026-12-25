import { useSyncExternalStore } from "react";

export type SessionMarks = {
  name?: string;
  pinned?: boolean;
  archived?: boolean;
  unread?: boolean;
  at: number;
};
export type SessionFilter = "all" | "needsYou" | "running" | "unread" | "pinned" | "archived";

export const META_KEY = "peroun.sessionMeta";
export const MAX_MARKED = 5000;
export const MAX_NAME = 120;

type All = Readonly<Record<string, SessionMarks>>;

const FLAGS = ["pinned", "archived", "unread"] as const;
const STRIP = /(?!\s)[\p{Cc}\u061C\u200E\u200F\u202A-\u202E\u2066-\u2069]/gu;
const listeners = new Set<() => void>();
let marks: All | undefined;

export function cleanName(name: string): string {
  const flat = name.replace(STRIP, "").replace(/\s+/g, " ").trim();
  return [...flat].slice(0, MAX_NAME).join("").trim();
}

function tidy(v: Record<string, unknown> | undefined): SessionMarks | undefined {
  const out: SessionMarks = { at: Number(v?.at) || 0 };
  const name = typeof v?.name === "string" && cleanName(v.name);
  if (name) out.name = name;
  for (const f of FLAGS) if (v?.[f] === true) out[f] = true;
  return Object.keys(out)[1] ? out : undefined;
}

function load(): All {
  const out: Record<string, SessionMarks> = {};
  try {
    const v = JSON.parse(localStorage.getItem(META_KEY) as string);
    if (v.version === 1)
      for (const id in v.sessions) {
        const m = tidy(v.sessions[id]);
        if (m) out[id] = m;
      }
  } catch {}
  return out;
}

const all = (): All => {
  marks ??= load();
  return marks;
};

const emit = () => {
  for (const l of listeners) l();
};

addEventListener("storage", (e) => {
  if (e.key !== META_KEY && e.key !== null) return;
  marks = load();
  emit();
});

const subscribe = (fn: () => void) => {
  listeners.add(fn);
  return () => void listeners.delete(fn);
};

export function sessionMarks(id: string): SessionMarks | undefined {
  return all()[id];
}

export function setSessionMarks(id: string, patch: Partial<Omit<SessionMarks, "at">>): void {
  const cur = all();
  const entry = tidy({ ...cur[id], ...patch, at: Date.now() });
  if (!entry && !cur[id]) return;
  const next: Record<string, SessionMarks> = { ...cur };
  if (entry) next[id] = entry;
  else delete next[id];
  const ids = Object.keys(next);
  if (ids.length > MAX_MARKED) {
    const oldest = ids.filter((k) => !next[k].pinned).sort((a, b) => next[a].at - next[b].at);
    for (const k of oldest.slice(0, ids.length - MAX_MARKED)) delete next[k];
  }
  marks = next;
  try {
    localStorage.setItem(META_KEY, JSON.stringify({ version: 1, sessions: next }));
  } catch {}
  emit();
}

export function useSessionMarks(): All {
  return useSyncExternalStore(subscribe, all);
}

export function displayName(id: string | null | undefined, fallback: string): string {
  return (id && all()[id]?.name) || fallback;
}

export function markUnread(id: string): void {
  setSessionMarks(id, { unread: true });
}

export function markRead(id: string): void {
  if (all()[id]?.unread) setSessionMarks(id, { unread: false });
}
