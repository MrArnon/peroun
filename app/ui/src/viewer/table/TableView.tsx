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
import { type CellRef, type QueryTool, type TableInfo, viewerOpenDefault } from "../../api";
import { currentPlatform } from "../../keyboard";
import type { KindViewProps } from "../types";
import {
  queryTool,
  tableClose,
  tableFilter,
  tableFind,
  tableOpen,
  tableRows,
  tableSelectSheet,
  tableSetHeader,
  tableSort,
  tableStatus,
} from "../viewerApi";
import { AnyCell } from "./AnyCell";
import { FilterField } from "./FilterRow";
import { FindBar } from "./FindBar";
import {
  blankCond,
  blankFilters,
  type Cond,
  FILTERS_MAX,
  type Filters,
  isSet,
  setCount,
  toFilter,
} from "./filters";
import { Grid } from "./Grid";
import { BACK_TO_FILE, CLEAR_FILTERS, FILTER_DEBOUNCE_MS, READ_APART } from "./limits";
import { PAGE_ROWS, PageCache } from "./pages";
import { SheetTabs } from "./SheetTabs";
import { sqlDrafts } from "./sql/drafts";
import { SqlBarSlot } from "./sql/SqlBarSlot";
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
// The reader process's answers that end the view until a reload.
const READER_LINES = new Set([
  "This file is too large or too damaged to read here",
  "Closed to make room; Reload",
]);
const ends = (e: unknown) => problemText(e) === CLOSED || READER_LINES.has(problemText(e));
const NO_TOOL: QueryTool = {
  found: false,
  path: null,
  version: null,
  usable: false,
  line: null,
  chosen: false,
  spreadsheet: false,
};
// The rows the grid shows: the filtered ones while a filter holds.
const shownRows = (info: TableInfo) => info.filtered ?? info.rows;
const serialised = (f: Filters) => JSON.stringify(toFilter(f));

function rowsPart(info: TableInfo): string {
  if (info.filtering) return `Filtering… ${fmt(info.filtered ?? 0)} rows read`;
  if (info.filtered != null) return `${fmt(info.filtered)} of ${count(info.rows, "row")}`;
  return info.counting
    ? `Counting rows… ${fmt(info.rows)}`
    : `${count(info.rows, "row")} × ${count(info.columns.length, "column")}`;
}

function statusRest(info: TableInfo): string {
  return [
    info.format === "parquet" ? "Parquet" : info.format.toUpperCase(),
    info.delimiter && (DELIMITERS[info.delimiter] ?? info.delimiter),
    info.encoding,
    info.note,
    info.isolated && READ_APART,
  ]
    .filter(Boolean)
    .join(" · ");
}

