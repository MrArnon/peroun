import { type CSSProperties, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { type SessionMarks, sessionMarks, setSessionMarks } from "../sessionMeta";
import { RenameDialog } from "./RenameDialog";
import { FILTERS, type FilterProps, type MenuProps } from "./SessionMenuSlot";

export { markRead } from "../sessionMeta";

type Item = { label: string; run: () => void; checked?: boolean };

type ListProps = {
  label: string;
  items: Item[];
  className: string;
  style?: CSSProperties;
  /** Pointer presses inside it leave the menu open; defaults to the menu itself. */
  keep?: HTMLElement | null;
  onClose: (back: boolean) => void;
};

function Menu({ label, items, className, style, keep, onClose }: ListProps) {
  const ref = useRef<HTMLDivElement>(null);
  // Some engines blur a focused element as it is removed; that must not close what replaces it.
  const leaving = useRef(false);
  // A press on the opener blurs the menu first; the opener's own click then closes it.
  const pressedKeep = useRef(false);
  const close = useRef(onClose);
  close.current = onClose;
  const radio = items.some((i) => i.checked !== undefined);

  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    if (style) {
      const r = el.getBoundingClientRect();
      el.style.left = `${Math.max(0, Math.min(r.left, innerWidth - r.width))}px`;
      el.style.top = `${Math.max(0, Math.min(r.top, innerHeight - r.height))}px`;
    }
    (el.querySelector<HTMLElement>('[aria-checked="true"]') ?? el.querySelector("button"))?.focus();
    const away = (e: PointerEvent) => {
      pressedKeep.current = !!keep?.contains(e.target as Node);
      if (!(keep ?? el).contains(e.target as Node)) close.current(false);
    };
    // A press on the opener that ends without a click (released elsewhere, or cancelled) must
    // still close a menu that has lost focus.
    const up = (e: PointerEvent) => {
      const pressed = pressedKeep.current;
      pressedKeep.current = false;
      const clicks = e.type === "pointerup" && keep?.contains(e.target as Node);
      if (pressed && !clicks && !el.contains(document.activeElement)) close.current(false);
    };
    document.addEventListener("pointerdown", away);
    document.addEventListener("pointerup", up);
    document.addEventListener("pointercancel", up);
    return () => {
      document.removeEventListener("pointerdown", away);
      document.removeEventListener("pointerup", up);
      document.removeEventListener("pointercancel", up);
    };
  }, [keep, style]);

  const leave = (back: boolean) => {
    leaving.current = true;
    close.current(back);
  };

  return (
    <div
      ref={ref}
      role="menu"
      aria-label={label}
      className={className}
      style={style}
      onMouseDown={(e) => e.preventDefault()}
      onContextMenu={(e) => e.preventDefault()}
      onBlur={(e) => {
        const inside = (keep ?? ref.current)?.contains(e.relatedTarget as Node);
        if (!leaving.current && !pressedKeep.current && !inside) close.current(false);
      }}
      onKeyDown={(e) => {
        const all = [...(ref.current?.querySelectorAll("button") ?? [])];
        const n = all.length;
        const at = all.indexOf(document.activeElement as HTMLButtonElement);
        const moves: Record<string, number> = {
          ArrowDown: at + 1,
          ArrowUp: at - 1 + n,
          Home: 0,
          End: n - 1,
        };
        if (e.key === "Escape" || e.key === "Tab") leave(true);
        else if (e.key in moves) all[moves[e.key] % n]?.focus();
        else return;
        e.preventDefault();
        e.stopPropagation();
      }}
    >
      {items.map((i) => (
        <button
          key={i.label}
          type="button"
          {...(radio ? { role: "menuitemradio", "aria-checked": i.checked } : { role: "menuitem" })}
          tabIndex={-1}
          onClick={() => {
            leaving.current = true;
            i.run();
          }}
        >
          {i.checked ? <span aria-hidden="true">✓ </span> : null}
          {i.label}
        </button>
      ))}
    </div>
  );
}

// A choice can move or remove the row, so it is found again by its session id.
function refocus(opener: HTMLElement, id: string) {
  const scope = opener.closest<HTMLElement>('[role="listbox"], section');
  const find = () =>
    opener.isConnected
      ? opener
      : ([...(scope?.querySelectorAll<HTMLElement>("[data-session-id]") ?? [])].find(
          (el) => el.dataset.sessionId === id,
        ) ?? scope);
  find()?.focus();
  setTimeout(() => find()?.focus());
}

export default function SessionMenu({ id, x, y, opener, onClose }: MenuProps) {
  const [renaming, setRenaming] = useState(false);
  const [style] = useState(() => {
    const r = opener.getBoundingClientRect();
    return { left: x ?? r.left, top: y ?? r.bottom };
  });
  const done = () => {
    onClose();
    refocus(opener, id);
  };
  if (renaming) return <RenameDialog id={id} onClose={done} />;
  const m = sessionMarks(id);
  const toggle = (key: keyof Omit<SessionMarks, "at" | "name">, on: string, off: string) => {
    const set = m?.[key] === true;
    return {
      label: set ? off : on,
      run: () => {
        setSessionMarks(id, { [key]: !set });
        done();
      },
    };
  };
  return createPortal(
    <Menu
      label="Session"
      className="session-menu"
      style={style}
      items={[
        { label: "Rename…", run: () => setRenaming(true) },
        toggle("pinned", "Pin", "Unpin"),
        toggle("unread", "Mark as unread", "Mark as read"),
        toggle("archived", "Archive", "Unarchive"),
      ]}
      onClose={(back) => (back ? done() : onClose())}
    />,
    document.body,
  );
}

export function FilterList({ value, onChange, keep, onClose }: FilterProps) {
  return (
    <Menu
      label="Filter sessions"
      className="group-menu-list"
      keep={keep}
      items={FILTERS.map(([key, label]) => ({
        label,
        checked: key === value,
        run: () => {
          onChange(key);
          onClose(true);
        },
      }))}
      onClose={onClose}
    />
  );
}
