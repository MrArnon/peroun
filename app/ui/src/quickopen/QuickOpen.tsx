import { type KeyboardEvent, useEffect, useId, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { workspaceFiles } from "../api";
import { hiddenCharacters, visibleText } from "../changes/visible";
import { useModal } from "../workspace/useModal";
import { marked, parse, QUICK_OPEN_DELAY_MS } from "./parse";
import "./quickopen.css";
import type { QuickOpenProps } from "./QuickOpenSlot";

const LIMIT = 50;
const RECENT = 20;

type Row = { path: string; name: string; dir: string };

function rowOf(path: string, base: string): Row {
  const i = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  let dir = i < 0 ? "" : path.slice(0, i);
  if (base && dir.startsWith(base)) dir = dir.slice(base.length).replace(/^[\\/]/, "");
  return { path, name: path.slice(i + 1), dir };
}

function plain(text: string): string {
  let out = text;
  for (const code of hiddenCharacters(text)) {
    out = out.replaceAll(String.fromCodePoint(Number.parseInt(code.slice(2), 16)), `<${code}>`);
  }
  return out;
}

function Name({ name, query }: { name: string; query: string }) {
  const at = new Set(marked(name, query));
  const parts = [];
  let start = 0;
  for (let i = 1; i <= name.length; i++) {
    if (i < name.length && at.has(i) === at.has(start)) continue;
    const text = visibleText(name.slice(start, i));
    parts.push(at.has(start) ? <mark key={start}>{text}</mark> : text);
    start = i;
  }
  return <span className="quickopen-name">{parts}</span>;
}

export function QuickOpen({ folder, recent, openFile, onClose }: QuickOpenProps) {
  const ref = useRef<HTMLDivElement>(null);
  const uid = useId();
  const [text, setText] = useState("");
  const [found, setFound] = useState<{ rows: Row[]; truncated: boolean } | null>(null);
  const [selected, setSelected] = useState(0);
  const seq = useRef(0);
  useModal(ref, onClose);

  const { query, line, column } = parse(text);

  useEffect(() => {
    const id = ++seq.current;
    setFound(null);
    setSelected(0);
    if (!folder || !query) return;
    const done = (rows: Row[], truncated: boolean) => {
      if (id === seq.current) setFound({ rows, truncated });
    };
    const timer = setTimeout(() => {
      workspaceFiles(folder, query, LIMIT).then(
        (r) =>
          done(
            r.files.filter((f) => f.kind === "file").map((f) => rowOf(f.path, "")),
            r.truncated,
          ),
        () => done([], false),
      );
    }, QUICK_OPEN_DELAY_MS);
    return () => clearTimeout(timer);
  }, [folder, query]);

  const fromRecent = !query;
  const rows = fromRecent
    ? recent.slice(0, RECENT).map((p) => rowOf(p, folder ?? ""))
    : (found?.rows ?? []);
  const current = rows.length ? Math.min(selected, rows.length - 1) : -1;

  const open = (row: Row, side: boolean) => {
    openFile(fromRecent || !folder ? row.path : `${folder}/${row.path}`, {
      edit: true,
      ...(line !== null && { line }),
      ...(column !== null && { column }),
      ...(side && { side: true }),
    });
    onClose();
  };

  const onKeyDown = (e: KeyboardEvent) => {
    const n = rows.length;
    if (e.key === "ArrowDown" && n) setSelected((current + 1) % n);
    else if (e.key === "ArrowUp" && n) setSelected((current - 1 + n) % n);
    else if (e.key === "Enter" && current >= 0) open(rows[current], e.ctrlKey || e.metaKey);
    else return;
    e.preventDefault();
  };

  const n = rows.length;
  const note = !folder
    ? "Open a session or a repository first"
    : found && !n
      ? "No files match"
      : found
        ? `${n} ${n === 1 ? "file" : "files"}`
        : "";
  const optionId = (i: number) => `${uid}o${i}`;

  return createPortal(
    <div className="modal-backdrop quickopen-backdrop">
      <div ref={ref} role="dialog" aria-modal="true" aria-label="Quick open" className="quickopen">
        <input
          type="text"
          role="combobox"
          aria-label="File name"
          aria-expanded={n > 0}
          aria-controls={`${uid}l`}
          aria-activedescendant={current >= 0 ? optionId(current) : undefined}
          aria-autocomplete="list"
          data-autofocus
          autoComplete="off"
          spellCheck={false}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={onKeyDown}
        />
        <p role="status" className="quickopen-note">
          {note}
        </p>
        {found?.truncated && <p className="quickopen-note">Showing 50; type more to narrow</p>}
        <div id={`${uid}l`} role="listbox" aria-label="Files" className="quickopen-list">
          {rows.map((row, i) => (
            // biome-ignore lint/a11y/useKeyWithClickEvents: keys are handled on the field
            <div
              key={row.path}
              id={optionId(i)}
              role="option"
              tabIndex={-1}
              aria-selected={i === current}
              aria-label={plain(row.dir ? `${row.name}, ${row.dir}` : row.name)}
              className="quickopen-row"
              onMouseDown={(e) => e.preventDefault()}
              onClick={(e) => open(row, e.ctrlKey || e.metaKey)}
            >
              <Name name={row.name} query={fromRecent ? "" : query} />
              <span className="quickopen-dir">{visibleText(row.dir)}</span>
            </div>
          ))}
        </div>
      </div>
    </div>,
    document.body,
  );
}

export default QuickOpen;
