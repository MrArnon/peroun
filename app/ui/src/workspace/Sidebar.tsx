import {
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
  useId,
  useRef,
  useState,
} from "react";

export const SIDEBAR_MIN = 220;
export const SIDEBAR_MAX = 480;
const DEFAULT_WIDTH = 300;
const STEP = 16;
const WIDTH_KEY = "peroun.sidebarWidth";

const clamp = (w: number) => Math.min(SIDEBAR_MAX, Math.max(SIDEBAR_MIN, Math.round(w)));

function loadWidth(): number {
  try {
    const w = Number(localStorage.getItem(WIDTH_KEY));
    return Number.isFinite(w) && w > 0 ? clamp(w) : DEFAULT_WIDTH;
  } catch {
    return DEFAULT_WIDTH;
  }
}

function saveWidth(w: number): void {
  try {
    localStorage.setItem(WIDTH_KEY, String(w));
  } catch {}
}

type Props = { title: string; hidden: boolean; actions?: ReactNode; children: ReactNode };

export function Sidebar({ title, hidden, actions, children }: Props) {
  const [width, setWidth] = useState(loadWidth);
  const drag = useRef<{ x: number; from: number; to: number } | null>(null);
  const titleId = useId();

  const onKeyDown = (e: KeyboardEvent<HTMLElement>) => {
    const next =
      e.key === "ArrowLeft"
        ? width - STEP
        : e.key === "ArrowRight"
          ? width + STEP
          : e.key === "Home"
            ? SIDEBAR_MIN
            : e.key === "End"
              ? SIDEBAR_MAX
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

  return (
    <aside className="side-panel" aria-labelledby={titleId} hidden={hidden} style={{ width }}>
      <header className="sidebar-header">
        <h2 id={titleId}>{title}</h2>
        {actions}
      </header>
      {children}
      <hr
        className="sidebar-resize"
        aria-label="Resize sidebar"
        aria-orientation="vertical"
        aria-valuemin={SIDEBAR_MIN}
        aria-valuemax={SIDEBAR_MAX}
        aria-valuenow={width}
        tabIndex={0}
        onKeyDown={onKeyDown}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={endDrag}
        onPointerCancel={endDrag}
      />
    </aside>
  );
}
