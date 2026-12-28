// Loaded after the first paint by `useTabDrag`; nothing here is needed before a drag.
import type { MouseEvent as ReactMouseEvent, RefObject } from "react";

export const DRAG_THRESHOLD_PX = 4;
export const EDGE_FRACTION = 0.25;

export type Rect = { left: number; top: number; right: number; bottom: number };
export type PaneBox = {
  paneId: number;
  pane: Rect;
  bar: Rect | null;
  tabs: { id: string; rect: Rect }[];
};
export type DropTarget =
  | { kind: "tab"; paneId: number; index: number }
  | { kind: "pane"; paneId: number }
  | { kind: "edge"; paneId: number; side: "left" | "right" };

const contains = (r: Rect, x: number, y: number) =>
  x >= r.left && x < r.right && y >= r.top && y < r.bottom;

export function dropTarget(
  x: number,
  y: number,
  boxes: PaneBox[],
  dragged: string,
  canSplit: boolean,
): DropTarget | null {
  const box = boxes.find((b) => contains(b.pane, x, y));
  if (!box) return null;
  const { paneId, pane } = box;
  if (box.bar && contains(box.bar, x, y)) {
    const index = box.tabs.filter(
      (t) => t.id !== dragged && (t.rect.left + t.rect.right) / 2 < x,
    ).length;
    return { kind: "tab", paneId, index };
  }
  if (canSplit) {
    const zone = (pane.right - pane.left) * EDGE_FRACTION;
    if (x < pane.left + zone) return { kind: "edge", paneId, side: "left" };
    if (x >= pane.right - zone) return { kind: "edge", paneId, side: "right" };
  }
  return { kind: "pane", paneId };
}

export function isNoOp(
  target: DropTarget,
  dragged: string,
  panes: { id: number; tabs: string[] }[],
): boolean {
  const home = panes.find((p) => p.tabs.includes(dragged));
  if (!home) return true;
  if (target.paneId !== home.id) return false;
  switch (target.kind) {
    case "tab":
      return target.index === home.tabs.indexOf(dragged);
    case "pane":
      return true;
    case "edge":
      return home.tabs.length === 1;
  }
}

