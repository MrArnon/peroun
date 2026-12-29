import {
  type ButtonHTMLAttributes,
  type KeyboardEvent,
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
} from "react";

const ITEMS = '[role^="menuitem"]';

// A WAI-ARIA menu button: arrows move between items, Escape returns to the button.
export function useMenu(onOpen?: () => void) {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const id = useId();
  const close = useCallback((refocus: boolean) => {
    setOpen(false);
    if (refocus) button.current?.focus();
  }, []);
  useEffect(() => {
    if (!open) return;
    menu.current?.querySelector<HTMLElement>(`input, ${ITEMS}`)?.focus();
    const away = (e: PointerEvent) => {
      const t = e.target as Node;
      if (!menu.current?.contains(t) && !button.current?.contains(t)) setOpen(false);
    };
    document.addEventListener("pointerdown", away);
    return () => document.removeEventListener("pointerdown", away);
  }, [open]);
  const show = () => {
    onOpen?.();
    setOpen(true);
  };
  const onMenuKey = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      close(true);
      return;
    }
    if (e.key === "Tab") return setOpen(false);
    const inField = (e.target as HTMLElement).tagName === "INPUT";
    if (inField && (e.key === "Home" || e.key === "End")) return;
    const items = [...(menu.current?.querySelectorAll<HTMLElement>(ITEMS) ?? [])];
    const at = items.indexOf(document.activeElement as HTMLElement);
    const keys: Record<string, number> = {
      ArrowDown: at + 1,
      ArrowUp: at < 0 ? -1 : at - 1,
      Home: 0,
      End: items.length - 1,
    };
    const to = keys[e.key];
    if (to === undefined || items.length === 0) return;
    e.preventDefault();
    items[(to + items.length) % items.length]?.focus();
  };
  const trigger = {
    ref: button,
    "aria-haspopup": "menu" as const,
    "aria-expanded": open,
    "aria-controls": open ? id : undefined,
    onClick: () => (open ? setOpen(false) : show()),
    onKeyDown: (e: KeyboardEvent) => {
      if (e.key === "Escape" && open) close(true);
      else if (e.key === "ArrowDown" && !open) {
        e.preventDefault();
        show();
      }
    },
  };
  const list = { ref: menu, id, className: "scm-menu", onKeyDown: onMenuKey };
  return { open, show, close, trigger, list };
}

// A control that stays focusable when it cannot run, saying why as its description.
export function Act({
  reason,
  onRun,
  children,
  ...rest
}: { reason: string | null; onRun: () => void } & ButtonHTMLAttributes<HTMLButtonElement>) {
  return (
    <button
      type="button"
      {...rest}
      aria-disabled={reason ? true : undefined}
      aria-description={reason ?? undefined}
      title={reason ?? rest.title}
      onClick={() => {
        if (!reason) onRun();
      }}
    >
      {children}
    </button>
  );
}

export function Item({
  reason = null,
  onRun,
  children,
  ...rest
}: { reason?: string | null; onRun: () => void } & ButtonHTMLAttributes<HTMLButtonElement>) {
  return (
    <Act role="menuitem" tabIndex={-1} className="scm-item" reason={reason} onRun={onRun} {...rest}>
      {children}
    </Act>
  );
}
