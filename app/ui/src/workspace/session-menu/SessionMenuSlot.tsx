import {
  type ComponentType,
  type KeyboardEvent,
  lazy,
  type MouseEvent,
  type ReactNode,
  Suspense,
  useRef,
  useState,
} from "react";
import { type SessionFilter, sessionMarks } from "./marks";

export type MenuProps = {
  id: string;
  /** Unset when the keyboard opened it: the menu then sits under the row. */
  x?: number;
  y?: number;
  opener: HTMLElement;
  onClose: () => void;
  /** Restarts the live session `key` (closed, then resumed by its id). */
  onRestart?: (key: string) => void;
};

export type ListMenuProps = {
  keep: HTMLElement | null;
  onReport: (line: string) => void;
  /** Called as a refresh starts, before its report. */
  onRefreshing?: () => void;
  onClose: (back: boolean) => void;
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

type Chunk = typeof import("./SessionMenu");
const chunk = () => import("./SessionMenu");
// A chunk that fails to load leaves the menu closed rather than taking the sidebar down.
const part = <P,>(pick: (m: Chunk) => ComponentType<P>) =>
  lazy(() =>
    chunk().then(
      (m) => ({ default: pick(m) }),
      () => ({ default: (() => null) as ComponentType<P> }),
    ),
  );
const SessionMenu = part((m) => m.default);
const FilterList = part((m) => m.FilterList);
const ListMenu = part((m) => m.ListMenu);

// The write path lives in the lazy chunk; reading a row is the only write the list makes itself.
export const readLater = (id: string) => {
  if (sessionMarks(id)?.unread)
    chunk().then(
      (m) => m.markRead(id),
      () => {},
    );
};

export function useSessionMenu(onRestart?: (key: string) => void) {
  const [at, setAt] = useState<Omit<MenuProps, "onClose"> | null>(null);
  // Rows that have the menu carry their session id.
  const open = (e: MouseEvent | KeyboardEvent) => {
    const { key, shiftKey, clientX: x, clientY: y } = e as KeyboardEvent & MouseEvent;
    const opener = (e.target as Element).closest<HTMLElement>("[data-session-id]");
    const id = opener?.dataset.sessionId;
    if (!opener || !id) return;
    if (e.type !== "contextmenu" && key !== "ContextMenu" && !(key === "F10" && shiftKey)) return;
    e.preventDefault();
    setAt({ id, opener, x, y });
  };
  const slot = at ? (
    <Suspense>
      <SessionMenu
        key={`${at.id}${at.x}${at.y}`}
        {...at}
        onClose={() => setAt(null)}
        onRestart={onRestart}
      />
    </Suspense>
  ) : null;
  return { open, slot };
}

function MenuButton(props: {
  label?: string;
  text: ReactNode;
  menu: (keep: HTMLElement | null, onClose: (back: boolean) => void) => ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  return (
    <div className="session-filter" ref={root}>
      <button
        type="button"
        aria-label={props.label}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        {props.text}
      </button>
      {open ? (
        <Suspense>
          {props.menu(root.current, (back) => {
            setOpen(false);
            if (back) root.current?.querySelector("button")?.focus();
          })}
        </Suspense>
      ) : null}
    </div>
  );
}

export function FilterButton({ value, onChange }: Omit<FilterProps, "keep" | "onClose">) {
  return (
    <MenuButton
      text={`Filter: ${FILTERS.find(([k]) => k === value)?.[1]}`}
      menu={(keep, onClose) => (
        <FilterList value={value} onChange={onChange} keep={keep} onClose={onClose} />
      )}
    />
  );
}

/** The session list's own menu; refreshing reads the found agents that have consent. */
export function ListMenuButton({
  onReport,
  onRefreshing,
}: Pick<ListMenuProps, "onReport" | "onRefreshing">) {
  return (
    <MenuButton
      label="Session list actions"
      text="⋯"
      menu={(keep, onClose) => (
        <ListMenu keep={keep} onReport={onReport} onRefreshing={onRefreshing} onClose={onClose} />
      )}
    />
  );
}
