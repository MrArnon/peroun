import { type KeyboardEvent, useEffect, useId, useRef, useState } from "react";
import type { ConfigOption } from "../agent-types";
import { visibleText } from "../changes/visible";
import { Icon } from "../ui/icons";
import "./chat.css";

const menuItems = (el: HTMLElement | null) => [
  ...(el?.querySelectorAll<HTMLElement>('[role^="menuitem"]') ?? []),
];

const shown = (text: string | null) =>
  text && <span className="choice-detail">{visibleText(text)}</span>;

export default function AgentOptions({
  options,
  onChange,
}: {
  options: ConfigOption[];
  onChange(configId: string, value: string | boolean): void;
}) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const id = useId();

  const close = (refocus: boolean) => {
    setOpen(false);
    if (refocus) button.current?.focus();
  };

  useEffect(() => {
    if (!open) return;
    menuItems(list.current)[0]?.focus();
    const onPointer = (e: PointerEvent) => {
      if (!root.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("pointerdown", onPointer);
    return () => document.removeEventListener("pointerdown", onPointer);
  }, [open]);

  const onKey = (e: KeyboardEvent) => {
    const all = menuItems(list.current);
    const at = all.indexOf(document.activeElement as HTMLElement);
    const to = (
      { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: all.length - 1 } as Record<string, number>
    )[e.key];
    if (to !== undefined) {
      e.preventDefault();
      all[(to + all.length) % all.length]?.focus();
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      close(true);
    } else if (e.key === "Tab") close(false);
  };

  const pick = (configId: string, value: string | boolean) => {
    close(true);
    onChange(configId, value);
  };

  return (
    <div className="mode-menu" ref={root}>
      <button
        ref={button}
        type="button"
        className="mode-pill"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => setOpen(!open)}
      >
        Options
        <Icon name="chevron-down" />
      </button>
      {open && (
        <div
          ref={list}
          id={id}
          role="menu"
          aria-label="Options"
          className="mode-list agent-options"
          onKeyDown={onKey}
          onMouseDown={(e) => e.preventDefault()}
          onBlur={(e) => {
            if (!root.current?.contains(e.relatedTarget as Node | null)) setOpen(false);
          }}
        >
          {options.map((o, n) =>
            o.type === "boolean" ? (
              <button
                key={o.id}
                type="button"
                role="menuitemcheckbox"
                aria-checked={o.current}
                tabIndex={-1}
                onClick={() => pick(o.id, !o.current)}
              >
                <Icon name="check" />
                <span className="choice-text">
                  <span>{visibleText(o.name)}</span>
                  {shown(o.description)}
                </span>
              </button>
            ) : (
              // biome-ignore lint/a11y/useSemanticElements: a group of menu items, not a form
              <div key={o.id} role="group" aria-labelledby={`${id}-${n}`}>
                <div className="options-name" id={`${id}-${n}`}>
                  {visibleText(o.name)}
                </div>
                {shown(o.description)}
                {o.values.map((v) => (
                  <button
                    key={v.value}
                    type="button"
                    role="menuitemradio"
                    aria-checked={v.value === o.current}
                    tabIndex={-1}
                    onClick={() => (v.value === o.current ? close(true) : pick(o.id, v.value))}
                  >
                    <Icon name="check" />
                    <span className="choice-text">
                      <span>{visibleText(v.name)}</span>
                      {shown(v.description)}
                    </span>
                  </button>
                ))}
              </div>
            ),
          )}
        </div>
      )}
    </div>
  );
}
