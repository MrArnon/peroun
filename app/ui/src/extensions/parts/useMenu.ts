import {
  type KeyboardEvent,
  type RefObject,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

type Choice = { disabled?: boolean };

/**
 * Keyboard and pointer model of a menu button and its menu. A press outside the button and
 * `area` (the menu by default) closes it.
 */
export function useMenu<T extends Choice>(
  items: readonly T[],
  onChoose: (item: T) => void,
  area?: RefObject<HTMLElement | null>,
) {
  const [at, setAt] = useState<number | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const menuId = useId();
  const open = at !== null;
  const inside = area ?? menu;

  useLayoutEffect(() => {
    if (at === null) return;
    menu.current?.querySelectorAll<HTMLElement>('[role="menuitem"]')[at]?.focus();
  }, [at]);

  useEffect(() => {
    if (!open) return;
    const outside = (e: PointerEvent) => {
      const t = e.target as Node;
      if (!inside.current?.contains(t) && !button.current?.contains(t)) setAt(null);
    };
    document.addEventListener("pointerdown", outside);
    return () => document.removeEventListener("pointerdown", outside);
  }, [open, inside]);

  const close = () => {
    setAt(null);
    button.current?.focus();
  };

  const choose = (i: number) => {
    const item = items[i];
    if (!item || item.disabled) return;
    close();
    onChoose(item);
  };

  const toggle = () => setAt(open || items.length === 0 ? null : 0);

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
    else if (e.key === "Enter" || e.key === " ") choose(at);
    else if (e.key === "Escape") close();
    else if (e.key === "Tab") {
      setAt(null);
      return;
    } else return;
    e.preventDefault();
    e.stopPropagation();
  };

  return { at, open, setAt, button, menu, menuId, close, choose, toggle, onButtonKey, onMenuKey };
}
