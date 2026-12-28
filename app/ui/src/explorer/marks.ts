import type { StatusEntry, StatusList, StatusMark } from "../api";

export type TreeMark = {
  letter: "M" | "A" | "D" | "R" | "T" | "U" | "!" | null;
  ignored: boolean;
  changesInside: boolean;
};

type Letter = NonNullable<TreeMark["letter"]>;

const LETTERS: Record<StatusMark, Letter> = {
  modified: "M",
  added: "A",
  deleted: "D",
  renamed: "R",
  typeChanged: "T",
};

export const WORDS: Record<Letter, string> = {
  M: "modified",
  A: "added",
  D: "deleted",
  R: "renamed",
  T: "type changed",
  U: "untracked",
  "!": "conflicted",
};

type Index = {
  exact: Map<string, StatusEntry>;
  // Folder paths ending in "/" that cover everything below them.
  ignoredDirs: Set<string>;
  untrackedDirs: Set<string>;
  changedDirs: Set<string>;
  // Folder → names of deleted files in it.
  deleted: Map<string, string[]>;
};

const indexes = new WeakMap<StatusList, Index>();

const letterOf = (e: StatusEntry): Letter | null => {
  if (e.conflicted) return "!";
  const mark = e.unstaged ?? e.staged;
  if (mark) return LETTERS[mark];
  return e.untracked ? "U" : null;
};

const parentOf = (path: string) => {
  const i = path.lastIndexOf("/");
  return i < 0 ? "" : path.slice(0, i);
};

function indexOf(status: StatusList): Index {
  let index = indexes.get(status);
  if (index) return index;
  index = {
    exact: new Map(),
    ignoredDirs: new Set(),
    untrackedDirs: new Set(),
    changedDirs: new Set(),
    deleted: new Map(),
  };
  for (const e of status.entries) {
    const dir = e.path.endsWith("/");
    const path = dir ? e.path.slice(0, -1) : e.path;
    if (dir && e.ignored) index.ignoredDirs.add(e.path);
    else if (dir && e.untracked) index.untrackedDirs.add(e.path);
    if (!dir) index.exact.set(path, e);
    if (e.ignored || !letterOf(e)) continue;
    for (let p = parentOf(path); p !== ""; p = parentOf(p)) index.changedDirs.add(p);
    if (!dir && (e.staged === "deleted" || e.unstaged === "deleted")) {
      const parent = parentOf(path);
      const names = index.deleted.get(parent) ?? [];
      names.push(path.slice(parent.length ? parent.length + 1 : 0));
      index.deleted.set(parent, names);
    }
  }
  return index;
}

const under = (rel: string, dirs: Set<string>) => {
  if (dirs.size === 0) return false;
  for (let p = rel; p !== ""; p = parentOf(p)) if (dirs.has(`${p}/`)) return true;
  return false;
};

export type NestedAnswer = StatusList | "capped" | "failed";
export type Nested = { roots: Set<string>; status: Map<string, NestedAnswer> };

const PLAIN: TreeMark = { letter: null, ignored: false, changesInside: false };

// The repository `rel` belongs to, nested ones first and the deepest of them, and `rel` within it.
export function scopeOf(rel: string, status: StatusList | null, nested?: Nested) {
  if (nested && nested.roots.size > 0) {
    for (let p = rel; p !== ""; p = parentOf(p)) {
      if (!nested.roots.has(p)) continue;
      const answer = nested.status.get(p);
      return {
        root: p,
        status: typeof answer === "object" ? answer : null,
        rel: rel === p ? "" : rel.slice(p.length + 1),
      };
    }
  }
  return { root: null, status, rel };
}

export function markFor(
  rel: string,
  folder: boolean,
  status: StatusList,
  nested?: Nested,
): TreeMark {
  const scope = scopeOf(rel, status, nested);
  if (!scope.status) return PLAIN;
  if (scope.rel === "") {
    const changed = scope.status.entries.some((e) => !e.ignored && letterOf(e));
    return { letter: null, ignored: false, changesInside: changed };
  }
  const index = indexOf(scope.status);
  const sub = scope.rel;
  const entry = index.exact.get(sub);
  const ignored = (entry?.ignored ?? false) || under(sub, index.ignoredDirs);
  if (ignored) return { letter: null, ignored, changesInside: false };
  const letter = entry ? letterOf(entry) : under(sub, index.untrackedDirs) ? "U" : null;
  return { letter, ignored, changesInside: folder && index.changedDirs.has(sub) };
}

// Deleted files git still knows in the folder `rel`.
export function deletedIn(rel: string, status: StatusList): string[] {
  return indexOf(status).deleted.get(rel) ?? [];
}
