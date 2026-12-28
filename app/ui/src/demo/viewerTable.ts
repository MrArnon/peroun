import type { CellRef, ColumnType, TableFilter, TableInfo, TableRows } from "../api";

type Cell = string | null;
type Sheet = { name: string; columns: { name: string; type: ColumnType }[]; rows: Cell[][] };

/** A table the fake core holds: small sheets in full, or a large CSV drawn row by row. */
export type FakeTable = {
  info: Omit<TableInfo, "tableId">;
  sheets?: Sheet[];
  draw?: (row: number, sorted: boolean) => Cell[];
  /** A filter keeps every `step`th row from `first`, as many as its conditions allow. */
  filterable?: { step: number; first: number };
};

// The rows a filter of this many conditions keeps, out of the scene's 12,345.
const KEPT = [0, 4_321, 1_234, 321, 42];

const REGIONS = ["north", "south", "east", "west", "central"];
const STATUSES = ["paid", "open", "refunded"];
const day = (n: number) => new Date(Date.UTC(2026, 0, 1) + (n % 365) * 86_400_000);

// Row `row` of the export; sorted by amount, the amounts climb and the rest stays mixed.
function orderRow(row: number, sorted: boolean): Cell[] {
  const mix = (row * 2_654_435_761) % 1_000_003;
  const amount = sorted ? 0.5 + row * 0.004 : (mix % 250_000) / 100;
  return [
    String(100_001 + (sorted ? mix : row)),
    day(sorted ? mix : row)
      .toISOString()
      .slice(0, 10),
    REGIONS[mix % REGIONS.length],
    amount.toFixed(2),
    mix % 97 === 0 ? null : STATUSES[mix % STATUSES.length],
  ];
}

export const ORDERS: FakeTable = {
  info: {
    format: "csv",
    sheets: [],
    sheet: 0,
    columns: [
      { name: "order_id", type: "number" },
      { name: "placed", type: "date" },
      { name: "region", type: "text" },
      { name: "amount", type: "number" },
      { name: "status", type: "text" },
    ],
    rows: 1_200_000,
    counting: true,
    header: true,
    delimiter: ",",
    encoding: "UTF-8",
    sort: null,
    note: null,
  },
  draw: orderRow,
};

// The two sheets of the spreadsheet fixture, as the reader shows their cached values.
const DATA: Sheet = {
  name: "Data",
  columns: [
    { name: "name", type: "text" },
    { name: "day", type: "date" },
    { name: "amount", type: "number" },
    { name: "ratio", type: "mixed" },
  ],
  rows: [
    ["first", "2026-01-01", "12.5", "#DIV/0!"],
    ["second", "2026-02-01 12:00:00", "30", "2.4"],
    ["total", "#N/A", "42.5", null],
  ],
};
const CALC: Sheet = {
  name: "Calc",
  columns: [
    { name: "label", type: "text" },
    { name: "value", type: "mixed" },
  ],
  rows: [
    ["joined", "ab"],
    ["flag", "TRUE"],
  ],
};

export const WORKBOOK: FakeTable = {
  info: {
    format: "xlsx",
    sheets: ["Data", "Calc"],
    sheet: 0,
    columns: DATA.columns,
    rows: DATA.rows.length,
    counting: false,
    header: true,
    delimiter: null,
    encoding: null,
    sort: null,
    note: null,
  },
  sheets: [DATA, CALC],
};

/** Answers the table commands for one open table. */
export function tableCommand(cmd: string, args: Record<string, unknown>, t: FakeTable, id: string) {
  const info = (): TableInfo => ({ tableId: id, ...t.info });
  const sheet = t.sheets?.[t.info.sheet];
  switch (cmd) {
    case "table_open":
    case "table_status":
    case "table_set_header":
      return info();
    case "table_select_sheet": {
      const next = t.sheets?.[Number(args.sheet)];
      if (next)
        t.info = {
          ...t.info,
          sheet: Number(args.sheet),
          columns: next.columns,
          rows: next.rows.length,
        };
      return info();
    }
    case "table_sort": {
      const column = args.column as number | null;
      t.info = {
        ...t.info,
        sort: column === null ? null : { column, descending: !!args.descending },
      };
      return info();
    }
    case "table_filter": {
      const f = args.filter as TableFilter | null;
      const n = f ? (f.any ? 1 : 0) + f.columns.length : 0;
      t.info = { ...t.info, filtered: n > 0 ? KEPT[Math.min(n, KEPT.length - 1)] : null };
      return info();
    }
    case "table_rows": {
      const offset = Number(args.offset);
      const held = t.info.filtered;
      const keep = t.filterable;
      const fileRow = (r: number) =>
        held != null && keep ? keep.first + r * Math.floor((keep.step * 1_234) / held) : r;
      const end = Math.min(held ?? t.info.rows, offset + Number(args.limit));
      const rows: Cell[][] = [];
      const numbers: number[] = [];
      for (let r = offset; r < end; r++) {
        const at = fileRow(r);
        numbers.push(at);
        rows.push(sheet ? sheet.rows[at] : (t.draw?.(at, t.info.sort !== null) ?? []));
      }
      return { offset, rows, numbers } satisfies TableRows;
    }
    case "table_find":
      return null as CellRef | null;
    case "table_close":
      return null;
  }
  return undefined;
}
