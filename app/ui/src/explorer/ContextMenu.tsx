import { type ReactNode, useEffect, useRef } from "react";

export type MenuChoice = { label: ReactNode; key: string; checked?: boolean; run: () => void };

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
      style={{ left: Math.max(0, at.x), top: Math.max(0, at.y) }}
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
          onClose(true);
          c.run();
        };
        return c.checked === undefined ? (
          <button key={c.key} type="button" role="menuitem" tabIndex={-1} onClick={pick}>
            {c.label}
          </button>
        ) : (
          <button
            key={c.key}
            type="button"
            role="menuitemradio"
            aria-checked={c.checked}
            tabIndex={-1}
            onClick={pick}
          >
            {c.label}
          </button>
        );
      })}
    </div>
  );
}
