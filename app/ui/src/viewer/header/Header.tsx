import { useEffect, useRef } from "react";
import { type ViewerFile, viewerOpenDefault } from "../../api";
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

export function Header(props: { file: ViewerFile; cwd: string | null; onReload: () => void }) {
  const { file, onReload } = props;
  const { notice, run } = useNotice();
  const bar = useRef<HTMLDivElement>(null);
  const { id, quickLook } = file;

  // ⌘Y works anywhere in the view, which is the header's parent.
  useEffect(() => {
    const view = bar.current?.parentElement;
    if (!view || !quickLook) return;
    const onKey = (e: KeyboardEvent) => {
      if (!e.metaKey || e.code !== "KeyY") return;
      e.preventDefault();
      run(() => viewerQuickLook(id));
    };
    view.addEventListener("keydown", onKey);
    return () => view.removeEventListener("keydown", onKey);
  }, [id, quickLook, run]);

  return (
    <>
      <div ref={bar} className="viewer-header" role="toolbar" aria-label={file.name}>
        <strong className="viewer-name">{file.name}</strong>
        <span className="viewer-location" title={file.path}>
          {location(file)}
        </span>
        <span className="viewer-kind">{kindLabel(file)}</span>
        <span className="viewer-size">{formatSize(file.bytes)}</span>
        <button type="button" onClick={() => run(() => viewerOpenDefault(id))}>
          Open in default app
        </button>
        <button type="button" onClick={() => run(() => viewerReveal(id))}>
          Show in folder
        </button>
        {quickLook && (
          <button type="button" onClick={() => run(() => viewerQuickLook(id))}>
            Quick preview
          </button>
        )}
        <button type="button" onClick={onReload}>
          Reload
        </button>
      </div>
      <p className="viewer-notice" role="status">
        {notice}
      </p>
    </>
  );
}
