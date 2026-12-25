import { allMarks, META_KEY, putMarks, type SessionMarks } from "./session-menu/marks";

export {
  displayName,
  META_KEY,
  type SessionFilter,
  type SessionMarks,
  sessionMarks,
  useSessionMarks,
} from "./session-menu/marks";

export const MAX_MARKED = 5000;
export const MAX_NAME = 120;

const FLAGS = ["pinned", "archived", "unread"] as const;
const STRIP = /(?!\s)[\p{Cc}\u061C\u200E\u200F\u202A-\u202E\u2066-\u2069]/gu;

export function cleanName(name: string): string {
  const flat = name.replace(STRIP, "").replace(/\s+/g, " ").trim();
  return [...flat].slice(0, MAX_NAME).join("").trim();
}

// Stored entries are read as they are; every write keeps only well-formed ones.
function tidy(v: Record<string, unknown> | undefined): SessionMarks | undefined {
  if (!(v instanceof Object)) return undefined;
  const out: SessionMarks = { at: Number(v.at) || 0 };
  const name = typeof v.name === "string" && cleanName(v.name);
  if (name) out.name = name;
  for (const f of FLAGS) if (v[f] === true) out[f] = true;
  return Object.keys(out)[1] ? out : undefined;
}

export function setSessionMarks(id: string, patch: Partial<Omit<SessionMarks, "at">>): void {
  const cur = allMarks();
  const entry = tidy({ ...cur[id], ...patch, at: Date.now() });
  if (!entry && !cur[id]) return;
  const next: Record<string, SessionMarks> = {};
  for (const k in cur) {
    const m = k === id ? entry : tidy(cur[k]);
    if (m) next[k] = m;
  }
  if (entry) next[id] = entry;
  const ids = Object.keys(next);
  if (ids.length > MAX_MARKED) {
    const oldest = ids.filter((k) => !next[k].pinned).sort((a, b) => next[a].at - next[b].at);
    for (const k of oldest.slice(0, ids.length - MAX_MARKED)) delete next[k];
  }
  try {
    localStorage.setItem(META_KEY, JSON.stringify({ version: 1, sessions: next }));
  } catch {}
  putMarks(next);
}

export function markUnread(id: string): void {
  setSessionMarks(id, { unread: true });
}

export function markRead(id: string): void {
  if (allMarks()[id]?.unread) setSessionMarks(id, { unread: false });
}
