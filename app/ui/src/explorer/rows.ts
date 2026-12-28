import type { FolderEntry } from "../api";
import { deletedIn, markFor, type TreeMark } from "./marks";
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

const PLAIN: TreeMark = { letter: null, ignored: false, changesInside: false };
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

function walk(m: Model, rel: string, depth: number, out: Row[]) {
  const level = m.levels.get(rel);
  const extra = (type: Extra["type"], text: string, key: string = type) =>
    out.push({ type, key: `${rel}\u0000${key}`, rel, depth, text });
  if (!level || level.state === "loading") return extra("loading", "Loading…");
  if (level.state === "error") return extra("error", level.message);
  const { list } = level;
  let entries: Entry[] = list.entries.map((e) => ({ ...e, ghost: false }));
  if (m.status) {
    const names = new Set(list.entries.map((e) => e.name));
    const gone = deletedIn(rel, m.status).filter((n) => !names.has(n));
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
      mark: m.status ? markFor(child, e.kind !== "file", m.status) : PLAIN,
      notSaved: m.root !== null && m.dirty.has(fullPath(m.root, child)),
    });
    if (open) walk(m, child, depth + 1, out);
  });
  if (list.total > list.entries.length) {
    extra("note", `${count(list.entries.length)} of ${count(list.total)} shown`, "total");
  }
  if (list.unreadable > 0) {
    const n = list.unreadable;
    extra("note", `${count(n)} ${n === 1 ? "name" : "names"} could not be shown`, "unreadable");
  }
}

export function rowsOf(m: Model): Row[] {
  const out: Row[] = [];
  walk(m, "", 1, out);
  return out;
}
