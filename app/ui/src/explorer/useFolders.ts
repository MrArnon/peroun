import { useCallback, useEffect, useReducer, useRef } from "react";
import type { FolderList, StatusList } from "../api";
import { dirtyPaths, subscribeDirty } from "../editor/dirty";
import { filesList, gitStatus } from "../editor/editorApi";

export type Level =
  { state: "loading" } | { state: "error"; message: string } | { state: "ok"; list: FolderList };

export type Model = {
  root: string | null;
  levels: Map<string, Level>;
  open: Set<string>;
  status: StatusList | null;
  dirty: Set<string>;
};

const FOCUS_GAP_MS = 5_000;

export const messageOf = (e: unknown) =>
  typeof e === "string" ? e : e instanceof Error ? e.message : String(e);

const fresh = (): Model => ({
  root: null,
  levels: new Map([["", { state: "loading" }]]),
  open: new Set(),
  status: null,
  dirty: new Set(dirtyPaths()),
});

const parentOf = (rel: string) => {
  const i = rel.lastIndexOf("/");
  return i < 0 ? "" : rel.slice(0, i);
};

export function sepOf(root: string): string {
  return root.includes("\\") && !root.startsWith("/") ? "\\" : "/";
}

export function fullPath(root: string, rel: string): string {
  const sep = sepOf(root);
  const tail = sep === "/" ? rel : rel.replaceAll("/", sep);
  return root.endsWith(sep) ? root + tail : `${root}${sep}${tail}`;
}

function listed(levels: Map<string, Level>, rel: string): boolean {
  const parent = levels.get(parentOf(rel));
  if (parent?.state !== "ok") return false;
  const name = rel.slice(rel.lastIndexOf("/") + 1);
  return parent.list.entries.some((e) => e.name === name && e.kind !== "file");
}

export function useFolders(folder: string | null, visible: boolean, epoch: number) {
  const model = useRef<Model>(fresh());
  const [version, changed] = useReducer((n: number) => n + 1, 0);
  const gen = useRef(0);
  const running = useRef(false);
  const pending = useRef(false);
  const stale = useRef(false);
  const live = useRef({ folder, visible });
  live.current = { folder, visible };

  const runOnce = useCallback(async () => {
    const cwd = live.current.folder;
    if (cwd === null) return;
    const g = gen.current;
    const m = model.current;
    const rels = ["", ...m.open];
    const [lists, status] = await Promise.all([
      Promise.allSettled(rels.map((rel) => filesList(cwd, rel))),
      gitStatus(cwd).catch(() => null),
    ]);
    if (g !== gen.current) return;
    const levels = new Map<string, Level>();
    rels.forEach((rel, i) => {
      const r = lists[i];
      levels.set(
        rel,
        r.status === "fulfilled"
          ? { state: "ok", list: r.value }
          : { state: "error", message: messageOf(r.reason) },
      );
    });
    // Folders opened while the lists were read keep what they have.
    for (const rel of m.open) {
      const before = m.levels.get(rel);
      if (!levels.has(rel) && before) levels.set(rel, before);
    }
    const open = new Set<string>();
    for (const rel of [...m.open].sort((a, b) => a.split("/").length - b.split("/").length)) {
      if ((rel.includes("/") && !open.has(parentOf(rel))) || !listed(levels, rel)) {
        levels.delete(rel);
      } else open.add(rel);
    }
    const root = levels.get("");
    m.root = root?.state === "ok" ? root.list.root : m.root;
    m.levels = levels;
    m.open = open;
    m.status = status ?? null;
    changed();
  }, []);

  const refresh = useCallback(async () => {
    if (running.current) {
      pending.current = true;
      return;
    }
    running.current = true;
    try {
      do {
        pending.current = false;
        await runOnce();
      } while (pending.current);
    } finally {
      running.current = false;
    }
  }, [runOnce]);

  const request = useCallback(() => {
    if (live.current.visible) void refresh();
    else stale.current = true;
  }, [refresh]);

  const load = useCallback(async (rel: string) => {
    const cwd = live.current.folder;
    if (cwd === null) return;
    const g = gen.current;
    model.current.levels.set(rel, { state: "loading" });
    changed();
    let level: Level;
    try {
      level = { state: "ok", list: await filesList(cwd, rel) };
    } catch (e) {
      level = { state: "error", message: messageOf(e) };
    }
    if (g !== gen.current) return;
    model.current.levels.set(rel, level);
    if (rel === "" && level.state === "ok") model.current.root = level.list.root;
    changed();
  }, []);

  const setOpen = useCallback(
    (rel: string, on: boolean) => {
      const m = model.current;
      if (on === m.open.has(rel)) return;
      if (on) m.open.add(rel);
      else m.open.delete(rel);
      changed();
      const level = m.levels.get(rel);
      if (on && (!level || level.state === "error")) void load(rel);
    },
    [load],
  );

  useEffect(() => {
    gen.current += 1;
    model.current = fresh();
    changed();
    stale.current = false;
    if (folder === null) return;
    if (live.current.visible) void refresh();
    else stale.current = true;
  }, [folder, refresh]);

  const shown = useRef(visible);
  useEffect(() => {
    const was = shown.current;
    shown.current = visible;
    if (visible && (!was || stale.current)) {
      stale.current = false;
      void refresh();
    }
  }, [visible, refresh]);

  const seenEpoch = useRef(epoch);
  useEffect(() => {
    if (epoch > seenEpoch.current) request();
    seenEpoch.current = epoch;
  }, [epoch, request]);

  const focused = useRef(Number.NEGATIVE_INFINITY);
  useEffect(() => {
    if (folder === null || !visible) return;
    const onFocus = () => {
      const now = Date.now();
      if (now - focused.current < FOCUS_GAP_MS) return;
      focused.current = now;
      request();
    };
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [folder, visible, request]);

  useEffect(
    () =>
      subscribeDirty(() => {
        const m = model.current;
        const now = new Set(dirtyPaths());
        const saved = [...m.dirty].filter((p) => !now.has(p));
        m.dirty = now;
        changed();
        const root = m.root;
        if (root === null) return;
        const prefix = root.endsWith(sepOf(root)) ? root : root + sepOf(root);
        if (saved.some((p) => p.startsWith(prefix))) request();
      }),
    [request],
  );

  return { model: model.current, version, refresh: request, setOpen, retry: load };
}
