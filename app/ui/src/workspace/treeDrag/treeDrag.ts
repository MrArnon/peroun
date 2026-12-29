import { withMarks } from "../../changes/visible";
import { mentionText } from "../../chat/mentions/mentionToken";
import { TREE_DRAG_START_PX } from "../../releaseLimits";
import type { OpenFile } from "../../viewer/openFile";
import "./treeDrag.css";

export type DropTarget =
  | {
      el: HTMLElement;
      kind: "box";
      sessionKey: string;
      cwd?: string;
      onAttach: (paths: string[]) => void;
      onInsert: (text: string) => void;
    }
  | { el: HTMLElement; kind: "pane"; paneId: number }
  | { el: HTMLElement; kind: "terminal"; onInsert: (text: string) => void }
  | { el: HTMLElement; kind: "folder"; rel: string; onMove: (rel: string) => void };

type DragItem = { path: string; kind: "file" | "folder"; name: string };

const LABEL_OFFSET_PX = 12;
const OVER = "data-tree-over";

function relativeTo(cwd: string | undefined, path: string): string {
  const base = (cwd ?? "").replace(/[\\/]+$/, "");
  const sep = path[base.length];
  const rel = path.slice(base.length + 1);
  if (!base || !rel || !path.startsWith(base) || (sep !== "/" && sep !== "\\")) return path;
  // A backslash separator means a Windows path, where it never appears in a name.
  return sep === "\\" ? rel.replaceAll("\\", "/") : rel;
}

function action(t: DropTarget | undefined, item: DragItem, shift: boolean): string {
  if (t?.kind === "box") return shift ? "Insert as @mention" : "Attach";
  if (t?.kind === "pane") return item.kind === "file" ? "Open here" : "Folders do not open here";
  if (t?.kind === "folder") {
    const name = t.rel.slice(t.rel.lastIndexOf("/") + 1);
    return `Move to ${t.rel ? withMarks(name) : "the top folder"}`;
  }
  return t ? "Insert path" : "";
}

export function startTreeDrag(
  press: PointerEvent,
  item: DragItem,
  deps: { openFile: OpenFile; targets: () => DropTarget[] },
): void {
  const id = press.pointerId;
  let x = press.clientX;
  let y = press.clientY;
  let shift = press.shiftKey;
  let label: HTMLElement | null = null;
  let doing: HTMLElement | null = null;
  let over: DropTarget | undefined;
  const frames: [HTMLElement, string][] = [];

  const find = (): DropTarget | undefined => {
    const hit = document.elementFromPoint(x, y);
    if (!hit) return undefined;
    const all = deps.targets().filter((t) => t.el.contains(hit));
    return all.find((t) => t.kind === "box") ?? all.find((t) => t.kind === "folder") ?? all[0];
  };

  const show = () => {
    const next = find();
    if (next?.el !== over?.el) {
      over?.el.removeAttribute(OVER);
      next?.el.setAttribute(OVER, "");
    }
    over = next;
    if (!label || !doing) return;
    label.style.transform = `translate(${x + LABEL_OFFSET_PX}px, ${y + LABEL_OFFSET_PX}px)`;
    doing.textContent = action(over, item, shift);
  };

  const begin = () => {
    label = document.createElement("div");
    label.className = "tree-drag";
    label.setAttribute("role", "status");
    const name = document.createElement("strong");
    name.textContent = withMarks(item.name);
    doing = document.createElement("span");
    label.append(name, doing);
    document.body.append(label);
    for (const el of document.querySelectorAll<HTMLElement>(".pane iframe, .pane .cm-editor")) {
      frames.push([el, el.style.pointerEvents]);
      el.style.pointerEvents = "none";
    }
  };

  const end = () => {
    window.removeEventListener("pointermove", move, true);
    window.removeEventListener("pointerup", up, true);
    window.removeEventListener("pointercancel", end, true);
    window.removeEventListener("lostpointercapture", end, true);
    window.removeEventListener("keydown", key, true);
    window.removeEventListener("keyup", key, true);
    over?.el.removeAttribute(OVER);
    label?.remove();
    for (const [el, was] of frames) el.style.pointerEvents = was;
  };

  const at = (e: PointerEvent) => {
    x = e.clientX;
    y = e.clientY;
    shift = e.shiftKey;
  };

  function move(e: PointerEvent) {
    if (e.pointerId !== id) return;
    at(e);
    if (!label) {
      if (Math.hypot(x - press.clientX, y - press.clientY) < TREE_DRAG_START_PX) return;
      begin();
    }
    show();
  }

  function up(e: PointerEvent) {
    if (e.pointerId !== id) return;
    at(e);
    const dragging = label !== null;
    const t = dragging ? find() : undefined;
    end();
    if (t?.kind === "box") {
      const mention = mentionText({ path: relativeTo(t.cwd, item.path), kind: item.kind });
      if (shift) t.onInsert(`${mention} `);
      else t.onAttach([item.path]);
    } else if (t?.kind === "pane" && item.kind === "file") {
      deps.openFile(item.path, { edit: true, pane: t.paneId });
    } else if (t?.kind === "terminal") t.onInsert(item.path);
    else if (t?.kind === "folder") t.onMove(t.rel);
  }

  function key(e: KeyboardEvent) {
    if (e.key === "Escape") {
      if (label) {
        e.preventDefault();
        e.stopPropagation();
      }
      end();
      return;
    }
    shift = e.shiftKey;
    if (label) show();
  }

  window.addEventListener("pointermove", move, true);
  window.addEventListener("pointerup", up, true);
  window.addEventListener("pointercancel", end, true);
  window.addEventListener("lostpointercapture", end, true);
  window.addEventListener("keydown", key, true);
  window.addEventListener("keyup", key, true);
}
