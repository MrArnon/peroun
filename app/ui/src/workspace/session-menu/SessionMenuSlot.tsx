import {
  type ComponentType,
  type KeyboardEvent,
  lazy,
  type MouseEvent,
  Suspense,
  useRef,
  useState,
} from "react";
import type { SessionFilter } from "../sessionMeta";

export type MenuProps = {
  id: string;
  x: number;
  y: number;
  opener: HTMLElement;
  onClose: () => void;
};

export type FilterProps = {
  value: SessionFilter;
  onChange: (f: SessionFilter) => void;
  keep: HTMLElement | null;
  onClose: (back: boolean) => void;
};

export const FILTERS: [SessionFilter, string][] = [
  ["all", "All"],
  ["needsYou", "Needs you"],
  ["running", "Running"],
  ["unread", "Unread"],
  ["pinned", "Pinned"],
  ["archived", "Archived"],
];

const chunk = () => import("./SessionMenu");
// A chunk that fails to load leaves the menu closed rather than taking the sidebar down.
const none = () => ({ default: () => null });
const SessionMenu = lazy<ComponentType<MenuProps>>(() => chunk().catch(none));
const FilterList = lazy<ComponentType<FilterProps>>(() =>
  chunk()
    .then((m) => ({ default: m.FilterList }))
    .catch(none),
);

export function useSessionMenu() {
  const [at, setAt] = useState<Omit<MenuProps, "onClose"> | null>(null);
  const trigger = (
    e: MouseEvent | KeyboardEvent,
    opener: HTMLElement,
    id: string | null | undefined,
  ) => {
    const { key, shiftKey } = e as KeyboardEvent;
    const r = opener.getBoundingClientRect();
    const point =
      e.type === "contextmenu"
        ? { x: (e as MouseEvent).clientX, y: (e as MouseEvent).clientY }
        : key === "ContextMenu" || (key === "F10" && shiftKey)
          ? { x: r.left, y: r.bottom }
          : null;
    if (!point || !id) return;
    e.preventDefault();
    setAt({ id, opener, ...point });
  };
  const slot = at ? (
    <Suspense>
      <SessionMenu key={`${at.id}${at.x}${at.y}`} {...at} onClose={() => setAt(null)} />
    </Suspense>
  ) : null;
  return { trigger, slot };
}

export function FilterButton({ value, onChange }: Omit<FilterProps, "keep" | "onClose">) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  return (
    <div className="session-filter" ref={root}>
      <button
        type="button"
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        Filter: {FILTERS.find(([k]) => k === value)?.[1]}
      </button>
      {open ? (
        <Suspense>
          <FilterList
            value={value}
            onChange={onChange}
            keep={root.current}
            onClose={(back) => {
              setOpen(false);
              if (back) root.current?.querySelector("button")?.focus();
            }}
          />
        </Suspense>
      ) : null}
    </div>
  );
}
