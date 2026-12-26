import { useEffect, useRef, useState } from "react";
import type { ServerStatus } from "../../api";
import { shown } from "./shown";

type Props = {
  status: ServerStatus;
  name: string;
  programs: string[];
  offerOn: boolean;
  onOn: () => void;
  onRestart: () => void;
  onOutput: () => void;
};

function label({ state, progress }: ServerStatus, name: string): string {
  if (state === "starting") return `Starting ${name}`;
  if (state === "indexing") return progress == null ? "Indexing…" : `Indexing ${progress}%`;
  if (state === "consent") return "Off for this folder";
  if (state === "notFound") return `No ${name} language server`;
  if (state === "stopped") return `${name} stopped`;
  return name;
}

export function ServerItem(p: Props) {
  const [open, setOpen] = useState(false);
  const menu = useRef<HTMLSpanElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const s = p.status;
  useEffect(() => {
    if (open) menu.current?.querySelector("button")?.focus();
  }, [open]);
  const title =
    s.state === "stopped"
      ? s.message
      : s.state === "notFound"
        ? `Looked for ${p.programs.join(", ")}. Choose one in Settings → Language servers.`
        : s.program;
  const close = () => {
    setOpen(false);
    button.current?.focus();
  };
  const pick = (run: () => void) => () => {
    close();
    run();
  };
  return (
    <span className="lsp-item">
      <span role="status">
        <button
          ref={button}
          type="button"
          aria-haspopup="menu"
          aria-expanded={open}
          title={title == null ? undefined : shown(title)}
          onClick={() => setOpen(!open)}
        >
          {label(s, shown(p.name))}
        </button>
        {s.state === "stopped" ? (
          <button type="button" onClick={p.onRestart}>
            Restart
          </button>
        ) : null}
        {s.state === "consent" && p.offerOn ? (
          <button type="button" onClick={p.onOn}>
            Turn on
          </button>
        ) : null}
      </span>
      {open ? (
        <span
          ref={menu}
          className="editor-ends-menu lsp-menu"
          role="menu"
          aria-label="Language server"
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
          <button type="button" role="menuitem" onClick={pick(p.onOutput)}>
            Show output
          </button>
          <button type="button" role="menuitem" onClick={pick(p.onRestart)}>
            Restart
          </button>
        </span>
      ) : null}
    </span>
  );
}
