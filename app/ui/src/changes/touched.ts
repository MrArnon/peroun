import type { ChatItem } from "../chat/reducer";

export const EDIT_TOOLS: readonly string[] = ["Write", "Edit", "MultiEdit", "NotebookEdit"];

const DRIVE = /^[A-Za-z]:/;

function toolPath(input: unknown): string | null {
  if (!input || typeof input !== "object") return null;
  const { file_path, notebook_path } = input as Record<string, unknown>;
  if (typeof file_path === "string" && file_path) return file_path;
  if (typeof notebook_path === "string" && notebook_path) return notebook_path;
  return null;
}

function segments(path: string): string[] {
  const out: string[] = [];
  for (const part of path.replace(/\\/g, "/").split("/")) {
    if (part === "" || part === ".") continue;
    if (part === ".." && out.length > 0 && out[out.length - 1] !== "..") out.pop();
    else out.push(part);
  }
  return out;
}

function relative(path: string, cwd: string): string | null {
  const absolute = path.startsWith("/") || path.startsWith("\\") || DRIVE.test(path);
  if (!absolute) {
    const rel = segments(path);
    return rel.length > 0 && rel[0] !== ".." ? rel.join("/") : null;
  }
  const base = segments(cwd);
  const own = segments(path);
  // Drive paths compare without case, as the file system does.
  const same = DRIVE.test(cwd)
    ? (a: string, b: string) => a.toLowerCase() === b.toLowerCase()
    : (a: string, b: string) => a === b;
  if (own.length <= base.length || !base.every((s, i) => same(s, own[i]))) return null;
  return own.slice(base.length).join("/");
}

export function touchedFiles(
  items: ChatItem[],
  cwd: string,
): { inside: string[]; outside: string[] } {
  const inside = new Set<string>();
  const outside = new Set<string>();
  for (const item of items) {
    if (item.kind !== "tool" || !EDIT_TOOLS.includes(item.name)) continue;
    const path = toolPath(item.input);
    if (!path) continue;
    const rel = relative(path, cwd);
    if (rel === null) outside.add(path);
    else inside.add(rel);
  }
  return { inside: [...inside].sort(), outside: [...outside].sort() };
}
