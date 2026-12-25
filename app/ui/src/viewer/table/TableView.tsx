import { type KeyboardEvent, useCallback, useEffect, useReducer, useRef, useState } from "react";
import type { VirtuosoHandle } from "react-virtuoso";
import type { CellRef, TableInfo } from "../../api";
import { currentPlatform } from "../../keyboard";
import type { KindViewProps } from "../types";
import {
  tableClose,
  tableFind,
  tableOpen,
  tableRows,
  tableSelectSheet,
  tableSetHeader,
  tableSort,
  tableStatus,
} from "../viewerApi";
import { FindBar } from "./FindBar";
import { Grid } from "./Grid";
import { PAGE_ROWS, PageCache } from "./pages";
import { SheetTabs } from "./SheetTabs";
import { cellAddress, columnWidths, numberColumnWidth } from "./widths";
import "./table.css";

const DELIMITERS: Record<string, string> = {
  ",": "comma",
  "\t": "tab",
  ";": "semicolon",
  "|": "pipe",
};
const fmt = (n: number) => n.toLocaleString("en-US");
const count = (n: number, one: string) => `${fmt(n)} ${one}${n === 1 ? "" : "s"}`;
const clamp = (n: number, last: number) => Math.max(0, Math.min(n, last));
const problemText = (e: unknown) =>
  typeof e === "string" ? e : e instanceof Error ? e.message : "The file could not be read";

function statusLine(info: TableInfo, problem: string | null): string {
  return [
    info.counting
      ? `Counting rows… ${fmt(info.rows)}`
      : `${count(info.rows, "row")} × ${count(info.columns.length, "column")}`,
    info.format === "parquet" ? "Parquet" : info.format.toUpperCase(),
    info.delimiter && (DELIMITERS[info.delimiter] ?? info.delimiter),
    info.encoding,
    info.note,
    problem,
  ]
    .filter(Boolean)
    .join(" · ");
}

type Find = { focusKey: number; message: string | null };

