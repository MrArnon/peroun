import { type KeyboardEvent, useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { ExtIcon } from "../icons";

type Item = { label: string; onSelect: () => void; disabled?: boolean };
type Props = { label: string; items: Item[] };

export function ActionsMenu({ label, items }: Props) {
  const [at, setAt] = useState<number | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const menuId = useId();
  const open = at !== null;

  useLayoutEffect(() => {
    if (at === null) return;
    menu.current?.querySelectorAll<HTMLElement>('[role="menuitem"]')[at]?.focus();
  }, [at]);

  useEffect(() => {
    if (!open) return;
    const outside = (e: PointerEvent) => {
      const t = e.target as Node;
      if (!menu.current?.contains(t) && !button.current?.contains(t)) setAt(null);
    };
    document.addEventListener("pointerdown", outside);
    return () => document.removeEventListener("pointerdown", outside);
  }, [open]);

  const close = () => {
    setAt(null);
    button.current?.focus();
  };

  const choose = (item: Item) => {
    if (item.disabled) return;
    close();
    item.onSelect();
  };

  const onButtonKey = (e: KeyboardEvent) => {
    if (items.length === 0) return;
    if (e.key === "Enter" || e.key === " " || e.key === "ArrowDown") setAt(0);
    else if (e.key === "ArrowUp") setAt(items.length - 1);
    else return;
    e.preventDefault();
  };

  const onMenuKey = (e: KeyboardEvent) => {
    if (at === null || items.length === 0) return;
    const last = items.length - 1;
    if (e.key === "ArrowDown") setAt(at === last ? 0 : at + 1);
    else if (e.key === "ArrowUp") setAt(at === 0 ? last : at - 1);
    else if (e.key === "Home") setAt(0);
    else if (e.key === "End") setAt(last);
    else if (e.key === "Enter" || e.key === " ") choose(items[at]);
    else if (e.key === "Escape") close();
    else if (e.key === "Tab") {
      setAt(null);
      return;
    } else return;
    e.preventDefault();
    e.stopPropagation();
  };

  return (
    <span className="ext-menu">
      <button
        ref={button}
        type="button"
        className="ext-icon-button"
        aria-label={label}
        title={label}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? menuId : undefined}
        onClick={() => setAt(open || items.length === 0 ? null : 0)}
        onKeyDown={onButtonKey}
      >
        <ExtIcon name="more" />
      </button>
      {open && (
        <div
          ref={menu}
          id={menuId}
          role="menu"
          aria-label={label}
          className="ext-menu-list"
          onKeyDown={onMenuKey}
        >
          {items.map((item, i) => (
            <button
              type="button"
              key={item.label}
              role="menuitem"
              tabIndex={-1}
              aria-disabled={item.disabled || undefined}
              className="ext-menu-item"
              onClick={() => choose(item)}
              onPointerMove={() => i !== at && setAt(i)}
            >
              {item.label}
            </button>
          ))}
        </div>
      )}
    </span>
  );
}
