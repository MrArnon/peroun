import { type ReactNode, useId, useRef, useSyncExternalStore } from "react";

export const FOLD_IDS = [
  "appearance",
  "sessions",
  "chat",
  "notifications",
  "connections",
  "viewers",
  "languages",
  "agents",
] as const;
export type FoldId = (typeof FOLD_IDS)[number];

const KEY = "peroun.settingsFolded";
const EMPTY: readonly string[] = [];
const listeners = new Set<() => void>();
// A refused write folds this window only, until another window writes.
let overlay: readonly string[] | null = null;
let cache: { raw: string | null; list: readonly string[] } | null = null;

function parse(raw: string | null): readonly string[] {
  try {
    const v: unknown = raw === null ? null : JSON.parse(raw);
    if (!Array.isArray(v)) return EMPTY;
    return v.filter((x, i) => (FOLD_IDS as readonly unknown[]).includes(x) && v.indexOf(x) === i);
  } catch {
    return EMPTY;
  }
}

function read(): readonly string[] {
  if (overlay) return overlay;
  let raw: string | null = null;
  try {
    raw = localStorage.getItem(KEY);
  } catch {}
  if (cache?.raw !== raw) cache = { raw, list: parse(raw) };
  return cache.list;
}

function write(list: readonly string[]) {
  try {
    localStorage.setItem(KEY, JSON.stringify(list));
    overlay = null;
  } catch {
    overlay = list;
  }
  for (const l of listeners) l();
}

function onStorage(e: StorageEvent) {
  if (e.key !== null && e.key !== KEY) return;
  overlay = null;
  for (const l of listeners) l();
}

// Heard while no Settings view is open too, so a stale overlay never outlives another window's write.
window.addEventListener("storage", onStorage);

function subscribe(fn: () => void) {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
}

/** Opens one category, leaving the others as they are. */
export function unfoldSetting(id: FoldId): void {
  const cur = read();
  if (cur.includes(id)) write(cur.filter((x) => x !== id));
}

export function useSettingsFolds() {
  const folded = useSyncExternalStore(subscribe, read);
  const all = FOLD_IDS.every((id) => folded.includes(id));
  return {
    isFolded: (id: FoldId) => folded.includes(id),
    toggle: (id: FoldId) => {
      const cur = read();
      write(cur.includes(id) ? cur.filter((x) => x !== id) : [...cur, id]);
    },
    all,
    foldAll: () => write(all ? [] : [...FOLD_IDS]),
  };
}

export function SettingsFold(props: {
  title: string;
  folded: boolean;
  onToggle: () => void;
  children: ReactNode;
}) {
  const uid = useId();
  // Opened once, the content stays mounted so a sign-in or a form in it survives a fold.
  const opened = useRef(false);
  if (!props.folded) opened.current = true;
  return (
    // biome-ignore lint/a11y/useSemanticElements: a group, as the session list's groups
    <section role="group" className="settings-section" aria-labelledby={`${uid}h`}>
      <h3 id={`${uid}h`}>
        <button
          type="button"
          className="settings-fold-toggle"
          aria-expanded={!props.folded}
          aria-controls={`${uid}b`}
          onClick={props.onToggle}
        >
          {props.title}
        </button>
      </h3>
      <div id={`${uid}b`} hidden={props.folded}>
        {opened.current && props.children}
      </div>
    </section>
  );
}
