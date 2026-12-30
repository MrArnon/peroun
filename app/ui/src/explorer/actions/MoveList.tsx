import { useEffect, useId, useRef, useState } from "react";
import { visibleText } from "../../changes/visible";
import { filesList } from "../../editor/editorApi";

type Props = {
  cwd: string;
  name: string;
  top: string;
  // The folders the tree has listed, by relative path; "" is the top.
  known: string[];
  // Folders it cannot go to: its own and, for a folder, itself.
  skip: (rel: string) => boolean;
  pick: (rel: string) => void;
  // left: the owner pressed or moved focus elsewhere, which keeps focus there.
  cancel: (left?: boolean) => void;
};

export function MoveList(p: Props) {
  const [folders, setFolders] = useState(() => ["", ...p.known.filter((r) => r !== "")]);
  const [filter, setFilter] = useState("");
  const [at, setAt] = useState(0);
  const field = useRef<HTMLInputElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const cancel = useRef(p.cancel);
  cancel.current = p.cancel;
  const id = useId();
  const asked = useRef(new Set<string>());
  const text = filter.toLowerCase();
  const shown = [...new Set(folders)]
    .filter((r) => !p.skip(r) && (r || p.top).toLowerCase().includes(text))
    .sort();
  const active = shown[Math.min(at, shown.length - 1)];

  useEffect(() => field.current?.focus(), []);

  useEffect(() => {
    const outside = (e: Event) => {
      if (!box.current?.contains(e.target as Node)) cancel.current(true);
    };
    document.addEventListener("pointerdown", outside, true);
    return () => document.removeEventListener("pointerdown", outside, true);
  }, []);

  // One level more, when asked for.
  const open = (rel: string) => {
    if (asked.current.has(rel)) return;
    asked.current.add(rel);
    filesList(p.cwd, rel).then(
      (list) => {
        const inner = list.entries.filter((e) => e.kind === "folder");
        setFolders((f) => [...f, ...inner.map((e) => (rel ? `${rel}/${e.name}` : e.name))]);
      },
      () => {},
    );
  };

  return (
    <div
      ref={box}
      role="dialog"
      aria-label={`Move ${p.name} to`}
      aria-modal="true"
      className="explorer-move"
      onKeyDown={(e) => {
        // The filter is its only stop, so Tab stays in the dialog.
        if (e.key === "Tab") return e.preventDefault();
        if (e.key !== "Escape") return;
        e.preventDefault();
        e.stopPropagation();
        p.cancel();
      }}
      onBlur={(e) => {
        const to = e.relatedTarget as Node | null;
        if (to && !e.currentTarget.contains(to)) p.cancel(true);
      }}
    >
      <input
        ref={field}
        type="search"
        aria-label="Filter folders"
        aria-controls={id}
        aria-activedescendant={active === undefined ? undefined : `${id}-${shown.indexOf(active)}`}
        value={filter}
        onChange={(e) => {
          setFilter(e.target.value);
          setAt(0);
        }}
        onKeyDown={(e) => {
          const step = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
          if (step) setAt(Math.max(0, Math.min(shown.length - 1, at + step)));
          else if (e.key === "ArrowRight" && active !== undefined) open(active);
          else if (e.key === "Enter" && active !== undefined) p.pick(active);
          else return;
          e.preventDefault();
        }}
      />
      <div role="listbox" id={id} aria-label="Folders">
        {shown.map((rel, i) => (
          <div
            key={rel}
            id={`${id}-${i}`}
            role="option"
            tabIndex={-1}
            aria-selected={rel === active}
            onClick={() => p.pick(rel)}
            onKeyDown={() => {}}
          >
            {visibleText(rel || p.top)}
          </div>
        ))}
      </div>
    </div>
  );
}
