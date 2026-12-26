// Workspace parts that load after the first paint: unsaved-file guards, saving and side opens.
import { listen } from "@tauri-apps/api/event";
import { useEffect } from "react";
import { editorDirty, editorExit } from "../api";
import {
  dirtyPaths,
  editorFor,
  isDirty,
  QUIT_EVENT,
  saveAll,
  subscribeDirty,
} from "../editor/dirty";
import { lazyPart } from "../ui/lazyPart";
import { type Action, type Tab, viewerTabId, type WorkspaceState } from "./store";

export { drop } from "../editor/dirty";

// The files a guard asks about, and what runs once they are saved or discarded.
export type Unsaved = { paths: string[]; done: () => void };

type GuardProps = Parameters<typeof import("./UnsavedDialog").UnsavedGuard>[0] & {
  onError: (message: string) => void;
};

export const UnsavedGuard = lazyPart<GuardProps>(
  () => import("./UnsavedDialog").then((m) => m.UnsavedGuard),
  ({ onClose, onError }) => {
    useEffect(() => {
      onError("Could not ask about unsaved changes");
      onClose();
    });
    return null;
  },
);

const attempt = <T>(f: () => Promise<T>) => Promise.resolve().then(f);

// Runs done at once unless some of paths are unsaved; then asks about those.
function guardPaths(paths: string[], done: () => void, ask: (u: Unsaved) => void): void {
  const marked = paths.filter(isDirty);
  if (marked.length) ask({ paths: marked, done });
  else done();
}

export const guard = (tabs: (Tab | undefined)[], done: () => void, ask: (u: Unsaved) => void) =>
  guardPaths(
    tabs.flatMap((t) => (t?.kind === "viewer" ? [t.path] : [])),
    done,
    ask,
  );

// Saves the file, or every unsaved file when path is null.
export const save = (path: string | null) =>
  void (path === null ? saveAll() : (editorFor(path)?.save() ?? Promise.resolve())).catch(() => {});

// Reports each new count of unsaved files to the core and asks about them when it wants to quit.
export function watchEdits(ask: (u: Unsaved) => void): () => void {
  // The dirty set only notifies on a change, so each report is a new count.
  const report = () => void attempt(() => editorDirty(dirtyPaths().length)).catch(() => {});
  report();
  const stop = subscribeDirty(report);
  const off = attempt(() =>
    listen(QUIT_EVENT, () =>
      guardPaths(dirtyPaths(), () => void attempt(editorExit).catch(() => {}), ask),
    ),
  ).catch(() => () => {});
  return () => {
    stop();
    void off.then((f) => f()).catch(() => {});
  };
}

type Open = Extract<Action, { type: "openViewer" }>;

// Opens a new file in the pane after the one it came from (else the one before), or splits.
export function beside(s: WorkspaceState, a: Open): Action[] {
  const open = { ...a, side: false };
  const id = viewerTabId(a.path);
  if (s.tabs.some((t) => t.id === id)) return [open];
  const panes = s.panes;
  const from = a.paneId ?? panes.find((p) => p.tabs.includes(a.afterTabId ?? ""))?.id;
  const at = Math.max(
    0,
    panes.findIndex((p) => p.id === (from ?? s.focus)),
  );
  const next = panes[at + 1] ?? panes[at - 1];
  if (next) return [{ ...open, paneId: next.id, afterTabId: next.active ?? undefined }];
  const paneId = panes[at].id;
  return [
    { ...open, paneId, afterTabId: undefined },
    { type: "splitWithTab", tabId: id, paneId, side: "right" },
  ];
}
