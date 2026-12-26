// The unsaved editors, which the close and quit guards and Save All read.
import { listen } from "@tauri-apps/api/event";
import { editorDirty } from "../api";

export type EditorHandle = {
  // quiet: never ask a question, answer false instead.
  save: (quiet?: boolean) => Promise<boolean>;
  discard: () => void;
  // Why save() would answer false without trying, or null.
  blocked: () => string | null;
};

export const QUIT_EVENT = "editor://quit-requested";

const marks = new Set<string>();
const handles = new Map<string, EditorHandle>();
const parked = new Map<string, unknown>();
const listeners = new Set<() => void>();
const refusals = new Set<() => void>();
let answering = 0;
let hooked = false;

const attempt = <T>(f: () => Promise<T>) => Promise.resolve().then(f);

// The core holds a quit while the count is above zero, whether or not the guards have loaded.
function changed() {
  void attempt(() => editorDirty(marks.size)).catch(() => {});
  if (marks.size) hookQuit();
  for (const listener of [...listeners]) listener();
}

// A quit request nothing answers is refused, and the editors say so.
function hookQuit() {
  if (hooked) return;
  hooked = true;
  attempt(() =>
    listen(QUIT_EVENT, () => {
      if (answering || !marks.size) return;
      for (const refused of [...refusals]) refused();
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

export function onQuitRefused(f: () => void): () => void {
  refusals.add(f);
  return () => {
    refusals.delete(f);
  };
}

// Without the guards: runs done, unless one of tabs is unsaved; then refuses.
export function closeUnguarded(
  tabs: ({ kind: string; path?: string } | undefined)[],
  done: () => void,
  refuse: (why: string) => void,
): void {
  if (tabs.some((t) => t?.kind === "viewer" && t.path !== undefined && marks.has(t.path)))
    refuse("Could not check for unsaved changes; save the file, then close it");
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

// A dirty editor that unmounts keeps its state, its mark and a handle that saves the state.
export function park(path: string, state: unknown, handle: EditorHandle): void {
  parked.set(path, state);
  handles.set(path, handle);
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
