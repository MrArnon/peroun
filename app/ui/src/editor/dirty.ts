// The unsaved editors, which the close and quit guards and Save All read.

export type EditorHandle = {
  save: () => Promise<boolean>;
  discard: () => void;
  // Why save() would answer false without trying, or null.
  blocked: () => string | null;
};

export const QUIT_EVENT = "editor://quit-requested";

const marks = new Set<string>();
const handles = new Map<string, EditorHandle>();
const parked = new Map<string, unknown>();
const listeners = new Set<() => void>();

function changed() {
  for (const listener of [...listeners]) listener();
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
