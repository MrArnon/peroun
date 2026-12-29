// The unsaved editors, which the close and quit guards and Save All read.
import { listen } from "@tauri-apps/api/event";
import { editorDirty } from "../api";

export type EditorHandle = {
  // quiet: never ask a question, answer false instead.
  save: (quiet?: boolean) => Promise<boolean>;
  discard: () => void;
  // Why save() would answer false without trying, or null.
  blocked: () => string | null;
  saveAs?: () => unknown;
};

export const QUIT_EVENT = "editor://quit-requested";
export const LOST =
  "Part of Peroun could not load. Save your work with Copy text and restart Peroun.";

const marks = new Set<string>();
const handles = new Map<string, EditorHandle>();
const parked = new Map<string, unknown>();
const listeners = new Set<() => void>();
const refusals = new Set<(why: string) => void>();
let answering = 0;
let hooked = false;
// A rename's paths, kept 2 s for an editor that unmounts after its tab took the new path.
let moves: { from: string; to: string; until: number }[] = [];

const MOVED = "This file moved; it saves once it is open again";

const movedPath = (path: string, from: string, to: string): string | null =>
  path === from
    ? to
    : path.startsWith(`${from}/`) || path.startsWith(`${from}\\`)
      ? to + path.slice(from.length)
      : null;

const attempt = <T>(f: () => Promise<T>) => Promise.resolve().then(f);

// Names the files whose text a refusal keeps.
const keeping = (verb: string, paths: string[]) =>
  `${verb} stopped to keep unsaved text${paths.length ? ` in ${paths.map((p) => p.split(/[\\/]/).pop()).join(", ")}` : ""}`;

// The core holds a quit while the count is above zero, whether or not the guards have loaded.
function changed() {
  void attempt(() => editorDirty(marks.size)).catch(() => {});
  if (marks.size) hookQuit();
  for (const listener of [...listeners]) listener();
}

// A quit request nothing answers is refused, and the workspace and the editors say so.
function hookQuit() {
  if (hooked) return;
  hooked = true;
  attempt(() =>
    listen(QUIT_EVENT, () => {
      if (answering || !marks.size) return;
      const why = keeping("Quit", [...new Set([...marks, ...parked.keys()])]);
      for (const refused of [...refusals]) refused(why);
    }),
  ).catch(() => {
    hooked = false;
  });
}

// The guards answer quit requests until the returned function runs.
export function answerQuits(): () => void {
  answering++;
  let on = true;
  return () => {
    if (on) answering--;
    on = false;
  };
}

export function onQuitRefused(f: (why: string) => void): () => void {
  refusals.add(f);
  return () => {
    refusals.delete(f);
  };
}

// Without the guards: runs done, unless one of tabs is unsaved or parked; then refuses.
export function closeUnguarded(
  tabs: ({ kind: string; path?: string } | undefined)[],
  done: () => void,
  refuse: (why: string) => void,
): void {
  const kept = tabs.flatMap((t) =>
    t?.kind === "viewer" && t.path !== undefined && (marks.has(t.path) || parked.has(t.path))
      ? [t.path]
      : [],
  );
  if (kept.length) refuse(keeping("Close", kept));
  else done();
}

// path: the tab's canonical path
export function setDirty(path: string, dirty: boolean): void {
  if (dirty === marks.has(path)) return;
  if (dirty) marks.add(path);
  else marks.delete(path);
  changed();
}

export function isDirty(path: string): boolean {
  return marks.has(path);
}

// In the order they became dirty.
export function dirtyPaths(): string[] {
  return [...marks];
}

export function subscribeDirty(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function registerEditor(path: string, handle: EditorHandle): () => void {
  handles.set(path, handle);
  return () => {
    if (handles.get(path) !== handle) return;
    handles.delete(path);
    setDirty(path, false);
  };
}

export function editorFor(path: string): EditorHandle | null {
  return handles.get(path) ?? null;
}

// Every save in turn; the paths that did not save.
export async function saveEach(paths: string[] = dirtyPaths(), quiet = false): Promise<string[]> {
  const failed: string[] = [];
  for (const path of paths) {
    const handle = handles.get(path);
    const ok = handle ? await handle.save(quiet).catch(() => false) : false;
    if (!ok) failed.push(path);
  }
  return failed;
}

// Every save in turn; false on the first failure.
export async function saveAll(paths: string[] = dirtyPaths()): Promise<boolean> {
  for (const path of paths) {
    const handle = handles.get(path);
    if (!handle || !(await handle.save())) return false;
  }
  return true;
}

// The marks, handles and parked states of `from` (a file or a folder) move to `to`; call it
// before the tabs move.
export function move(from: string, to: string): void {
  const now = Date.now();
  moves = [...moves.filter((m) => m.until > now), { from, to, until: now + 2_000 }];
  for (const map of [handles, parked] as Map<string, unknown>[])
    for (const [path, value] of [...map]) {
      const next = movedPath(path, from, to);
      if (next === null) continue;
      map.delete(path);
      map.set(next, value);
    }
  const before = [...marks];
  const after = before.map((path) => movedPath(path, from, to) ?? path);
  if (after.some((path, i) => path !== before[i])) {
    marks.clear();
    for (const path of after) marks.add(path);
    changed();
  }
}

// A dirty editor that unmounts keeps its state, its mark and a handle that saves the state;
// one whose file just moved parks under the new path with a handle that refuses to save.
export function park(path: string, state: unknown, handle: EditorHandle): void {
  const now = Date.now();
  const m = [...moves]
    .reverse()
    .find((m) => m.until > now && movedPath(path, m.from, m.to) !== null);
  const at = m ? (movedPath(path, m.from, m.to) as string) : path;
  parked.set(at, state);
  handles.set(
    at,
    m ? { save: async () => false, discard: handle.discard, blocked: () => MOVED } : handle,
  );
}

export function isParked(path: string): boolean {
  return parked.has(path);
}

// Takes the parked state back, or null.
export function unpark(path: string): unknown | null {
  if (!parked.has(path)) return null;
  const state = parked.get(path);
  parked.delete(path);
  return state;
}

// Forgets state, handle and mark.
export function drop(path: string): void {
  parked.delete(path);
  handles.delete(path);
  setDirty(path, false);
}
