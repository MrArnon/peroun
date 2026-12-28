import { type KeyboardEvent as ReactKeyboardEvent, useEffect, useRef, useState } from "react";
import { type ViewerFile, viewerOpen, viewerOpenDefault } from "../../api";
import { currentPlatform } from "../../keyboard";
import { openWithChoices } from "../../ui/openWith";
import { languageFor, languageName } from "../tokens/languages";
import { viewerQuickLook, viewerReveal } from "../viewerApi";
import { useNotice } from "./useNotice";

const UNITS = ["KB", "MB", "GB", "TB"];

export function formatSize(bytes: number): string {
  if (bytes < 1000) return `${bytes} B`;
  let value = bytes / 1000;
  let unit = 0;
  while (value >= 999.5 && unit < UNITS.length - 1) {
    value /= 1000;
    unit++;
  }
  return `${value < 9.95 ? value.toFixed(1) : Math.round(value)} ${UNITS[unit]}`;
}

export function location(file: ViewerFile): string {
  return file.relative ?? file.path;
}

const TABLES: Record<string, string> = {
  csv: "CSV",
  tsv: "TSV",
  tab: "TSV",
  parquet: "Parquet",
  xlsx: "Spreadsheet",
  xlsm: "Spreadsheet",
  xlsb: "Spreadsheet",
  ods: "Spreadsheet",
};

const KINDS: Record<string, string> = {
  image: "Image",
  pdf: "PDF",
  markdown: "Markdown",
  html: "HTML",
  notebook: "Notebook",
  docx: "Document",
  pptx: "Slides",
};

export function kindLabel(file: ViewerFile): string {
  let detail: string | null | undefined;
  if (file.kind === "code") detail = languageName(languageFor(file.language));
  else if (file.kind === "table") detail = TABLES[file.language?.toLowerCase() ?? ""];
  else return KINDS[file.kind] ?? "File";
  const base = file.kind === "code" ? "Code" : "Table";
  return detail ? `${base} · ${detail}` : base;
}

const printable = (key: string) => key.length === 1 && key >= " " && key <= "~";

const isQuickKey = (e: KeyboardEvent) =>
  e.metaKey &&
  !e.shiftKey &&
  !e.altKey &&
  !e.ctrlKey &&
  (printable(e.key) ? e.key.toLowerCase() === "y" : e.code === "KeyY");

const isEditKey = (e: KeyboardEvent) =>
  (currentPlatform() === "mac" ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey) &&
  !e.shiftKey &&
  !e.altKey &&
  (printable(e.key) ? e.key.toLowerCase() === "e" : e.code === "KeyE");

const MOVES: Record<string, (at: number, count: number) => number> = {
  ArrowRight: (at, count) => (at + 1) % count,
  ArrowLeft: (at, count) => (at - 1 + count) % count,
  Home: () => 0,
  End: (_, count) => count - 1,
};

export function Header(props: {
  file: ViewerFile;
  cwd: string | null;
  onReload: () => void;
  onEdit?: () => void;
}) {
  const { file, onReload, onEdit } = props;
  const { notice, run, show } = useNotice();
  const bar = useRef<HTMLDivElement>(null);
  const [stop, setStop] = useState(0);
  const { id, quickLook } = file;

  // ⌘Y works anywhere in the view, which is the header's parent.
  useEffect(() => {
    const view = bar.current?.parentElement;
    if (!view || !quickLook) return;
    const onKey = (e: KeyboardEvent) => {
      if (!isQuickKey(e)) return;
      e.preventDefault();
      run(() => viewerQuickLook(id));
    };
    view.addEventListener("keydown", onKey);
    return () => view.removeEventListener("keydown", onKey);
  }, [id, quickLook, run]);

  // ⌘E (Ctrl+E) edits from anywhere in the view, as ⌘Y previews.
  useEffect(() => {
    const view = bar.current?.parentElement;
    if (!view || !onEdit) return;
    const onKey = (e: KeyboardEvent) => {
      if (!isEditKey(e)) return;
      e.preventDefault();
      onEdit();
    };
    view.addEventListener("keydown", onKey);
    return () => view.removeEventListener("keydown", onKey);
  }, [onEdit]);

  const actions: [string, () => void][] = [];
  if (onEdit) actions.push(["Edit", onEdit]);
  actions.push(["Open in default app", () => run(() => viewerOpenDefault(id))]);
  // A fresh id: the pick closes it, and the tab keeps its own.
  for (const c of openWithChoices(() => viewerOpen(file.path).then((f) => f.id), show)) {
    actions.push([String(c.label), c.run]);
  }
  actions.push(["Show in folder", () => run(() => viewerReveal(id))]);
  if (quickLook) actions.push(["Quick preview", () => run(() => viewerQuickLook(id))]);
  actions.push(["Reload", onReload]);
  const current = Math.min(stop, actions.length - 1);

  const onKeyDown = (e: ReactKeyboardEvent) => {
    const move = MOVES[e.key];
    const buttons = bar.current?.querySelectorAll("button");
    if (!move || !buttons) return;
    e.preventDefault();
    buttons[move(current, buttons.length)]?.focus();
  };

  return (
    <>
      <div
        ref={bar}
        className="viewer-header"
        role="toolbar"
        aria-label={file.name}
        onKeyDown={onKeyDown}
      >
        <strong className="viewer-name">{file.name}</strong>
        <span className="viewer-location" title={file.path}>
          {location(file)}
        </span>
        <span className="viewer-kind">{kindLabel(file)}</span>
        <span className="viewer-size">{formatSize(file.bytes)}</span>
        {actions.map(([label, act], at) => (
          <button
            key={label}
            type="button"
            tabIndex={at === current ? 0 : -1}
            onFocus={() => setStop(at)}
            onClick={act}
          >
            {label}
          </button>
        ))}
      </div>
      <p className="viewer-notice" role="status">
        {notice}
      </p>
    </>
  );
}
