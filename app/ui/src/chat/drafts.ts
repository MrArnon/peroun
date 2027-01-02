import { useEffect, useState } from "react";
import { listSessions } from "../api";

export type DraftOf = { agent: string; folder: string | null; id: string | null; liveKey?: string };

/** A draft's key: the agent's session when known, else the live key for this run only. */
export function draftKeyOf({ agent, folder, id, liveKey }: DraftOf): string | null {
  if (id) return `a:${agent}|${folder ?? ""}|${id}`;
  return liveKey ? `l:${liveKey}` : null;
}

type Draft = { text: string; at: number; attachments: boolean };
type Drafts = Record<string, Draft>;
type Area = "a" | "l";

const KEY = "peroun.drafts";
const LIST = 500;
const kept: Partial<Record<Area, Drafts>> = {};
const listeners = new Set<() => void>();
const areaOf = (key: string): Area => (key[0] === "l" ? "l" : "a");
const storage = (k: Area) => (k === "l" ? sessionStorage : localStorage);

function read(k: Area): Drafts {
  const had = kept[k];
  if (had) return had;
  const got: Drafts = {};
  try {
    const raw = storage(k).getItem(KEY);
    for (const [key, d] of Object.entries<Draft>(JSON.parse(raw ?? "{}")))
      if (d?.text && d.at > Date.now() - 7 * 86_400_000) got[key] = d;
    // An empty store is read again, so what is stored there later is seen.
    if (raw) kept[k] = got;
  } catch {}
  // A session no longer listed takes its draft with it; a full page may leave some out.
  const known = Object.keys(got);
  if (k === "a" && known.length)
    listSessions({ repo: null, limit: LIST, offset: 0 }).then(
      (rows) => {
        if (!rows.length || rows.length >= LIST) return;
        const listed = new Set(
          rows.map((r) =>
            draftKeyOf({
              agent: r.agent ?? "claude-code",
              folder: r.cwd,
              id: r.agentSessionId ?? r.id,
            }),
          ),
        );
        const d = { ...read("a") };
        for (const key of known) if (!listed.has(key)) delete d[key];
        write("a", d);
      },
      () => {},
    );
  return got;
}

function write(k: Area, d: Drafts): void {
  // The 200 newest are kept.
  kept[k] = Object.fromEntries(
    Object.entries(d)
      .sort(([, x], [, y]) => y.at - x.at)
      .slice(0, 200),
  );
  try {
    storage(k).setItem(KEY, JSON.stringify(kept[k]));
  } catch {}
  for (const fn of listeners) fn();
}

/** Keeps `text` as the draft of `key`; empty or over 64 KiB, none is kept. */
function save(key: string, text = "", attachments = false): void {
  const { [key]: had, ...d } = read(areaOf(key));
  if (text && text.length <= 65_536) d[key] = { text, at: Date.now(), attachments };
  else if (!had) return;
  write(areaOf(key), d);
}

export const hasDraft = (key: string): boolean => !!read(areaOf(key))[key];

export const clearDraft = (key: string) => save(key);

export function forgetDrafts(): void {
  write("a", {});
  write("l", {});
}

export function subscribeDrafts(fn: () => void): () => void {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
}

type Box = {
  key?: string;
  get: () => string;
  /** An edit, kept as the draft. */
  set: (text: string) => void;
  /** Text the store puts in the box, which is not an edit. */
  fill: (text: string) => void;
};

/** The mounted message boxes by session key. */
export const boxes = new Map<string, Box>();

/** Fills the message box with `text` unless a draft is kept. */
export function fillUnlessDraft(draftKey: string, text: string): void {
  for (const b of boxes.values()) if (b.key === draftKey && !b.get()) b.fill(text);
}

/**
 * Keeps the box's text as the draft of `key` 500 ms after the last edit and loads a kept draft
 * into an empty box. Answers whether the loaded draft had attachments, until the next edit.
 */
export function useDraft(
  sessionKey: string,
  key: string | undefined,
  value: string,
  set: (text: string) => void,
  attached: boolean,
): boolean {
  const [lost, setLost] = useState(false);
  const [m] = useState(() => {
    const m = {
      key,
      shown: value,
      last: value,
      loaded: "",
      from: "",
      set,
      get: () => m.shown,
      fill: (text: string) => {
        m.loaded = text;
        m.set(text);
      },
    };
    return m;
  });
  m.key = key;
  m.shown = value;
  m.set = set;
  useEffect(() => {
    const from = m.from;
    m.from = key ?? "";
    if (!key) return;
    const d = read(areaOf(key))[key];
    // A kept draft of the new key wins over the one the box moves from.
    const moving = !!from && from !== key;
    if (moving) save(from);
    if (d && (moving || !m.shown)) {
      m.fill(d.text);
      setLost(d.attachments);
    } else if (moving) save(key, m.shown);
  }, [key, m]);
  useEffect(() => {
    boxes.set(sessionKey, m);
    return () => {
      boxes.delete(sessionKey);
      // A view moved to another pane mounts again at once; a closed tab's draft goes.
      setTimeout(() => {
        if (key && [...boxes.values()].every((b) => b.key !== key)) save(key);
      }, 1_000);
    };
  }, [sessionKey, key, m]);
  useEffect(() => {
    if (!key || m.last === value) return;
    m.last = value;
    if (value === m.loaded) return;
    m.loaded = "";
    setLost(false);
    const t = setTimeout(() => save(key, value, attached), 500);
    return () => clearTimeout(t);
  }, [key, value, attached, m]);
  return lost;
}
