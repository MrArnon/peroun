import {
  type CSSProperties,
  type KeyboardEvent,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import type { Scope } from "../api";
import { useMenu } from "../parts/useMenu";
import { INSTALL_SCOPES, progress } from "./text";

type Props = {
  name: string;
  folderChosen: boolean;
  pending: boolean;
  onInstall: (scope: Scope, from: HTMLButtonElement | null) => void;
};

export function InstallMenu({ name, folderChosen, pending, onInstall }: Props) {
  const layer = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState<CSSProperties>({});
  const hintId = useId();
  const label = pending ? progress("install", name) : `Install ${name}`;
  const items = INSTALL_SCOPES.map((s) => ({
    ...s,
    disabled: s.scope !== "user" && !folderChosen,
  }));
  const m = useMenu(items, (item) => onInstall(item.scope, m.button.current), {
    area: layer,
    preventScroll: true,
  });
  const { open, button } = m;

  useLayoutEffect(() => {
    if (!open) return;
    const b = button.current?.getBoundingClientRect();
    if (!b) return;
    const height = layer.current?.offsetHeight ?? 0;
    const below = window.innerHeight - b.bottom;
    const up = below < height && b.top > below;
    setPlace({
      top: up ? Math.max(0, b.top - height) : b.bottom,
      right: Math.max(0, document.documentElement.clientWidth - b.right),
    });
  }, [open, button]);

  const setAt = m.setAt;
  useEffect(() => {
    if (!open) return;
    const away = (e: Event) => {
      const t = e.target;
      const moves =
        e.type === "resize" ||
        t === document ||
        t === window ||
        (t instanceof Node && t.contains(button.current));
      if (!moves) return;
      const hadFocus = layer.current?.contains(document.activeElement) ?? false;
      setAt(null);
      if (hadFocus) button.current?.focus({ preventScroll: true });
    };
    window.addEventListener("scroll", away, true);
    window.addEventListener("resize", away);
    return () => {
      window.removeEventListener("scroll", away, true);
      window.removeEventListener("resize", away);
    };
  }, [open, button, setAt]);

  const onMenuKey = (e: KeyboardEvent) => {
    if (e.key !== "Tab") return m.onMenuKey(e);
    // The layer sits after the list, so Tab starts again from the button.
    setAt(null);
    button.current?.focus();
    if (e.shiftKey) e.preventDefault();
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
        aria-controls={open ? m.menuId : undefined}
        aria-disabled={pending || undefined}
        aria-busy={pending || undefined}
        onClick={() => !pending && m.toggle()}
        onKeyDown={(e) => !pending && m.onButtonKey(e)}
      >
        {pending ? progress("install") : "Install"}
        {!pending && <span aria-hidden="true"> ▾</span>}
      </button>
      {open &&
        createPortal(
          <div ref={layer} className="plg-menu-layer" style={place}>
            <div
              ref={m.menu}
              id={m.menuId}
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
                  onClick={() => m.choose(i)}
                  onPointerMove={() => i !== m.at && setAt(i)}
                >
                  {item.label}
                </button>
              ))}
            </div>
            {!folderChosen && (
              <span id={hintId} className="plg-menu-hint">
                Choose a folder first
              </span>
            )}
          </div>,
          button.current?.closest(".plg-panel") ?? document.body,
        )}
    </span>
  );
}
