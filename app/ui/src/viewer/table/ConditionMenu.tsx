import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import type { ColumnType, FilterOp } from "../../api";
import { opLabel, opsFor } from "./filters";

type Props = {
  column: string;
  type: ColumnType;
  op: FilterOp;
  disabled: boolean;
  onPick: (op: FilterOp) => void;
};

export function ConditionMenu({ column, type, op, disabled, onPick }: Props) {
  const [at, setAt] = useState<{ left: number; top: number } | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const ops = opsFor(type);

  useEffect(() => {
    if (!at) return;
    const items = menu.current;
    (
      items?.querySelector<HTMLElement>('[aria-checked="true"]') ??
      items?.querySelector<HTMLElement>('[role="menuitemradio"]')
    )?.focus({ preventScroll: true });
    const outside = (e: Event) => {
      const t = e.target as Node | null;
      if (t && (items?.contains(t) || button.current?.contains(t))) return;
      setAt(null);
    };
    // The menu is placed once, so only a scroll that moves its button leaves it behind.
    const scrolled = (e: Event) => {
      const t = e.target;
      if (!(t instanceof Node) || items?.contains(t) || !t.contains(button.current)) return;
      setAt(null);
      button.current?.focus({ preventScroll: true });
    };
    document.addEventListener("focusin", outside);
    document.addEventListener("pointerdown", outside);
    document.addEventListener("scroll", scrolled, true);
    return () => {
      document.removeEventListener("focusin", outside);
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("scroll", scrolled, true);
    };
  }, [at]);

  const toggle = () => {
    if (at) return setAt(null);
    const r = button.current?.getBoundingClientRect();
    setAt({ left: r?.left ?? 0, top: r?.bottom ?? 0 });
  };
  const close = () => {
    setAt(null);
    button.current?.focus();
  };
  const choose = (next: FilterOp) => {
    close();
    if (next !== op) onPick(next);
  };
  const onMenuKey = (e: KeyboardEvent<HTMLDivElement>) => {
    const items = [
      ...(menu.current?.querySelectorAll<HTMLElement>('[role="menuitemradio"]') ?? []),
    ];
    const i = items.indexOf(document.activeElement as HTMLElement);
    let next = -1;
    if (e.key === "ArrowDown") next = (i + 1) % items.length;
    else if (e.key === "ArrowUp") next = (i - 1 + items.length) % items.length;
    else if (e.key === "Home") next = 0;
    else if (e.key === "End") next = items.length - 1;
    else if (e.key === "Escape" || e.key === "Tab") close();
    else return;
    e.preventDefault();
    e.stopPropagation();
    items[next]?.focus();
  };

  return (
    <>
      <button
        ref={button}
        type="button"
        className="tv-op"
        aria-haspopup="menu"
        aria-expanded={at !== null}
        aria-label={`Condition for ${column}: ${opLabel(op)}`}
        title={opLabel(op)}
        disabled={disabled}
        onClick={toggle}
      >
        {op === "contains" ? "⋯" : opLabel(op)}
      </button>
      {at && (
        <div
          ref={menu}
          role="menu"
          aria-label={`Condition for ${column}`}
          className="tv-menu"
          style={at}
          tabIndex={-1}
          onKeyDown={onMenuKey}
        >
          {ops.map(([value, label]) => (
            <div
              key={value}
              role="menuitemradio"
              aria-checked={value === op}
              tabIndex={-1}
              onClick={() => choose(value)}
              onKeyDown={(e) => {
                if (e.key !== "Enter" && e.key !== " ") return;
                e.preventDefault();
                choose(value);
              }}
            >
              {label}
            </div>
          ))}
        </div>
      )}
    </>
  );
}
