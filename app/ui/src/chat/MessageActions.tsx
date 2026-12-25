import { type MouseEvent, useEffect, useId, useRef, useState } from "react";
import { flushSync } from "react-dom";

const LABELS = ["Rewind files to here", "Fork from here", "Fork and rewind files"];

// Keeps focus where it is on click, where WebKit would otherwise blur the menu first.
const keep = (e: MouseEvent) => e.preventDefault();

export function MessageActions(props: {
  availability: "ready" | "running" | "closed";
  busy: boolean;
  onRewind: () => void;
  onFork: (rewindFiles: boolean) => void;
}) {
  const { availability, busy } = props;
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const id = useId();
  const off = availability !== "ready";
  const item = (n: number) => (menu.current?.children[(n + 3) % 3] as HTMLElement)?.focus();
  const show = (n: number) => {
    flushSync(() => setOpen(true));
    item(n);
  };
  const close = () => {
    setOpen(false);
    button.current?.focus();
  };
  // The button is disabled while the action runs, which drops focus to the page; take it back.
  const chosen = useRef(false);
  useEffect(() => {
    if (busy || !chosen.current) return;
    chosen.current = false;
    if (document.activeElement === document.body) button.current?.focus();
  }, [busy]);

  return (
    <div className="msg-actions">
      <button
        ref={button}
        type="button"
        className="msg-actions-button"
        aria-label="Message actions"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        aria-busy={busy || undefined}
        disabled={busy}
        onMouseDown={keep}
        onClick={() => (open ? close() : show(0))}
        onKeyDown={(e) => {
          if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
          e.preventDefault();
          show(e.key === "ArrowUp" ? 2 : 0);
        }}
      >
        ⋯
      </button>
      {open && (
        <div
          ref={menu}
          id={id}
          role="menu"
          aria-label="Message actions"
          className="msg-actions-menu"
          onMouseDown={keep}
          onBlur={(e) => {
            const to = e.relatedTarget as Node | null;
            if (to !== button.current && !e.currentTarget.contains(to)) setOpen(false);
          }}
          onKeyDown={(e) => {
            const n = [...e.currentTarget.children].indexOf(e.target as Element);
            const to = (
              { ArrowDown: n + 1, ArrowUp: n - 1, Home: 0, End: 2 } as Record<string, number>
            )[e.key];
            if (to !== undefined) item(to);
            else if (e.key === "Escape") close();
            else return;
            e.preventDefault();
          }}
        >
          {LABELS.map((label, n) => (
            <button
              key={label}
              type="button"
              role="menuitem"
              tabIndex={-1}
              aria-disabled={off || undefined}
              aria-describedby={off ? `${id}d` : undefined}
              onClick={() => {
                if (off) return;
                chosen.current = true;
                close();
                if (n) props.onFork(n > 1);
                else props.onRewind();
              }}
            >
              {label}
            </button>
          ))}
        </div>
      )}
      {off && (
        <span id={`${id}d`} hidden>
          {availability === "running" ? "Stop the agent first" : "Restart the session first"}
        </span>
      )}
    </div>
  );
}
