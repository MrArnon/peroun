import { type KeyboardEvent, useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import type { Scope } from "../api";
import { INSTALL_SCOPES, progress } from "./text";

type Props = {
  name: string;
  folderChosen: boolean;
  pending: boolean;
  onInstall: (scope: Scope, from: HTMLButtonElement | null) => void;
};

export function InstallMenu({ name, folderChosen, pending, onInstall }: Props) {
  const [at, setAt] = useState<number | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const menuId = useId();
  const hintId = useId();
  const open = at !== null;
  const label = pending ? progress("install", name) : `Install ${name}`;
  const items = INSTALL_SCOPES.map((s) => ({
    ...s,
    disabled: s.scope !== "user" && !folderChosen,
  }));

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

  const choose = (i: number) => {
    const item = items[i];
    if (item.disabled) return;
    close();
    onInstall(item.scope, button.current);
  };

  const onButtonKey = (e: KeyboardEvent) => {
    if (e.key === "Enter" || e.key === " " || e.key === "ArrowDown") setAt(0);
    else if (e.key === "ArrowUp") setAt(items.length - 1);
    else return;
    e.preventDefault();
  };

  const onMenuKey = (e: KeyboardEvent) => {
    if (at === null) return;
    const last = items.length - 1;
    if (e.key === "ArrowDown") setAt(at === last ? 0 : at + 1);
    else if (e.key === "ArrowUp") setAt(at === 0 ? last : at - 1);
    else if (e.key === "Home") setAt(0);
    else if (e.key === "End") setAt(last);
    else if (e.key === "Enter" || e.key === " ") choose(at);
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
        className="plg-button"
        aria-label={label}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? menuId : undefined}
        aria-disabled={pending || undefined}
        aria-busy={pending || undefined}
        onClick={() => !pending && setAt(open ? null : 0)}
        onKeyDown={(e) => !pending && onButtonKey(e)}
      >
        {pending ? progress("install") : "Install"}
        {!pending && <span aria-hidden="true"> ▾</span>}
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
              key={item.scope}
              role="menuitem"
              tabIndex={-1}
              aria-disabled={item.disabled || undefined}
              aria-describedby={item.disabled ? hintId : undefined}
              className="ext-menu-item"
              onClick={() => choose(i)}
              onPointerMove={() => i !== at && setAt(i)}
            >
              {item.label}
            </button>
          ))}
          {!folderChosen && (
            <span id={hintId} className="plg-menu-hint">
              Choose a folder first
            </span>
          )}
        </div>
      )}
    </span>
  );
}
