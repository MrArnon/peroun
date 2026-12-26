import { type KeyboardEvent, type ReactNode, useEffect, useRef, useState } from "react";
import type { SearchHit, SearchResults } from "../api";
import { visibleText } from "../changes/visible";

type Line =
  | { key: string; kind: "file"; path: string; count: number; open: boolean }
  | { key: string; kind: "hit"; path: string; hit: SearchHit };

const count = (n: number, one: string, many: string) =>
  `${n.toLocaleString("en-US")} ${n === 1 ? one : many}`;

function Marked({ hit }: { hit: SearchHit }) {
  const { text } = hit;
  const start = Math.max(0, Math.min(text.length, hit.column - hit.cut));
  const end = Math.min(text.length, start + hit.length);
  return (
    <span className="search-text">
      {visibleText(text.slice(0, start))}
      <mark>{visibleText(text.slice(start, end))}</mark>
      {visibleText(text.slice(end))}
    </span>
  );
}

type Props = { results: SearchResults; onOpen: (path: string, hit: SearchHit) => void };

export function Results({ results, onOpen }: Props) {
  const [closed, setClosed] = useState<Set<string>>(() => new Set());
  const [selected, setSelected] = useState<string | null>(null);
  const tree = useRef<HTMLDivElement>(null);
  const focusSelected = useRef(false);
  const { files, matches } = results;

  const lines: Line[] = [];
  for (const f of files) {
    const open = !closed.has(f.path);
    lines.push({ key: `f:${f.path}`, kind: "file", path: f.path, count: f.hits.length, open });
    if (open) {
      f.hits.forEach((hit, i) => {
        lines.push({ key: `h:${f.path}:${i}`, kind: "hit", path: f.path, hit });
      });
    }
  }
  const current = lines.findIndex((l) => l.key === selected);

  useEffect(() => {
    if (!focusSelected.current) return;
    focusSelected.current = false;
    tree.current?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus();
  });

  const go = (i: number) => {
    const l = lines[Math.max(0, Math.min(lines.length - 1, i))];
    if (!l) return;
    focusSelected.current = true;
    setSelected(l.key);
  };

  const toggle = (path: string, open: boolean) =>
    setClosed((c) => {
      const next = new Set(c);
      if (open) next.delete(path);
      else next.add(path);
      return next;
    });

  const activate = (l: Line) => {
    if (l.kind === "file") toggle(l.path, !l.open);
    else onOpen(l.path, l.hit);
  };

  const onKeyDown = (e: KeyboardEvent) => {
    const l = lines[current] as Line | undefined;
    const k = e.key;
    if (k === "ArrowDown") go(current + 1);
    else if (k === "ArrowUp") go(current < 0 ? 0 : current - 1);
    else if (k === "Home") go(0);
    else if (k === "End") go(lines.length - 1);
    else if (k === "ArrowRight") {
      if (!l) go(0);
      else if (l.kind === "file" && !l.open) toggle(l.path, true);
      else if (l.kind === "file") go(current + 1);
    } else if (k === "ArrowLeft") {
      if (l?.kind === "file" && l.open) toggle(l.path, false);
      else if (l?.kind === "hit") go(lines.findIndex((p) => p.key === `f:${l.path}`));
    } else if (k === "Enter") {
      if (l) activate(l);
    } else return;
    e.preventDefault();
    e.stopPropagation();
  };

  const notes: ReactNode[] = [];
  if (results.error) notes.push("This pattern is not valid", visibleText(results.error));
  else
    notes.push(`${count(matches, "match", "matches")} in ${count(files.length, "file", "files")}`);
  if (results.capped) notes.push("Showing the first 2,000 matches");
  if (results.timedOut) notes.push("The search stopped after 10 s");

  return (
    <>
      <div className="search-summary">
        <div role="status">
          {notes.map((n, i) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: a fixed list of lines
            <p key={i}>{n}</p>
          ))}
        </div>
        {files.length > 0 && (
          <button type="button" onClick={() => setClosed(new Set(files.map((f) => f.path)))}>
            Collapse all
          </button>
        )}
      </div>
      <div
        ref={tree}
        role="tree"
        aria-label="Results"
        className="search-tree"
        onKeyDown={onKeyDown}
        onFocus={(e) => {
          const key = (e.target as HTMLElement).dataset.key;
          if (key && key !== selected) setSelected(key);
        }}
      >
        {lines.map((l, i) => {
          const stop = current < 0 ? i === 0 : i === current;
          return (
            // biome-ignore lint/a11y/useKeyWithClickEvents: keys are handled on the tree
            <div
              key={l.key}
              data-key={l.key}
              role="treeitem"
              aria-level={l.kind === "file" ? 1 : 2}
              aria-expanded={l.kind === "file" ? l.open : undefined}
              aria-selected={i === current}
              tabIndex={stop ? 0 : -1}
              className={`search-item search-${l.kind}`}
              onClick={() => {
                setSelected(l.key);
                activate(l);
              }}
            >
              {l.kind === "file" ? (
                <>
                  <span className="search-twisty" aria-hidden="true">
                    {l.open ? "▾" : "▸"}
                  </span>
                  <span className="search-path">{visibleText(l.path)}</span>
                  <span className="visually-hidden">, </span>
                  <span className="search-count">{l.count}</span>
                  <span className="visually-hidden">{l.count === 1 ? " match" : " matches"}</span>
                </>
              ) : (
                <>
                  <span className="visually-hidden">Line </span>
                  <span className="search-line">{l.hit.line}</span>
                  <span className="visually-hidden">: </span>
                  <Marked hit={l.hit} />
                </>
              )}
            </div>
          );
        })}
      </div>
    </>
  );
}
