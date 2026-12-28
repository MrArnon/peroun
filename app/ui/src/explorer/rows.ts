import type { FolderEntry, StatusList } from "../api";
import {
  deletedIn,
  markFor,
  type Nested,
  type NestedAnswer,
  scopeOf,
  type TreeMark,
} from "./marks";
import { fullPath, type Model } from "./useFolders";

export type Item = {
  type: "item";
  key: string;
  rel: string;
  name: string;
  kind: FolderEntry["kind"];
  inside: boolean;
  ghost: boolean;
  depth: number;
  size: number;
  pos: number;
  parent: string | null;
  // null: never opens
  open: boolean | null;
  mark: TreeMark;
  notSaved: boolean;
  repo: boolean;
  // Why a nested repository shows no marks.
  note: string | null;
};

export type Extra = {
  type: "loading" | "error" | "note";
  key: string;
  rel: string;
  depth: number;
  text: string;
};

export type Row = Item | Extra;

type Entry = FolderEntry & { ghost: boolean };

const NO_STATUS: StatusList = { repo: false, branch: null, entries: [], truncated: false };
const NOTES = { capped: "Not checked: too many repositories", failed: "Status not available" };
const count = (n: number) => n.toLocaleString("en-US");
const lower = (e: Entry) => e.name.toLowerCase();

function byName(a: Entry, b: Entry) {
  const fa = a.kind === "folder" ? 0 : 1;
  const fb = b.kind === "folder" ? 0 : 1;
  if (fa !== fb) return fa - fb;
  const la = lower(a);
  const lb = lower(b);
  return la < lb ? -1 : la > lb ? 1 : 0;
}

export const opens = (e: { kind: FolderEntry["kind"]; inside: boolean; ghost?: boolean }) =>
  !e.ghost && (e.kind === "folder" || (e.kind === "link" && e.inside));

function walk(m: Model, nested: Nested, rel: string, depth: number, out: Row[]) {
  const level = m.levels.get(rel);
  const extra = (type: Extra["type"], text: string, key: string = type) =>
    out.push({ type, key: `${rel}\u0000${key}`, rel, depth, text });
  if (!level || level.state === "loading") return extra("loading", "Loading…");
  if (level.state === "error") return extra("error", level.message);
  const { list } = level;
  let entries: Entry[] = list.entries.map((e) => ({ ...e, ghost: false }));
  const scope = scopeOf(rel, m.status, nested);
  if (scope.status) {
    const names = new Set(list.entries.map((e) => e.name));
    const gone = deletedIn(scope.rel, scope.status).filter((n) => !names.has(n));
    if (gone.length > 0) {
      const ghosts = gone.map((name) => ({
        name,
        kind: "file" as const,
        inside: true,
        repo: false,
        ghost: true,
      }));
      entries = [...entries, ...ghosts].sort(byName);
    }
  }
  entries.forEach((e, i) => {
    const child = rel === "" ? e.name : `${rel}/${e.name}`;
    const folder = opens(e);
    const open = folder ? m.open.has(child) : null;
    out.push({
      type: "item",
      key: child,
      rel: child,
      name: e.name,
      kind: e.kind,
      inside: e.inside,
      ghost: e.ghost,
      depth,
      size: entries.length,
      pos: i + 1,
      parent: rel === "" ? null : rel,
      open,
      mark: markFor(child, e.kind !== "file", m.status ?? NO_STATUS, nested),
      notSaved: m.root !== null && m.dirty.has(fullPath(m.root, child)),
      repo: e.repo,
      note: e.repo ? noteOf(m.nested.get(child)) : null,
    });
    if (open) walk(m, nested, child, depth + 1, out);
  });
  if (list.total > list.entries.length) {
    extra("note", `${count(list.entries.length)} of ${count(list.total)} shown`, "total");
  }
  if (list.unreadable > 0) {
    const n = list.unreadable;
    extra("note", `${count(n)} ${n === 1 ? "name" : "names"} could not be shown`, "unreadable");
  }
}

const noteOf = (answer: NestedAnswer | undefined) =>
  answer === "capped" || answer === "failed" ? NOTES[answer] : null;

export function rowsOf(m: Model): Row[] {
  const roots = new Set<string>();
  for (const [rel, level] of m.levels) {
    if (level.state !== "ok") continue;
    for (const e of level.list.entries)
      if (e.repo) roots.add(rel === "" ? e.name : `${rel}/${e.name}`);
  }
  const out: Row[] = [];
  walk(m, { roots, status: m.nested }, "", 1, out);
  return out;
}
