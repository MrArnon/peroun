import { useEffect, useRef, useState } from "react";
import { Virtuoso } from "react-virtuoso";
import type { Notebook } from "../../api";
import { ImageQueueContext, makeImageQueue } from "../markdown/RelativeImage";
import { languageFor } from "../tokens/languages";
import type { KindViewProps } from "../types";
import { notebookRead } from "../viewerApi";
import { Cell } from "./Cell";
import "./notebook.css";

type Shown = { notebook: Notebook; top: number; load: number };

function readError(e: unknown): string {
  if (typeof e === "string") return e;
  return e instanceof Error ? e.message : "Peroun cannot read this notebook";
}

export function NotebookView({ file, reloadKey, openFile }: KindViewProps) {
  const [shown, setShown] = useState<Shown | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [collapsed, setCollapsed] = useState(false);
  const first = useRef(0);
  const [queue] = useState(makeImageQueue);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new reloadKey reads the file again
  useEffect(() => {
    let live = true;
    notebookRead(file.id).then(
      (notebook) => {
        if (!live) return;
        const top = Math.min(first.current, Math.max(notebook.cells.length - 1, 0));
        setShown((s) => ({ notebook, top, load: (s?.load ?? 0) + 1 }));
        setError(null);
      },
      (e) => live && setError(readError(e)),
    );
    return () => {
      live = false;
    };
  }, [file.id, reloadKey]);

  const notebook = shown?.notebook;
  const language = notebook ? languageFor(notebook.language) : null;
  return (
    <div className="nb-view">
      <div className="nb-toolbar">
        <button type="button" aria-pressed={collapsed} onClick={() => setCollapsed((c) => !c)}>
          Collapse outputs
        </button>
      </div>
      {error !== null && <p role="alert">{error}</p>}
      {notebook?.truncated && (
        <p className="nb-cut">Parts of this notebook are too large to show here</p>
      )}
      {shown && notebook && (
        <ImageQueueContext.Provider value={queue}>
          <Virtuoso
            key={shown.load}
            className="nb-list"
            totalCount={notebook.cells.length}
            initialTopMostItemIndex={shown.top}
            rangeChanged={(range) => {
              first.current = range.startIndex;
            }}
            context={collapsed}
            itemContent={(index) => (
              <Cell
                cell={notebook.cells[index]}
                number={index + 1}
                language={language}
                collapsed={collapsed}
                file={file}
                openFile={openFile}
              />
            )}
          />
        </ImageQueueContext.Provider>
      )}
    </div>
  );
}

export default NotebookView;
