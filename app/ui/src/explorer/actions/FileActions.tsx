import { dirtyPaths } from "../../editor/dirty";
import { filesCreate, filesDelete, filesRename } from "../../editor/editorApi";
import type { OpenFile } from "../../viewer/openFile";
import { fullPath, messageOf, sepOf } from "../useFolders";

export { MoveList } from "./MoveList";
export { NameField, nameProblem } from "./NameField";

export type Ctx = {
  cwd: string;
  root: string;
  openFile: OpenFile;
  onRetarget: (from: string, to: string) => void;
  // Reloads the shown levels; `from` and `to` carry a folder's open state to its new place.
  reload: (from?: string, to?: string) => void;
  // Selects and focuses the item at `rel` once the tree shows it.
  select: (rel: string) => void;
  open: (rel: string) => void;
  // The shown items, top to bottom.
  shown: () => string[];
  notice: (text: string) => void;
};

export const join = (parent: string, name: string) => (parent ? `${parent}/${name}` : name);
const nameOf = (path: string) =>
  path.slice(Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\")) + 1);

// Opens the folders above `rel` first, so the item is shown where it went.
function reveal(c: Ctx, rel: string) {
  for (let i = rel.indexOf("/"); i > 0; i = rel.indexOf("/", i + 1)) c.open(rel.slice(0, i));
  c.select(rel);
}

// Rejects with the core's refusal, which the name field shows in place.
export async function create(c: Ctx, parent: string, name: string, kind: "file" | "folder") {
  const out = await filesCreate(c.cwd, parent, name, kind);
  if (out.kind !== "done") return false;
  reveal(c, join(parent, name));
  c.reload();
  if (kind === "file") c.openFile(out.to, { edit: true });
  return true;
}

export async function relocate(c: Ctx, from: string, to: string) {
  const out = await filesRename(c.cwd, from, to);
  if (out.kind !== "done") return false;
  c.onRetarget(out.from ?? fullPath(c.root, from), out.to);
  reveal(c, to);
  c.reload(from, to);
  return true;
}

// A move from a drag or the list says a refusal in the panel's notice.
export function move(c: Ctx, from: string, into: string) {
  relocate(c, from, join(into, nameOf(from))).then(
    (ok) => ok || c.select(from),
    (e) => {
      c.notice(messageOf(e));
      c.select(from);
    },
  );
}

// True when the item is gone; focus then moves to the next item shown, or the one above.
export async function remove(c: Ctx, rel: string) {
  const path = fullPath(c.root, rel);
  const sep = sepOf(c.root);
  const held = dirtyPaths().find((p) => p === path || p.startsWith(path + sep));
  if (held) {
    c.notice(`${nameOf(held)} has unsaved changes; save or discard them first`);
    return false;
  }
  try {
    const out = await filesDelete(c.cwd, rel);
    if (out.kind !== "done") return false;
    const all = c.shown();
    const i = all.indexOf(rel);
    const next = all.slice(i + 1).find((r) => !r.startsWith(`${rel}/`)) ?? all[i - 1];
    if (next !== undefined) c.select(next);
    c.reload();
    return true;
  } catch (e) {
    c.notice(messageOf(e));
    return false;
  }
}