export function TableView({ file, visible, reloadKey }: KindViewProps) {
  const [info, setInfo] = useState<TableInfo | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [sel, setSel] = useState<CellRef>({ row: 0, column: 0 });
  const [top, setTop] = useState(0);
  const [find, setFind] = useState<Find | null>(null);
  const [announce, setAnnounce] = useState("");
  const [poll, setPoll] = useState(0);
  const [, bump] = useReducer((n: number) => n + 1, 0);
  const cache = useRef<PageCache | null>(null);
  const range = useRef({ first: 0, last: 0 });
  const sortRef = useRef<TableInfo["sort"]>(null);
  const list = useRef<VirtuosoHandle>(null);
  const box = useRef<HTMLDivElement>(null);
  const announceTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const sized = useRef({ key: "", loaded: false, widths: [] as number[] });

  const fill = useCallback((first: number, last: number) => {
    const pages = cache.current;
    pages?.need(first, last).then(bump, (e) => {
      if (cache.current === pages) setProblem(problemText(e));
    });
  }, []);

  // A reload keeps the sort, the selected cell and the first shown row.
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new reloadKey opens the file again
  useEffect(() => {
    let live = true;
    let opened: string | null = null;
    setFailure(null);
    (async () => {
      let next = await tableOpen(file.id);
      if (!live) {
        void tableClose(next.tableId);
        return;
      }
      opened = next.tableId;
      const sort = sortRef.current;
      if (sort)
        next = await tableSort(next.tableId, sort.column, sort.descending).catch(() => next);
      if (!live) return;
      const id = next.tableId;
      cache.current = new PageCache((offset) => tableRows(id, offset, PAGE_ROWS));
      sortRef.current = next.sort;
      const last = Math.max(next.rows - 1, 0);
      const right = Math.max(next.columns.length - 1, 0);
      setSel((s) => ({ row: clamp(s.row, last), column: clamp(s.column, right) }));
      const first = clamp(range.current.first, last);
      range.current = {
        first,
        last: clamp(first + range.current.last - range.current.first, last),
      };
      setTop(first);
      setInfo(next);
      setProblem(null);
      if (next.rows > 0) fill(first, range.current.last);
    })().catch((e) => {
      if (live) setFailure(problemText(e));
    });
    return () => {
      live = false;
      if (opened) void tableClose(opened);
    };
  }, [file.id, reloadKey, fill]);

  const tableId = info?.tableId;
  const counting = info?.counting;
  // biome-ignore lint/correctness/useExhaustiveDependencies: each answer arms the next poll
  useEffect(() => {
    if (!tableId || !counting || !visible) return;
    let live = true;
    const timer = setTimeout(() => {
      tableStatus(tableId).then(
        (next) => {
          if (!live) return;
          setInfo((prev) => (prev?.tableId === tableId ? next : prev));
          setPoll((n) => n + 1);
        },
        () => {},
      );
    }, 500);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [tableId, counting, visible, poll]);

  useEffect(() => () => clearTimeout(announceTimer.current), []);

  useEffect(() => {
    if (box.current?.contains(document.activeElement)) {
      box.current
        .querySelector<HTMLElement>(`[data-cell="${sel.row}:${sel.column}"]`)
        ?.focus({ preventScroll: true });
    }
  }, [sel]);

  const reveal = (row: number, center = false) => {
    const { first, last } = range.current;
    if (!center && row > first && row < last) return;
    list.current?.scrollToIndex({
      index: row,
      align: center ? "center" : row <= first ? "start" : "end",
    });
  };

  const apply = (next: TableInfo) => {
    cache.current?.clear();
    sortRef.current = next.sort;
    setInfo(next);
    setProblem(null);
    setSel((s) => ({ row: 0, column: clamp(s.column, next.columns.length - 1) }));
    list.current?.scrollToIndex(0);
    const span = range.current.last - range.current.first;
    range.current = { first: 0, last: clamp(span, next.rows - 1) };
    if (next.rows > 0) fill(0, range.current.last);
  };
  const ask = (job: Promise<TableInfo>) => job.then(apply, (e) => setProblem(problemText(e)));

  if (failure) {
    return (
      <div className="tv">
        <p role="alert">{failure}</p>
      </div>
    );
  }
  if (!info) {
    return (
      <div className="tv">
        <p role="status">Opening…</p>
      </div>
    );
  }

  const id = info.tableId;
  const lastRow = info.rows - 1;
  const lastColumn = info.columns.length - 1;
  const row = (index: number) => cache.current?.row(index);

  const onSort = (column: number) => {
    const s = info.sort;
    if (s?.column !== column) void ask(tableSort(id, column, false));
    else if (!s.descending) void ask(tableSort(id, column, true));
    else void ask(tableSort(id, null, false));
  };

  const copy = (wholeRow: boolean) => {
    const values = row(sel.row);
    if (!values) return;
    const text = wholeRow ? values.map((v) => v ?? "").join("\t") : (values[sel.column] ?? "");
    navigator.clipboard.writeText(text).then(
      () => {
        setAnnounce("Copied");
        clearTimeout(announceTimer.current);
        announceTimer.current = setTimeout(() => setAnnounce(""), 2_000);
      },
      () => setProblem("Could not copy"),
    );
  };

  const move = (cell: CellRef) => {
    setSel(cell);
    reveal(cell.row);
  };

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const mod = currentPlatform() === "mac" ? e.metaKey : e.ctrlKey;
    const letter = (/^[a-z]$/i.test(e.key) ? e.key : e.code.replace(/^Key/, "")).toLowerCase();
    if (mod && !e.altKey && (letter === "f" || letter === "c")) {
      e.preventDefault();
      if (letter === "c") copy(e.shiftKey);
      else setFind((f) => ({ focusKey: (f?.focusKey ?? 0) + 1, message: null }));
      return;
    }
    const screen = Math.max(1, range.current.last - range.current.first);
    let { row: r, column: c } = sel;
    if (e.key === "ArrowUp") r--;
    else if (e.key === "ArrowDown") r++;
    else if (e.key === "ArrowLeft") c--;
    else if (e.key === "ArrowRight") c++;
    else if (e.key === "PageUp") r -= screen;
    else if (e.key === "PageDown") r += screen;
    else if (e.key === "Home" && mod) r = 0;
    else if (e.key === "Home") c = 0;
    else if (e.key === "End" && mod) r = lastRow;
    else if (e.key === "End") c = lastColumn;
    else return;
    e.preventDefault();
    move({ row: clamp(r, lastRow), column: clamp(c, lastColumn) });
  };

  const runFind = (query: string, backwards: boolean) => {
    const note = (message: string | null) => setFind((f) => f && { ...f, message });
    tableFind(id, query, sel, backwards).then(
      (hit) => {
        note(hit ? null : "No more matches");
        if (!hit) return;
        setSel(hit);
        reveal(hit.row, true);
        fill(hit.row, hit.row);
      },
      (e) => note(problemText(e)),
    );
  };

  const key = `${id}:${info.sheet}:${info.header}:${info.columns.map((c) => c.name).join("\u0000")}`;
  const loaded = row(0) !== undefined;
  if (sized.current.key !== key || (loaded && !sized.current.loaded)) {
    const sample = [];
    for (let i = 0; i < Math.min(200, info.rows); i++) {
      const values = row(i);
      if (values) sample.push(values);
    }
    const names = info.columns.map((c) => c.name);
    sized.current = { key, loaded, widths: columnWidths(names, sample) };
  }
  const headerSwitch = info.format === "csv" || info.format === "tsv";
  const value = row(sel.row)?.[sel.column] ?? "";

  return (
    <div className="tv">
      {(info.sheets.length > 1 || headerSwitch) && (
        <div className="tv-bar">
          {info.sheets.length > 1 && (
            <SheetTabs
              sheets={info.sheets}
              current={info.sheet}
              onSelect={(sheet) => sheet !== info.sheet && void ask(tableSelectSheet(id, sheet))}
            />
          )}
          {headerSwitch && (
            <label className="tv-switch">
              <input
                type="checkbox"
                role="switch"
                aria-checked={info.header}
                checked={info.header}
                onChange={() => void ask(tableSetHeader(id, !info.header))}
              />
              First row is header
            </label>
          )}
        </div>
      )}
      {find && (
        <FindBar
          focusKey={find.focusKey}
          message={find.message}
          onFind={runFind}
          onClose={() => {
            setFind(null);
            box.current?.querySelector<HTMLElement>('[tabindex="0"]')?.focus();
          }}
        />
      )}
      <Grid
        label={file.name}
        rows={info.rows}
        header={{
          columns: info.columns,
          sort: info.sort,
          widths: sized.current.widths,
          numWidth: numberColumnWidth(info.rows),
          onSort,
        }}
        row={row}
        selected={sel}
        top={top}
        listRef={list}
        boxRef={box}
        onSelect={setSel}
        onKeyDown={onKeyDown}
        onRange={(first, last) => {
          range.current = { first, last };
          fill(first, last);
        }}
      />
      <div className="tv-cellbar">
        <span className="tv-address">{cellAddress(sel.row, sel.column)}</span>
        <span className="tv-value">{value}</span>
      </div>
      <p className="visually-hidden" aria-live="polite">
        {announce}
      </p>
      <p className="tv-status">{statusLine(info, problem)}</p>
    </div>
  );
}

export default TableView;
