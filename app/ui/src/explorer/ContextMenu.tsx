import { type ReactNode, useEffect, useRef } from "react";

export type MenuChoice = {
  label: ReactNode;
  key: string;
  checked?: boolean;
  // With `checked`: a checklist item for "checkbox", one of a set otherwise.
  kind?: "radio" | "checkbox";
  run: () => void;
  // Shown at the item's end, such as its key.
  hint?: string;
  // Why the item cannot run now; it stays focusable and says so.
  disabled?: string;
};

type Props = {
  label: string;
  at: { x: number; y: number };
  choices: MenuChoice[];
  onClose: (refocus: boolean) => void;
};

export function ContextMenu({ label, at, choices, onClose }: Props) {
  const root = useRef<HTMLDivElement>(null);

  useEffect(() => {
    root.current?.querySelector<HTMLElement>("button")?.focus();
    const onPointer = (e: PointerEvent) => {
      if (!root.current?.contains(e.target as Node)) onClose(false);
    };
    document.addEventListener("pointerdown", onPointer);
    return () => document.removeEventListener("pointerdown", onPointer);
  }, [onClose]);

  const move = (step: number) => {
    const buttons = [...(root.current?.querySelectorAll<HTMLElement>("button") ?? [])];
    const i = buttons.indexOf(document.activeElement as HTMLElement);
    buttons[(i + step + buttons.length) % buttons.length]?.focus();
  };

  return (
    <div
      ref={root}
      role="menu"
      aria-label={label}
      className="explorer-menu"
      style={{ left: Math.max(0, at?.x ?? 0), top: Math.max(0, at?.y ?? 0) }}
      onKeyDown={(e) => {
        const step = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
        if (e.key === "Tab") return onClose(false);
        if (step) move(step);
        else if (e.key === "Escape") onClose(true);
        else return;
        e.preventDefault();
        e.stopPropagation();
      }}
    >
      {choices.map((c) => {
        const pick = () => {
          if (c.disabled) return;
          onClose(true);
          c.run();
        };
        const inside = (
          <>
            {c.kind === "checkbox" && c.checked !== undefined && (
              <span className="explorer-menu-mark" aria-hidden="true">
                {c.checked ? "✓" : ""}
              </span>
            )}
            {c.label}
            {c.hint && <span className="explorer-menu-hint">{c.hint}</span>}
          </>
        );
        const item = {
          "aria-label": c.hint ? `${c.label} ${c.hint}` : undefined,
          "aria-disabled": c.disabled ? true : undefined,
          "aria-description": c.disabled,
          tabIndex: -1,
          onClick: pick,
        };
        if (c.checked === undefined)
          return (
            <button key={c.key} type="button" role="menuitem" {...item}>
              {inside}
            </button>
          );
        return c.kind === "checkbox" ? (
          <button
            key={c.key}
            type="button"
            role="menuitemcheckbox"
            aria-checked={c.checked}
            {...item}
          >
            {inside}
          </button>
        ) : (
          <button key={c.key} type="button" role="menuitemradio" aria-checked={c.checked} {...item}>
            {inside}
          </button>
        );
      })}
    </div>
  );
}
