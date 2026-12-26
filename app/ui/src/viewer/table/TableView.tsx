import {
  type FocusEvent,
  type KeyboardEvent,
  useCallback,
  useEffect,
  useId,
  useReducer,
  useRef,
  useState,
} from "react";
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
const command = (e: KeyboardEvent, letter: string) => {
  const mod = currentPlatform() === "mac" ? e.metaKey : e.ctrlKey;
  const key = (/^[a-z]$/i.test(e.key) ? e.key : e.code.replace(/^Key/, "")).toLowerCase();
  return mod && !e.altKey && key === letter;
};
const problemText = (e: unknown) =>
  typeof e === "string" ? e : e instanceof Error ? e.message : "The file could not be read";
// The core closes the least recently used table past its limit; the tab then opens it again.
const CLOSED = "This table is closed";

function statusLine(info: TableInfo): string {
  return [
    info.counting
      ? `Counting rows… ${fmt(info.rows)}`
      : `${count(info.rows, "row")} × ${count(info.columns.length, "column")}`,
    info.format === "parquet" ? "Parquet" : info.format.toUpperCase(),
    info.delimiter && (DELIMITERS[info.delimiter] ?? info.delimiter),
    info.encoding,
    info.note,
  ]
    .filter(Boolean)
    .join(" · ");
}

type Find = { focusKey: number; message: string | null };
type FocusMode = "none" | "cell" | "head";