const rectOf = (el: Element): Rect => {
  const r = el.getBoundingClientRect();
  return { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
};

export function measurePanes(root: ParentNode): PaneBox[] {
  return [...root.querySelectorAll("section[data-pane-id]")].map((section) => {
    const bar = section.querySelector("[data-pane-bar]");
    return {
      paneId: Number(section.getAttribute("data-pane-id")),
      pane: rectOf(section),
      bar: bar ? rectOf(bar) : null,
      tabs: [...section.querySelectorAll("[data-tab-id]")].map((t) => ({
        id: t.getAttribute("data-tab-id") ?? "",
        rect: rectOf(t),
      })),
    };
  });
}

export type TabDrag = {
  tabId: string;
  target: DropTarget | null;
  /** Height of the target pane's tab bar, so body markers start below it. */
  barHeight: number;
};

export type DragOptions = {
  root: RefObject<HTMLElement | null>;
  panes: () => { id: number; tabs: string[] }[];
  canSplit: () => boolean;
  onDrop: (tabId: string, target: DropTarget) => void;
  onCancel: () => void;
};

type Gesture = {
  tabId: string;
  x: number;
  y: number;
  phase: "armed" | "dragging" | "cancelled";
  boxes: PaneBox[];
  target: DropTarget | null;
  shown: boolean;
};

const sameTarget = (a: DropTarget | null, b: DropTarget | null) =>
  JSON.stringify(a) === JSON.stringify(b);

export type Gestures = {
  onTabMouseDown: (tabId: string, e: ReactMouseEvent) => void;
  dispose: () => void;
};

type Slot<T> = { current: T };

/** A mouse drag of tabs, without HTML drag and drop so it behaves the same in every webview. */
export function gestures(
  opts: RefObject<DragOptions>,
  setDrag: (drag: TabDrag | null) => void,
): Gestures {
  const gesture: Slot<Gesture | null> = { current: null };
  const detach: Slot<(() => void) | null> = { current: null };
  const swallow: Slot<(() => void) | null> = { current: null };

  const show = (g: Gesture) => {
    const box = g.boxes.find((b) => b.paneId === g.target?.paneId);
    const barHeight = box?.bar ? box.bar.bottom - box.pane.top : 0;
    setDrag({ tabId: g.tabId, target: g.target, barHeight });
  };

  // The click that ends a drag gesture lands on whatever is under the pointer; it must not act.
  const swallowNextClick = () => {
    swallow.current?.();
    const eat = (e: MouseEvent) => {
      e.preventDefault();
      e.stopPropagation();
      swallow.current?.();
    };
    const timer = window.setTimeout(() => swallow.current?.(), 0);
    window.addEventListener("click", eat, true);
    swallow.current = () => {
      window.clearTimeout(timer);
      window.removeEventListener("click", eat, true);
      swallow.current = null;
    };
  };

  const end = () => {
    detach.current?.();
    gesture.current = null;
    setDrag(null);
  };

  const cancel = (g: Gesture) => {
    g.phase = "cancelled";
    g.target = null;
    setDrag(null);
    opts.current.onCancel();
  };

  const retarget = (g: Gesture, x: number, y: number) => {
    const { panes, canSplit } = opts.current;
    const hit = dropTarget(x, y, g.boxes, g.tabId, canSplit());
    const target = hit && !isNoOp(hit, g.tabId, panes()) ? hit : null;
    if (g.shown && sameTarget(target, g.target)) return;
    g.shown = true;
    g.target = target;
    show(g);
  };

  const measure = (g: Gesture) => {
    const root = opts.current.root.current;
    g.boxes = root ? measurePanes(root) : [];
  };

  const onMove = (e: MouseEvent) => {
    const g = gesture.current;
    if (!g || g.phase === "cancelled") return;
    if (e.buttons === 0) {
      if (g.phase === "dragging") cancel(g);
      end();
      return;
    }
    if (g.phase === "armed") {
      const far =
        Math.abs(e.clientX - g.x) >= DRAG_THRESHOLD_PX ||
        Math.abs(e.clientY - g.y) >= DRAG_THRESHOLD_PX;
      if (!far) return;
      g.phase = "dragging";
      window.getSelection()?.removeAllRanges();
      measure(g);
    }
    e.preventDefault();
    retarget(g, e.clientX, e.clientY);
  };

  const onUp = () => {
    const g = gesture.current;
    if (!g) return;
    if (g.phase !== "armed") {
      swallowNextClick();
      if (g.phase === "dragging") {
        if (g.target) opts.current.onDrop(g.tabId, g.target);
        else opts.current.onCancel();
      }
    }
    end();
  };

  const onKey = (e: KeyboardEvent) => {
    const g = gesture.current;
    if (e.key !== "Escape" || g?.phase !== "dragging") return;
    e.preventDefault();
    e.stopPropagation();
    cancel(g);
  };

  const onBlur = () => {
    const g = gesture.current;
    if (g?.phase === "dragging") cancel(g);
    end();
  };

  const onResize = () => {
    const g = gesture.current;
    if (g?.phase === "dragging") measure(g);
  };

  const onTabMouseDown = (tabId: string, e: ReactMouseEvent) => {
    if (e.button !== 0 || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
    detach.current?.();
    swallow.current?.();
    gesture.current = {
      tabId,
      x: e.clientX,
      y: e.clientY,
      phase: "armed",
      boxes: [],
      target: null,
      shown: false,
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("blur", onBlur);
    window.addEventListener("resize", onResize);
    detach.current = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("blur", onBlur);
      window.removeEventListener("resize", onResize);
      detach.current = null;
    };
  };

  const dispose = () => {
    detach.current?.();
    swallow.current?.();
  };

  return { onTabMouseDown, dispose };
}
