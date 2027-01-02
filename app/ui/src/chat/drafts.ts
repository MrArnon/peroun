import { useEffect, useRef, useState } from "react";
import { listSessions } from "../api";

export type DraftOf = { agent: string; folder: string | null; id: string | null; liveKey?: string };

/** A draft's key: the agent's session when known, else the live key for this run only. */
export function draftKeyOf({ agent, folder, id, liveKey }: DraftOf): string | null {
  if (id) return `a:${agent}|${folder ?? ""}|${id}`;
  return liveKey ? `l:${liveKey}` : null;
}

type Draft = { text: string; at: number; attachments: boolean };
type Drafts = Record<string, Draft>;

const KEY = "peroun.drafts";
const WEEK = 7 * 86_400_000;
const LIST = 500;
const kept: Partial<Record<"a" | "l", Drafts>> = {};
const listeners = new Set<() => void>();
const live = (key: string) => (key[0] === "l" ? "l" : "a");
const area = (k: "a" | "l") => (k === "l" ? sessionStorage : localStorage);

function read(k: "a" | "l"): Drafts {
  let got = kept[k];
  if (got) return got;
  got = {};
  try {
    for (const [key, d] of Object.entries<Draft>(JSON.parse(area(k).getItem(KEY) ?? "{}")))
      if (d?.text && d.at > Date.now() - WEEK) got[key] = d;
  } catch {}
  kept[k] = got;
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
        const d = read("a");
        for (const key of known) if (!listed.has(key)) delete d[key];
        write("a", d);
      },
      () => {},
    );
  return got;
}

function write(k: "a" | "l", d: Drafts): void {
  // At most 200 drafts, the newest kept.
  kept[k] = Object.fromEntries(
    Object.entries(d)
      .sort(([, x], [, y]) => y.at - x.at)
      .slice(0, 200),
  );
  try {
    area(k).setItem(KEY, JSON.stringify(kept[k]));
  } catch {}
  for (const fn of listeners) fn();
}

/** Keeps `text` as the draft of `key`; empty or over 64 KiB, none is kept. */
function save(key: string, text: string, attachments: boolean): void {
  const d = { ...read(live(key)) };
  delete d[key];
  if (text && text.length <= 65_536) d[key] = { text, at: Date.now(), attachments };
  write(live(key), d);
}

const draftOf = (key: string): Draft | undefined => read(live(key))[key];

// Another window's drafts are read again.
addEventListener("storage", (e) => {
  if (e.key !== null && e.key !== KEY) return;
  delete kept.a;
  delete kept.l;
  for (const fn of listeners) fn();
});

export const hasDraft = (key: string): boolean => !!draftOf(key);

export const clearDraft = (key: string) => draftOf(key) && save(key, "", false);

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
  fill: (text: string) => void;
};

/** The mounted message boxes by session key. */
export const boxes = new Map<string, Box>();
const fills = new Map<string, string>();

/** Fills the message box with `text` unless a draft is kept. */
export function fillUnlessDraft(draftKey: string, text: string): void {
  const box = [...boxes.values()].find((b) => b.key === draftKey);
  if (!box) fills.set(draftKey, text);
  else if (!box.get()) box.fill(text);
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
  const shown = useRef(value);
  shown.current = value;
  const setter = useRef(set);
  setter.current = set;
  // Text the store put in the box, which is not an edit.
  const loaded = useRef<string | null>(null);
  const was = useRef<string | undefined>(undefined);
  const last = useRef({ value, attached });
  const [box] = useState<Box>(() => ({
    get: () => shown.current,
    set: (text) => setter.current(text),
    fill: (text) => {
      loaded.current = text;
      setter.current(text);
    },
  }));
  useEffect(() => {
    const from = was.current;
    was.current = key;
    if (!key) return;
    const d = draftOf(key);
    // A kept draft of the new key wins over the one the box moves from.
    const moving = !!from && from !== key;
    if (moving) clearDraft(from);
    if (d && (moving || !shown.current)) {
      box.fill(d.text);
      setLost(d.attachments);
    } else if (moving && shown.current) save(key, shown.current, false);
    else if (!shown.current && fills.has(key)) box.fill(fills.get(key) ?? "");
    fills.delete(key);
  }, [key, box]);
  useEffect(() => {
    boxes.set(sessionKey, { ...box, key });
    return () => {
      boxes.delete(sessionKey);
      // A view moved to another pane mounts again at once; a closed tab's draft goes.
      setTimeout(() => {
        if (key && ![...boxes.values()].some((b) => b.key === key)) clearDraft(key);
      }, 1_000);
    };
  }, [sessionKey, key, box]);
  useEffect(() => {
    const before = last.current;
    last.current = { value, attached };
    if (!key || (before.value === value && before.attached === attached)) return;
    if (value === loaded.current) return;
    loaded.current = null;
    setLost(false);
    const t = setTimeout(() => save(key, value, attached), 500);
    return () => clearTimeout(t);
  }, [key, value, attached]);
  return lost;
}