function sqlReason(info: TableInfo, tool: QueryTool | null): string | null {
  if (!tool) return "";
  if (!tool.usable)
    return (
      tool.line ??
      (tool.found ? "This query tool is too old for safe use here" : "No query tool found")
    );
  const sheet = info.format === "xlsx" || info.format === "xlsm";
  const plain = info.format === "csv" || info.format === "tsv" || info.format === "parquet";
  return plain || (sheet && tool.spreadsheet && !info.isolated)
    ? null
    : "Your query tool has no reader for this format here";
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
  const whyId = useId();
  const filterButtonRef = useRef<HTMLButtonElement>(null);
  const announceTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const sized = useRef({ key: "", loaded: false, widths: [] as number[] });
  const [filterRow, setFilterRow] = useState(false);
  const [filters, setFiltersState] = useState<Filters>(() => blankFilters(0));
  const filtersRef = useRef(filters);
  // The filter the core holds for the shown table, as sent
  const sent = useRef(serialised(filters));
  const filterTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const [tool, setTool] = useState<QueryTool | null>(null);
  const [sqlOpen, setSqlOpen] = useState(false);
  // The file's table while a query result shows in its place
  const [base, setBase] = useState<TableInfo | null>(null);
  const baseRef = useRef<TableInfo | null>(null);
  const resultId = useRef<string | null>(null);
  const fileFilters = useRef<{ filters: Filters; sent: string } | null>(null);
  const infoRef = useRef<TableInfo | null>(null);
  infoRef.current = info;
  const mounted = useRef(true);
  const draftOf = useRef<string | null>(null);

  const setFilters = useCallback((f: Filters) => {
    filtersRef.current = f;
    setFiltersState(f);
  }, []);

  const fail = useCallback((e: unknown) => {
    const text = problemText(e);
    if (READER_LINES.has(text)) return setFailure(text);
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

  // A reload keeps the sort, the filters, the selected cell and the first shown row.
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new reloadKey or reopen opens the file again
  useEffect(() => {
    let live = true;
    let opened: string | null = null;
    setFailure(null);
    // A reload shows the file again, with the filters it had.
    const held = fileFilters.current;
    fileFilters.current = null;
    if (held) setFilters(held.filters);
    baseRef.current = null;
    setBase(null);
    (async () => {
      let next = await tableOpen(file.id);
      if (!live) {
        void tableClose(next.tableId);
        return;
      }
      opened = next.tableId;
      const before = draftOf.current;
      const draft = before === null ? undefined : sqlDrafts.get(before);
      if (before !== null) sqlDrafts.delete(before);
      if (draft !== undefined) sqlDrafts.set(opened, draft);
      draftOf.current = opened;
      const sort = sortRef.current;
      if (sort)
        next = await tableSort(next.tableId, sort.column, sort.descending).catch(() => next);
      const filter = toFilter(filtersRef.current);
      sent.current = "null";
      if (filter && live)
        next = await tableFilter(next.tableId, filter).then(
          (f) => {
            sent.current = JSON.stringify(filter);
            return f;
          },
          () => next,
        );
      if (!live) return;
      const id = next.tableId;
      liveId.current = id;
      cache.current = new PageCache((offset) => tableRows(id, offset, PAGE_ROWS));
      sortRef.current = next.sort;
      const last = Math.max(shownRows(next) - 1, 0);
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
      if (shownRows(next) > 0) fill(first, range.current.last);
    })().catch((e) => {
      if (live) setFailure(problemText(e));
    });
    return () => {
      live = false;
      liveId.current = null;
      cache.current = null;
      clearTimeout(filterTimer.current);
      if (opened) void tableClose(opened);
      if (resultId.current) void tableClose(resultId.current).catch(() => {});
      resultId.current = null;
    };
  }, [file.id, reloadKey, reopen, fill]);

  useEffect(() => {
    mounted.current = true;
    let live = true;
    Promise.resolve()
      .then(() => queryTool())
      .then(
        (t) => live && setTool(t ?? NO_TOOL),
        () => live && setTool(NO_TOOL),
      );
    return () => {
      live = false;
      mounted.current = false;
      if (draftOf.current !== null) sqlDrafts.delete(draftOf.current);
    };
  }, []);

  const tableId = info?.tableId;
  const counting = info?.counting;
  const filtering = info?.filtering;
  // biome-ignore lint/correctness/useExhaustiveDependencies: each answer arms the next poll
  useEffect(() => {
    if (!tableId || !(counting || filtering) || !visible) return;
    let live = true;
    const timer = setTimeout(() => {
      tableStatus(tableId).then(
        (next) => {
          if (!live || liveId.current !== tableId) return;
          setInfo((prev) => (prev?.tableId === tableId ? next : prev));
          setProblem((p) => (p === pollProblem.current ? null : p));
          // The rows a running filter found so far change under the shown ones.
          if (filtering || next.filtering) {
            cache.current?.stale();
            fill(range.current.first, range.current.last);
          }
          setPoll((n) => n + 1);
        },
        (e) => {
          if (!live) return;
          if (ends(e)) return fail(e);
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
  }, [tableId, counting, filtering, visible, poll]);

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
    infoRef.current = next;
    setInfo(next);
    setProblem(null);
    setSel((s) => ({ row: 0, column: clamp(s.column, next.columns.length - 1) }));
    chosen.current = false;
    list.current?.scrollToIndex(0);
    const span = range.current.last - range.current.first;
    range.current = { first: 0, last: clamp(span, shownRows(next) - 1) };
    if (shownRows(next) > 0) fill(0, range.current.last);
  };
  // Shows another table of this view: a query result, or the file again.
  const attach = (next: TableInfo) => {
    const id = next.tableId;
    liveId.current = id;
    cache.current = new PageCache((offset) => tableRows(id, offset, PAGE_ROWS));
    apply(next);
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

  const sendFilter = (f: Filters) => {
    clearTimeout(filterTimer.current);
    const asked = liveId.current;
    const key = serialised(f);
    if (!asked || key === sent.current) return;
    const before = sent.current;
    sent.current = key;
    tableFilter(asked, toFilter(f)).then(
      (next) => liveId.current === asked && apply(next),
      (e) => {
        if (liveId.current !== asked) return;
        if (sent.current === key) sent.current = before;
        fail(e);
      },
    );
  };
  const changeFilters = (f: Filters, now: boolean) => {
    setFilters(f);
    clearTimeout(filterTimer.current);
    if (now) sendFilter(f);
    else filterTimer.current = setTimeout(() => sendFilter(filtersRef.current), FILTER_DEBOUNCE_MS);
  };
  const condOf = (column: number) => filters.columns[column] ?? blankCond();
  const changeCond = (column: number, cond: Cond, now: boolean) => {
    const columns = (infoRef.current?.columns ?? []).map(
      (_, i) => filtersRef.current.columns[i] ?? blankCond(),
    );
    columns[column] = cond;
    changeFilters({ ...filtersRef.current, columns }, now);
  };
  // The core drops the filter when the sheet or the header row changes.
  const resetFilters = () => {
    clearTimeout(filterTimer.current);
    setFilters(blankFilters(0));
    sent.current = "null";
  };
  const clearFilters = () => {
    resetFilters();
    sent.current = "";
    sendFilter(blankFilters(0));
  };

  const showResult = (next: TableInfo) => {
    if (!mounted.current) return void tableClose(next.tableId).catch(() => {});
    clearTimeout(filterTimer.current);
    if (!baseRef.current && infoRef.current) {
      baseRef.current = infoRef.current;
      fileFilters.current = { filters: filtersRef.current, sent: sent.current };
    }
    setBase(baseRef.current);
    resultId.current = next.tableId;
    resetFilters();
    attach(next);
  };
  const leaveResult = (close: boolean) => {
    const id = resultId.current;
    const file = baseRef.current;
    if (!id || !file || !mounted.current) return;
    if (close) void tableClose(id).catch(() => {});
    clearTimeout(filterTimer.current);
    resultId.current = null;
    baseRef.current = null;
    setBase(null);
    const held = fileFilters.current;
    fileFilters.current = null;
    if (held) {
      setFilters(held.filters);
      sent.current = held.sent;
    }
    attach(file);
  };

  if (failure) {
    return (
      <div className="tv">
        <div className="tv-failed">
          <p role="alert">{failure}</p>
          {READER_LINES.has(failure) && (
            <p>
              <button type="button" onClick={() => void viewerOpenDefault(file.id).catch(() => {})}>
                Open in default app
              </button>{" "}
              <button type="button" onClick={() => setReopen((n) => n + 1)}>
                Reload
              </button>
            </p>
          )}
        </div>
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

  const rowCount = shownRows(info);
  const lastRow = rowCount - 1;
  const lastColumn = info.columns.length - 1;
  const row = (index: number) => cache.current?.row(index);

  const onSort = (column: number) => {
    // The clicked header becomes the column's tab stop.
    setSel((c) => ({ ...c, column }));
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

  const toggleFilterRow = () => {
    const at = document.activeElement;
    // Focus in the row would fall to the page when the row unmounts.
    if (filterRow && at instanceof HTMLElement && at.closest(".tv-filter, .tv-any"))
      filterButtonRef.current?.focus();
    setFilterRow(!filterRow);
  };

  const openFind = () => setFind((f) => ({ focusKey: (f?.focusKey ?? 0) + 1, message: null }));

  const onRootKey = (e: KeyboardEvent<HTMLDivElement>) => {
    if (command(e, "f")) openFind();
    else if (command(e, "l") && e.shiftKey) toggleFilterRow();
    else return;
    e.preventDefault();
  };

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if ((e.target as HTMLElement).closest?.(".tv-filter")) return;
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
        if (ends(e)) fail(e);
        else note(problemText(e));
      },
    );
  };

  const key = `${info.tableId}:${info.sheet}:${info.header}:${info.columns.map((c) => c.name).join("\u0000")}`;
  const start = row(0) ? 0 : range.current.first;
  const loaded = row(start) !== undefined;
  if (sized.current.key !== key || (loaded && !sized.current.loaded)) {
    const sample = [];
    for (let i = start; i < Math.min(start + 200, rowCount); i++) {
      const values = row(i);
      if (values) sample.push(values);
    }
    const names = info.columns.map((c) => c.name);
    sized.current = { key, loaded, widths: columnWidths(names, sample) };
  }
  const headerSwitch = !base && (info.format === "csv" || info.format === "tsv");
  const empty = rowCount === 0 || info.columns.length === 0;
  const value = row(sel.row)?.[sel.column] ?? "";
  const fileInfo = base ?? info;
  const why = sqlReason(fileInfo, tool);
  const full = setCount(filters) >= FILTERS_MAX;
  const held = info.filtered != null || !!info.filtering;
  const rest = statusRest(info);

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: find and the filter row open from anywhere in the view
    <div className="tv" onKeyDown={onRootKey}>
      <div className="tv-bar">
        {!base && info.sheets.length > 1 && (
          <SheetTabs
            sheets={info.sheets}
            current={info.sheet}
            controls={gridId}
            onSelect={(sheet) => {
              if (sheet === info.sheet) return;
              resetFilters();
              ask((id) => tableSelectSheet(id, sheet));
            }}
          />
        )}
        {headerSwitch && (
          <label className="tv-switch">
            <input
              type="checkbox"
              role="switch"
              aria-checked={info.header}
              checked={info.header}
              onChange={() => {
                resetFilters();
                ask((id) => tableSetHeader(id, !info.header));
              }}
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
          <button
            type="button"
            className="toolbar-button"
            ref={filterButtonRef}
            aria-pressed={filterRow}
            onClick={toggleFilterRow}
          >
            Filter
          </button>
          <span title={why || undefined}>
            <button
              type="button"
              className="toolbar-button"
              aria-pressed={sqlOpen && why === null}
              disabled={why !== null}
              aria-describedby={why ? whyId : undefined}
              onClick={() => setSqlOpen((on) => !on)}
            >
              SQL
            </button>
            {why && (
              <span id={whyId} className="visually-hidden">
                {why}
              </span>
            )}
          </span>
          {base && (
            <button type="button" className="toolbar-button" onClick={() => leaveResult(true)}>
              {BACK_TO_FILE}
            </button>
          )}
        </div>
      </div>
      {sqlOpen && why === null && tool && (
        <SqlBarSlot
          info={fileInfo}
          tool={tool}
          onResult={(r) => (r ? showResult(r) : leaveResult(false))}
        />
      )}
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
      {filterRow && (
        <AnyCell
          value={filters.any}
          onChange={(any, now) => changeFilters({ ...filtersRef.current, any }, now)}
        />
      )}
      <Grid
        id={gridId}
        label={file.name}
        rows={rowCount}
        header={{
          columns: info.columns,
          sort: info.sort,
          widths: sized.current.widths,
          numWidth,
          selectedColumn: sel.column,
          onSort,
          filter: filterRow
            ? (column) => (
                <FilterField
                  column={info.columns[column]}
                  cond={condOf(column)}
                  locked={full && !isSet(condOf(column))}
                  onChange={(cond, now) => changeCond(column, cond, now)}
                />
              )
            : undefined,
        }}
        row={row}
        number={(index) => cache.current?.number(index)}
        selected={sel}
        top={top}
        listRef={list}
        boxRef={box}
        scroller={scroller}
        selectedRef={selectedRef}
        onSelect={select}
        onKeyDown={onKeyDown}
        onFocusIn={(e) => {
          const at = e.target as HTMLElement;
          focusMode.current = at.closest(".tv-filter")
            ? "none"
            : at.closest("[data-head]")
              ? "head"
              : "cell";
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
        {/* One element throughout, so it is already in the tree when it turns live. */}
        <span role={filterRow || held ? "status" : undefined}>
          {rowsPart(info)}
          {rest && ` · ${rest}`}
        </span>
        {held && (
          <>
            {" "}
            <button type="button" className="tv-link" onClick={clearFilters}>
              {CLEAR_FILTERS}
            </button>
          </>
        )}
        {problem && " · "}
        <span role="status">{problem}</span>
      </p>
    </div>
  );
}

export default TableView;
