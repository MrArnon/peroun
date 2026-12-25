import { useEffect, useId, useRef, useState } from "react";

const LABELS = ["Rewind files to here", "Fork from here", "Fork and rewind files"];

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
  const close = () => {
    setOpen(false);
    button.current?.focus();
  };

  // biome-ignore lint/correctness/useExhaustiveDependencies: focus moves in only when the menu opens
  useEffect(() => {
    if (open) item(0);
  }, [open]);

  return (
    <div className="msg-actions">
      <button
        ref={button}
        type="button"
        className="msg-actions-button"
        aria-label="Message actions"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-busy={busy || undefined}
        disabled={busy}
        onClick={() => setOpen(!open)}
      >
        ⋯
      </button>
      {open && (
        <div
          ref={menu}
          role="menu"
          aria-label="Message actions"
          className="msg-actions-menu"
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
              aria-describedby={off ? id : undefined}
              onClick={() => {
                if (off) return;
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
        <span id={id} hidden>
          {availability === "running" ? "Stop the agent first" : "Restart the session first"}
        </span>
      )}
    </div>
  );
}