export function TableView({ file, visible, reloadKey }: KindViewProps) {
  const [info, setInfo] = useState<TableInfo | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [sel, setSel] = useState<CellRef>({ row: 0, column: 0 });
  const [top, setTop] = useState(0);
  const [find, setFind] = useState<Find | null>(null);
  const [announce, setAnnounce] = useState("");
  const [poll, setPoll] = useState(0);
  const [reopen, setReopen] = useState(0);
  const [, bump] = useReducer((n: number) => n + 1, 0);
  const cache = useRef<PageCache | null>(null);
  const range = useRef({ first: 0, last: 0 });
  const sortRef = useRef<TableInfo["sort"]>(null);
  const list = useRef<VirtuosoHandle>(null);
  const box = useRef<HTMLDivElement>(null);
  const scroller = useRef<HTMLElement | null>(null);
  const focusMode = useRef<FocusMode>("none");
  // Until the user picks a cell, find starts at the first cell and includes it.
  const chosen = useRef(false);
  // The table id actions may use; null while a reload reopens the file.
  const liveId = useRef<string | null>(null);
  const pollProblem = useRef<string | null>(null);
  const gridId = useId();
  const announceTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const sized = useRef({ key: "", loaded: false, widths: [] as number[] });

  const fail = useCallback((e: unknown) => {
    const text = problemText(e);
    if (text !== CLOSED) return setProblem(text);
    liveId.current = null;
    setReopen((n) => n + 1);
  }, []);

  const fill = useCallback(
    (first: number, last: number) => {
      const pages = cache.current;
      pages?.need(first, last).then(bump, (e) => {
        if (cache.current === pages) fail(e);
      });
    },
    [fail],
  );

  // A reload keeps the sort, the selected cell and the first shown row.
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new reloadKey or reopen opens the file again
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
      liveId.current = id;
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
      liveId.current = null;
      cache.current = null;
      if (opened) void tableClose(opened);
    };
  }, [file.id, reloadKey, reopen, fill]);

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
          setProblem((p) => (p === pollProblem.current ? null : p));
          setPoll((n) => n + 1);
        },
        (e) => {
          if (!live) return;
          if (problemText(e) === CLOSED) return fail(e);
          pollProblem.current = problemText(e);
          setProblem(pollProblem.current);
          setPoll((n) => n + 1);
        },
      );
    }, 500);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [tableId, counting, visible, poll]);

  useEffect(() => () => clearTimeout(announceTimer.current), []);

  // The selected cell may mount only after the list scrolls to it, so it takes focus when it mounts.
  const selectedRef = useCallback((el: HTMLDivElement | null) => {
    const active = document.activeElement;
    if (!el || focusMode.current !== "cell" || el === active) return;
    if (active && active !== document.body && !box.current?.contains(active)) return;
    el.focus({ preventScroll: true });
  }, []);

  const onFocusOut = (e: FocusEvent<HTMLDivElement>) => {
    const to = e.relatedTarget;
    const away = to instanceof Node ? !box.current?.contains(to) : e.target.isConnected;
    if (away) focusMode.current = "none";
  };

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
    chosen.current = false;
    list.current?.scrollToIndex(0);
    const span = range.current.last - range.current.first;
    range.current = { first: 0, last: clamp(span, next.rows - 1) };
    if (next.rows > 0) fill(0, range.current.last);
  };
  // A late answer for a table a reload has since closed is dropped.
  const ask = (run: (id: string) => Promise<TableInfo>) => {
    const asked = liveId.current;
    if (!asked) return;
    run(asked).then(
      (next) => liveId.current === asked && apply(next),
      (e) => liveId.current === asked && fail(e),
    );
  };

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

  const lastRow = info.rows - 1;
  const lastColumn = info.columns.length - 1;
  const row = (index: number) => cache.current?.row(index);

  const onSort = (column: number) => {
    const s = info.sort;
    if (s?.column !== column) ask((id) => tableSort(id, column, false));
    else if (!s.descending) ask((id) => tableSort(id, column, true));
    else ask((id) => tableSort(id, null, false));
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

  const numWidth = numberColumnWidth(info.rows);
  const revealColumn = (column: number) => {
    const el = scroller.current;
    const widths = sized.current.widths;
    if (!el) return;
    let left = numWidth;
    for (let i = 0; i < column; i++) left += widths[i] ?? 0;
    const right = left + (widths[column] ?? 0);
    if (left - numWidth < el.scrollLeft) el.scrollLeft = left - numWidth;
    else if (right > el.scrollLeft + el.clientWidth) el.scrollLeft = right - el.clientWidth;
  };

  const select = (cell: CellRef) => {
    chosen.current = true;
    setSel(cell);
  };

  const move = (cell: CellRef) => {
    select(cell);
    reveal(cell.row);
    revealColumn(cell.column);
  };

  const focusHead = (column: number) =>
    box.current
      ?.querySelector<HTMLElement>(`[data-head="${column}"]`)
      ?.focus({ preventScroll: true });

  const onHeadKey = (e: KeyboardEvent<HTMLDivElement>, column: number) => {
    if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
      const c = clamp(column + (e.key === "ArrowLeft" ? -1 : 1), lastColumn);
      chosen.current = true;
      setSel((s) => ({ ...s, column: c }));
      revealColumn(c);
      focusHead(c);
    } else if (e.key === "ArrowDown" && lastRow >= 0) {
      focusMode.current = "cell";
      move({ row: 0, column });
      box.current
        ?.querySelector<HTMLElement>(`[data-cell="0:${column}"]`)
        ?.focus({ preventScroll: true });
    } else return;
    e.preventDefault();
  };

  const openFind = () => setFind((f) => ({ focusKey: (f?.focusKey ?? 0) + 1, message: null }));

  const onRootKey = (e: KeyboardEvent<HTMLDivElement>) => {
    if (!command(e, "f")) return;
    e.preventDefault();
    openFind();
  };

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const head = (e.target as HTMLElement).closest?.<HTMLElement>("[data-head]");
    if (head) return onHeadKey(e, Number(head.dataset.head));
    if (command(e, "c")) {
      e.preventDefault();
      copy(e.shiftKey);
      return;
    }
    const mod = currentPlatform() === "mac" ? e.metaKey : e.ctrlKey;
    if (e.key === "ArrowUp" && sel.row === 0 && !mod) {
      e.preventDefault();
      focusHead(sel.column);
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
    const asked = liveId.current;
    if (!asked) return;
    tableFind(asked, query, chosen.current ? sel : null, backwards).then(
      (hit) => {
        if (liveId.current !== asked) return;
        note(hit ? null : "No more matches");
        if (!hit) return;
        select(hit);
        reveal(hit.row, true);
        revealColumn(hit.column);
        fill(hit.row, hit.row);
      },
      (e) => {
        if (problemText(e) === CLOSED) fail(e);
        else note(problemText(e));
      },
    );
  };

  const key = `${info.tableId}:${info.sheet}:${info.header}:${info.columns.map((c) => c.name).join("\u0000")}`;
  const start = row(0) ? 0 : range.current.first;
  const loaded = row(start) !== undefined;
  if (sized.current.key !== key || (loaded && !sized.current.loaded)) {
    const sample = [];
    for (let i = start; i < Math.min(start + 200, info.rows); i++) {
      const values = row(i);
      if (values) sample.push(values);
    }
    const names = info.columns.map((c) => c.name);
    sized.current = { key, loaded, widths: columnWidths(names, sample) };
  }
  const headerSwitch = info.format === "csv" || info.format === "tsv";
  const empty = info.rows === 0 || info.columns.length === 0;
  const value = row(sel.row)?.[sel.column] ?? "";

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: find opens from anywhere in the view
    <div className="tv" onKeyDown={onRootKey}>
      <div className="tv-bar">
        {info.sheets.length > 1 && (
          <SheetTabs
            sheets={info.sheets}
            current={info.sheet}
            controls={gridId}
            onSelect={(sheet) => sheet !== info.sheet && ask((id) => tableSelectSheet(id, sheet))}
          />
        )}
        {headerSwitch && (
          <label className="tv-switch">
            <input
              type="checkbox"
              role="switch"
              aria-checked={info.header}
              checked={info.header}
              onChange={() => ask((id) => tableSetHeader(id, !info.header))}
            />
            First row is header
          </label>
        )}
        <div className="tv-actions">
          <button
            type="button"
            className="toolbar-button"
            disabled={empty}
            onClick={() => copy(true)}
          >
            Copy row
          </button>
          <button type="button" className="toolbar-button" onClick={openFind}>
            Find
          </button>
        </div>
      </div>
      {find && (
        <FindBar
          focusKey={find.focusKey}
          message={find.message}
          onFind={runFind}
          onClose={() => {
            setFind(null);
            focusMode.current = "cell";
            const cell = box.current?.querySelector<HTMLElement>('[data-cell][tabindex="0"]');
            if (cell) cell.focus();
            else focusHead(sel.column);
          }}
        />
      )}
      <Grid
        id={gridId}
        label={file.name}
        rows={info.rows}
        header={{
          columns: info.columns,
          sort: info.sort,
          widths: sized.current.widths,
          numWidth,
          selectedColumn: sel.column,
          onSort,
        }}
        row={row}
        selected={sel}
        top={top}
        listRef={list}
        boxRef={box}
        scroller={scroller}
        selectedRef={selectedRef}
        onSelect={select}
        onKeyDown={onKeyDown}
        onFocusIn={(e) => {
          focusMode.current = (e.target as HTMLElement).closest("[data-head]") ? "head" : "cell";
        }}
        onFocusOut={onFocusOut}
        onRange={(first, last) => {
          range.current = { first, last };
          fill(first, last);
        }}
      />
      <div className="tv-cellbar">
        <span className="tv-address">{empty ? "" : cellAddress(sel.row, sel.column)}</span>
        <span className="tv-value">{empty ? "" : value}</span>
      </div>
      <p className="visually-hidden" aria-live="polite">
        {announce}
      </p>
      <p className="tv-status">
        {statusLine(info)}
        {problem && " · "}
        <span role="status">{problem}</span>
      </p>
    </div>
  );
}

export default TableView;
