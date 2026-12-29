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
  notice: (text: string) => void;
};

export const join = (parent: string, name: string) => (parent ? `${parent}/${name}` : name);
const nameOf = (path: string) =>
  path.slice(Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\")) + 1);

// Rejects with the core's refusal, which the name field shows in place.
export async function create(c: Ctx, parent: string, name: string, kind: "file" | "folder") {
  const out = await filesCreate(c.cwd, parent, name, kind);
  if (out.kind !== "done") return false;
  c.reload();
  c.select(join(parent, name));
  if (kind === "file") c.openFile(out.to, { edit: true });
  return true;
}

export async function relocate(c: Ctx, from: string, to: string) {
  const out = await filesRename(c.cwd, from, to);
  if (out.kind !== "done") return false;
  c.onRetarget(out.from ?? fullPath(c.root, from), out.to);
  c.reload(from, to);
  c.select(to);
  return true;
}

// A move from a drag or the list says a refusal in the panel's notice.
export function move(c: Ctx, from: string, into: string) {
  relocate(c, from, join(into, nameOf(from))).catch((e) => c.notice(messageOf(e)));
}

export async function remove(c: Ctx, rel: string) {
  const path = fullPath(c.root, rel);
  const sep = sepOf(c.root);
  const held = dirtyPaths().find((p) => p === path || p.startsWith(path + sep));
  if (held) return c.notice(`${nameOf(held)} has unsaved changes; save or discard them first`);
  try {
    const out = await filesDelete(c.cwd, rel);
    if (out.kind === "done") c.reload();
  } catch (e) {
    c.notice(messageOf(e));
  }
}
