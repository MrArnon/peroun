import { useCallback, useEffect, useReducer, useRef } from "react";
import type { FolderList, StatusList } from "../api";
import { dirtyPaths, subscribeDirty } from "../editor/dirty";
import { filesList, gitStatus } from "../editor/editorApi";
import { NESTED_REPOS_MAX } from "../releaseLimits";
import { onRepoChanged } from "../workspace/repoSignal";
import type { NestedAnswer } from "./marks";

export type Level =
  { state: "loading" } | { state: "error"; message: string } | { state: "ok"; list: FolderList };

export type Model = {
  root: string | null;
  levels: Map<string, Level>;
  open: Set<string>;
  status: StatusList | null;
  // Nested repositories asked, in the order they were first expanded, and their answers.
  asked: Set<string>;
  nested: Map<string, NestedAnswer>;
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
  asked: new Set(),
  nested: new Map(),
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

function entryOf(levels: Map<string, Level>, rel: string) {
  const parent = levels.get(parentOf(rel));
  if (parent?.state !== "ok") return undefined;
  const name = rel.slice(rel.lastIndexOf("/") + 1);
  return parent.list.entries.find((e) => e.name === name);
}

const listed = (levels: Map<string, Level>, rel: string) => {
  const kind = entryOf(levels, rel)?.kind;
  return kind !== undefined && kind !== "file";
};

const nestedStatus = (root: string, rel: string): Promise<NestedAnswer> =>
  gitStatus(fullPath(root, rel)).catch(() => "failed" as const);

export function useFolders(folder: string | null, visible: boolean, epoch: number) {
  const model = useRef<Model>(fresh());
  const [version, changed] = useReducer((n: number) => n + 1, 0);
  const gen = useRef(0);
  const running = useRef(false);
  const pending = useRef(false);
  const stale = useRef(false);
  const asking = useRef(new Set<string>());
  const live = useRef({ folder, visible });
  live.current = { folder, visible };

  const runOnce = useCallback(async () => {
    const cwd = live.current.folder;
    if (cwd === null) return;
    const g = gen.current;
    const m = model.current;
    const rels = ["", ...m.open];
    const repos = [...m.asked].filter((rel) => m.open.has(rel) && !asking.current.has(rel));
    const base = m.root ?? cwd;
    const [lists, status, answers] = await Promise.all([
      Promise.allSettled(rels.map((rel) => filesList(cwd, rel))),
      gitStatus(cwd).catch(() => null),
      Promise.all(repos.map((rel) => nestedStatus(base, rel))),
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
    for (const [i, rel] of repos.entries()) m.nested.set(rel, answers[i]);
    for (const rel of m.asked) if (!m.open.has(rel)) m.nested.delete(rel);
    changed();
  }, []);

  const ask = useCallback(async (rel: string) => {
    const cwd = live.current.folder;
    const m = model.current;
    if (cwd === null || asking.current.has(rel)) return;
    if (!m.asked.has(rel)) {
      if (m.asked.size >= NESTED_REPOS_MAX) {
        m.nested.set(rel, "capped");
        return;
      }
      m.asked.add(rel);
    }
    const g = gen.current;
    const flying = asking.current;
    flying.add(rel);
    const answer = await nestedStatus(m.root ?? cwd, rel);
    flying.delete(rel);
    if (g !== gen.current) return;
    model.current.nested.set(rel, answer);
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
      const known = m.nested.get(rel);
      if (on && (known === undefined || known === "failed") && entryOf(m.levels, rel)?.repo) {
        void ask(rel);
      }
      changed();
      const level = m.levels.get(rel);
      if (on && (!level || level.state === "error")) void load(rel);
    },
    [load, ask],
  );

  // A renamed or moved folder stays open at its new place.
  const carry = useCallback((from: string, to: string) => {
    const m = model.current;
    m.open = new Set(
      [...m.open].map((rel) =>
        rel === from || rel.startsWith(`${from}/`) ? to + rel.slice(from.length) : rel,
      ),
    );
  }, []);

  useEffect(() => {
    gen.current += 1;
    asking.current = new Set();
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

  useEffect(
    () => (folder === null ? undefined : onRepoChanged(folder, request)),
    [folder, request],
  );

  return { model: model.current, version, refresh: request, setOpen, retry: load, carry };
}
