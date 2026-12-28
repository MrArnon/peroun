import {
  type KeyboardEvent,
  type PointerEvent,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import type { Outline as OutlineData, OutlineItem } from "./outline.ts";

const MIN = 160;
const MAX = 480;
const DEFAULT_WIDTH = 240;
const STEP = 16;
// Session storage belongs to one window, so each window keeps its own width.
const WIDTH_KEY = "peroun.pdfOutlineWidth";

const clamp = (w: number) => Math.min(MAX, Math.max(MIN, Math.round(w)));

function loadWidth(): number {
  try {
    const w = Number(sessionStorage.getItem(WIDTH_KEY));
    return Number.isFinite(w) && w > 0 ? clamp(w) : DEFAULT_WIDTH;
  } catch {
    return DEFAULT_WIDTH;
  }
}

function saveWidth(w: number): void {
  try {
    sessionStorage.setItem(WIDTH_KEY, String(w));
  } catch {}
}

function visible(items: OutlineItem[], open: Set<string>): OutlineItem[] {
  const out: OutlineItem[] = [];
  const add = (list: OutlineItem[]) => {
    for (const it of list) {
      out.push(it);
      if (open.has(it.id)) add(it.children);
    }
  };
  add(items);
  return out;
}

type Props = {
  id: string;
  outline: OutlineData;
  onGo(item: OutlineItem): void;
  onLeave(): void;
};

export function Outline({ id, outline, onGo, onLeave }: Props) {
  const [width, setWidth] = useState(loadWidth);
  const [open, setOpen] = useState<Set<string>>(() => new Set());
  const [current, setCurrent] = useState<string | null>(null);
  const moved = useRef(false);
  const drag = useRef<{ x: number; from: number; to: number } | null>(null);
  const base = useId();
  const domId = (it: OutlineItem) => `${base}-${it.id}`;

  const shown = visible(outline.items, open);
  const at = shown.find((it) => it.id === current) ?? shown[0];

  useLayoutEffect(() => {
    if (!moved.current || !at) return;
    moved.current = false;
    document.getElementById(domId(at))?.focus();
  });

  const fold = (it: OutlineItem, to: boolean) =>
    setOpen((prev) => {
      const next = new Set(prev);
      if (to) next.add(it.id);
      else next.delete(it.id);
      return next;
    });

  const moveTo = (it: OutlineItem | undefined) => {
    if (!it) return;
    moved.current = true;
    setCurrent(it.id);
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (!at || e.metaKey || e.ctrlKey || e.altKey) return;
    const i = shown.indexOf(at);
    const isOpen = open.has(at.id);
    const has = at.children.length > 0;
    if (e.key === "ArrowDown") moveTo(shown[i + 1]);
    else if (e.key === "ArrowUp") moveTo(shown[i - 1]);
    else if (e.key === "Home") moveTo(shown[0]);
    else if (e.key === "End") moveTo(shown[shown.length - 1]);
    else if (e.key === "ArrowRight") {
      if (has && !isOpen) fold(at, true);
      else if (has) moveTo(at.children[0]);
    } else if (e.key === "ArrowLeft") {
      if (has && isOpen) fold(at, false);
      else moveTo(at.parent ?? undefined);
    } else if (e.key === "Enter") onGo(at);
    else if (e.key === "Escape") onLeave();
    else return;
    e.preventDefault();
    e.stopPropagation();
  };

  const onResizeKey = (e: KeyboardEvent<HTMLElement>) => {
    const next =
      e.key === "ArrowLeft"
        ? width - STEP
        : e.key === "ArrowRight"
          ? width + STEP
          : e.key === "Home"
            ? MIN
            : e.key === "End"
              ? MAX
              : null;
    if (next === null) return;
    e.preventDefault();
    const w = clamp(next);
    setWidth(w);
    saveWidth(w);
  };

  const onPointerDown = (e: PointerEvent<HTMLElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.currentTarget.focus();
    e.currentTarget.setPointerCapture?.(e.pointerId);
    drag.current = { x: e.clientX, from: width, to: width };
  };

  const onPointerMove = (e: PointerEvent<HTMLElement>) => {
    const d = drag.current;
    if (!d) return;
    d.to = clamp(d.from + e.clientX - d.x);
    setWidth(d.to);
  };

  const endDrag = () => {
    if (drag.current) saveWidth(drag.current.to);
    drag.current = null;
  };

  const item = (it: OutlineItem) => {
    const has = it.children.length > 0;
    const isOpen = has && open.has(it.id);
    return (
      // biome-ignore lint/a11y/useKeyWithClickEvents: the tree takes the keys for every item
      <div
        key={it.id}
        id={domId(it)}
        role="treeitem"
        aria-level={it.level}
        aria-labelledby={`${domId(it)}-t`}
        aria-description={it.address === null ? undefined : `External link ${it.address}`}
        title={it.address ?? undefined}
        aria-expanded={has ? isOpen : undefined}
        aria-selected={it === at}
        tabIndex={it === at ? 0 : -1}
        className="pdf-outline-item"
        onClick={(e) => {
          e.stopPropagation();
          setCurrent(it.id);
          onGo(it);
        }}
      >
        <div
          className="pdf-outline-row"
          style={{ paddingInlineStart: `${(it.level - 1) * 12 + 4}px` }}
          data-inert={it.dest === null || undefined}
        >
          <span
            className="pdf-outline-twist"
            aria-hidden="true"
            data-open={has ? isOpen : undefined}
            onClick={(e) => {
              if (!has) return;
              e.stopPropagation();
              setCurrent(it.id);
              fold(it, !isOpen);
            }}
          />
          <span id={`${domId(it)}-t`} className="pdf-outline-title">
            {it.title}
          </span>
          {it.address === null ? null : (
            <span className="pdf-outline-link" aria-hidden="true">
              ↗
            </span>
          )}
        </div>
        {/* biome-ignore lint/a11y/useSemanticElements: a tree's nested items sit in a group */}
        {isOpen ? <div role="group">{it.children.map(item)}</div> : null}
      </div>
    );
  };

  return (
    <div id={id} className="pdf-outline" style={{ width }}>
      <div className="pdf-outline-tree" role="tree" aria-label="Outline" onKeyDown={onKeyDown}>
        {outline.items.map(item)}
      </div>
      {outline.cut ? <p className="pdf-outline-cut">Outline cut</p> : null}
      <hr
        className="pdf-outline-resize"
        aria-label="Resize outline"
        aria-orientation="vertical"
        aria-valuemin={MIN}
        aria-valuemax={MAX}
        aria-valuenow={width}
        tabIndex={0}
        onKeyDown={onResizeKey}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={endDrag}
        onPointerCancel={endDrag}
      />
    </div>
  );
}
