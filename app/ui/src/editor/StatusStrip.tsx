import { type ReactNode, useEffect, useRef, useState } from "react";
import type { Ends } from "./lineEnds";

type Props = {
  line: number;
  column: number;
  selected: number;
  ends: string;
  onEnds: ((ends: Ends) => void) | null;
  encoding: string;
  language: string | null;
  notes: string[];
  agentBusy: boolean;
  children?: ReactNode;
};

const CHOICES: [Ends, string][] = [
  ["lf", "LF"],
  ["crlf", "CRLF"],
];

export function StatusStrip(props: Props) {
  const [open, setOpen] = useState(false);
  const menu = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (!open) return;
    const items = menu.current;
    (
      items?.querySelector<HTMLElement>('[aria-checked="true"]') ??
      items?.querySelector<HTMLElement>('[role="menuitemradio"]')
    )?.focus();
    const outside = (e: Event) => {
      const at = e.target as Node | null;
      if (at && (items?.contains(at) || button.current?.contains(at))) return;
      setOpen(false);
    };
    document.addEventListener("focusin", outside);
    document.addEventListener("pointerdown", outside);
    return () => {
      document.removeEventListener("focusin", outside);
      document.removeEventListener("pointerdown", outside);
    };
  }, [open]);

  const close = () => {
    setOpen(false);
    button.current?.focus();
  };
  const choose = (ends: Ends) => {
    close();
    props.onEnds?.(ends);
  };

  return (
    <div className="editor-strip-row">
      <div className="editor-strip" role="status">
        <span aria-live="off">
          Ln {props.line}, Col {props.column}
          {props.selected > 0 ? ` (${props.selected} selected)` : ""}
        </span>
        {props.onEnds ? (
          <button
            ref={button}
            type="button"
            aria-haspopup="menu"
            aria-expanded={open}
            title="Line ends"
            onClick={() => setOpen(!open)}
          >
            {props.ends}
          </button>
        ) : (
          <span>{props.ends}</span>
        )}
        <span>{props.encoding}</span>
        {props.language ? <span>{props.language}</span> : null}
        {props.notes.map((note) => (
          <span key={note}>{note}</span>
        ))}
        {props.agentBusy ? <span>The agent is working in this folder</span> : null}
        {props.children}
      </div>
      {open ? (
        <div
          ref={menu}
          className="editor-ends-menu"
          role="menu"
          aria-label="Line ends"
          onKeyDown={(e) => {
            if (e.key === "Escape") {
              e.stopPropagation();
              close();
            } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              e.preventDefault();
              const items = [...(menu.current?.querySelectorAll<HTMLElement>("button") ?? [])];
              const at = items.indexOf(document.activeElement as HTMLElement);
              const step = e.key === "ArrowDown" ? 1 : -1;
              items[(at + step + items.length) % items.length]?.focus();
            }
          }}
        >
          {CHOICES.map(([value, label]) => (
            <button
              key={value}
              type="button"
              role="menuitemradio"
              aria-checked={props.ends === label}
              onClick={() => choose(value)}
            >
              {label}
            </button>
          ))}
        </div>
      ) : null}
    </div>
  );
}
