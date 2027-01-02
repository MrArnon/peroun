import { type RefObject, useEffect, useState } from "react";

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
const kept: Partial<Record<Area, Drafts>> = {};
// While storage refuses writes, this window's drafts live only in `kept`.
const refused: Partial<Record<Area, boolean>> = {};
const listeners = new Set<() => void>();
const areaOf = (key: string): Area => (key[0] === "l" ? "l" : "a");
const storage = (k: Area) => (k === "l" ? sessionStorage : localStorage);

function load(k: Area): { got: Drafts; raw: string | null } {
  const got: Drafts = {};
  let raw: string | null = null;
  try {
    raw = storage(k).getItem(KEY);
    for (const [key, d] of Object.entries<Draft>(JSON.parse(raw ?? "{}")))
      if (d?.text && d.at > Date.now() - 7 * 86_400_000) got[key] = d;
  } catch {}
  return { got, raw };
}

function read(k: Area): Drafts {
  const had = kept[k];
  if (had) return had;
  const { got, raw } = load(k);
  // An empty store is read again, so what is stored there later is seen.
  if (raw) kept[k] = got;
  // A session no longer listed takes its draft with it.
  const known = Object.keys(got);
  if (k === "a" && known.length)
    import("./draftsPrune").then(
      (p) => p.prune(known, save),
      () => {},
    );
  return got;
}

/** Replaces the drafts of one area. */
export function writeDrafts(k: Area, d: Drafts): void {
  // The 200 newest are kept.
  kept[k] = Object.fromEntries(
    Object.entries(d)
      .sort(([, x], [, y]) => y.at - x.at)
      .slice(0, 200),
  );
  try {
    storage(k).setItem(KEY, JSON.stringify(kept[k]));
    refused[k] = false;
  } catch {
    refused[k] = true;
  }
  changed();
}

function changed(): void {
  for (const fn of listeners) fn();
}

/** Keeps `text` as the draft of `key`; empty or over 64 KiB, none is kept. */
function save(key: string, text = "", attachments = false): void {
  const k = areaOf(key);
  // Another window may have written since this one read, so only this key is merged in.
  const stored = load(k).got;
  const { [key]: had, ...d } = refused[k] ? { ...stored, ...kept[k] } : stored;
  if (text && new Blob([text]).size <= 65_536) d[key] = { text, at: Date.now(), attachments };
  else if (!had && !kept[k]?.[key]) return;
  writeDrafts(k, d);
}

export const hasDraft = (key: string): boolean => !!read(areaOf(key))[key];

export const clearDraft = (key: string) => save(key);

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
  /** Text the store puts in the box, which is not an edit; `select` selects it once shown. */
  fill: (text: string, select?: boolean) => void;
  /** The session ended. */
  off?: boolean;
};

/** The mounted message boxes by session key. */
export const boxes = new Map<string, Box>();

const pending = new Map<string, { text: string; at: number }>();

/** Fills the message box with `text` unless a draft is kept; a box not yet shown is filled when it mounts. */
export function fillUnlessDraft(draftKey: string, text: string): void {
  let found = false;
  for (const b of boxes.values())
    if (b.key === draftKey) {
      found = true;
      if (!b.get()) b.fill(text, true);
    }
  if (!found) pending.set(draftKey, { text, at: Date.now() });
}

function takePending(key: string): string | undefined {
  const p = pending.get(key);
  pending.delete(key);
  return p && p.at > Date.now() - 30_000 ? p.text : undefined;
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
  off: boolean,
  el?: RefObject<HTMLTextAreaElement | null>,
): boolean {
  const [lost, setLost] = useState(false);
  const [m] = useState(() => {
    const m = {
      key,
      shown: value,
      last: value,
      loaded: "",
      select: false,
      from: "",
      off,
      set,
      get: () => m.shown,
      fill: (text: string, select = false) => {
        m.loaded = text;
        m.select = select;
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
    const fill = takePending(key);
    // A kept draft of the new key wins over the one the box moves from.
    const moving = !!from && from !== key;
    if (d && (moving || !m.shown)) {
      m.fill(d.text);
      setLost(d.attachments);
    } else if (fill !== undefined && !m.shown) m.fill(fill, true);
    else if (moving) save(key, m.shown, read(areaOf(from))[from]?.attachments);
    if (moving) save(from);
  }, [key, m]);
  useEffect(() => {
    m.off = off;
    boxes.set(sessionKey, m);
    changed();
    return () => {
      boxes.delete(sessionKey);
      changed();
      // A view moved to another pane mounts again at once; a closed tab's draft goes.
      setTimeout(() => {
        if (key && [...boxes.values()].every((b) => b.key !== key)) save(key);
      }, 1_000);
    };
  }, [sessionKey, key, m, off]);
  useEffect(() => {
    if (!m.select || value !== m.loaded) return;
    m.select = false;
    el?.current?.focus();
    el?.current?.select();
  }, [value, m, el]);
  useEffect(() => {
    if (!key || m.last === value) return;
    m.last = value;
    // An emptied box is saved too, which drops the kept draft.
    if (value && value === m.loaded) return;
    m.loaded = "";
    setLost(false);
    const t = setTimeout(() => save(key, value, attached), 500);
    return () => clearTimeout(t);
  }, [key, value, attached, m]);
  return lost;
}
