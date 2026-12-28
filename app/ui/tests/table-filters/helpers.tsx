// Registers the virtual list mock before TableView loads react-virtuoso.
import "../helpers/virtuoso";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { vi } from "vitest";
import type { QueryTool, TableFilter, TableInfo, ViewerFile } from "../../src/api";
import TableView from "../../src/viewer/table/TableView";
import type { KindViewProps } from "../../src/viewer/types";
import * as viewerApi from "../../src/viewer/viewerApi";

export const COLUMNS: TableInfo["columns"] = [
  { name: "fake_name", type: "text" },
  { name: "fake_count", type: "number" },
  { name: "fake_note", type: "text" },
  { name: "fake_day", type: "date" },
];

export const fakeFile = (over: Partial<ViewerFile> = {}): ViewerFile => ({
  id: "v-fake-table",
  path: "/fake/root/fake-rows.csv",
  name: "fake-rows.csv",
  kind: "table",
  bytes: 4_242,
  modifiedMs: 1_700_000_000_000,
  mediaType: null,
  language: "csv",
  tooLarge: false,
  repo: null,
  relative: "fake-rows.csv",
  quickLook: false,
  ...over,
});

export const fakeInfo = (over: Partial<TableInfo> = {}): TableInfo => ({
  tableId: "t-fake-1",
  format: "csv",
  sheets: [],
  sheet: 0,
  columns: COLUMNS,
  rows: 12_345,
  counting: false,
  header: true,
  delimiter: ",",
  encoding: "UTF-8",
  sort: null,
  note: null,
  isolated: false,
  filtered: null,
  filtering: false,
  ...over,
});

export const fakeResult = (over: Partial<TableInfo> = {}): TableInfo =>
  fakeInfo({
    tableId: "t-fake-result",
    columns: [
      { name: "fake_out_a", type: "text" },
      { name: "fake_out_b", type: "number" },
    ],
    rows: 10_000,
    delimiter: null,
    encoding: null,
    ...over,
  });

export const fakeTool = (over: Partial<QueryTool> = {}): QueryTool => ({
  found: true,
  path: "/fake/bin/duckdb",
  version: "1.9.9",
  usable: true,
  line: null,
  chosen: false,
  spreadsheet: false,
  ...over,
});

export type Served = {
  total: number;
  columns: number;
  value: (row: number, column: number) => string | null;
  // The file's row of each served index, as the core's `numbers`.
  number: (index: number) => number;
};

export const fileValue = (row: number, column: number): string =>
  column === 0
    ? `fake-a-${row}`
    : column === 1
      ? `${1000 + row}`
      : column === 2
        ? `fake-c-${row}`
        : "2001-02-03";

// The tables the mocked core serves, by table id; tests change them between calls.
export const served = new Map<string, Served>();

export function serve(tableId: string, over: Partial<Served> = {}) {
  served.set(tableId, {
    total: 12_345,
    columns: COLUMNS.length,
    value: fileValue,
    number: (index) => index,
    ...over,
  });
}

export function resetCore(info: TableInfo = fakeInfo(), tool: QueryTool = fakeTool()) {
  served.clear();
  serve(info.tableId, { total: info.rows, columns: info.columns.length });
  serve("t-fake-result", {
    total: 10_000,
    columns: 2,
    value: (row, column) => (column === 0 ? `fake-out-${row}` : `${7000 + row}`),
  });
  vi.mocked(viewerApi.tableOpen).mockReset().mockResolvedValue(info);
  vi.mocked(viewerApi.tableStatus).mockReset().mockResolvedValue(info);
  vi.mocked(viewerApi.tableSelectSheet).mockReset().mockResolvedValue(info);
  vi.mocked(viewerApi.tableSort).mockReset().mockResolvedValue(info);
  vi.mocked(viewerApi.tableSetHeader).mockReset().mockResolvedValue(info);
  vi.mocked(viewerApi.tableFind).mockReset().mockResolvedValue(null);
  vi.mocked(viewerApi.tableClose).mockReset().mockResolvedValue(undefined);
  vi.mocked(viewerApi.tableFilter).mockReset().mockResolvedValue(info);
  vi.mocked(viewerApi.tableQuery).mockReset();
  vi.mocked(viewerApi.tableQueryStop).mockReset().mockResolvedValue(undefined);
  vi.mocked(viewerApi.queryTool).mockReset().mockResolvedValue(tool);
  vi.mocked(viewerApi.queryToolPick).mockReset().mockResolvedValue(tool);
  vi.mocked(viewerApi.queryToolReset).mockReset().mockResolvedValue(tool);
  vi.mocked(viewerApi.tableRows)
    .mockReset()
    .mockImplementation(async (tableId, offset, limit) => {
      const table = served.get(tableId);
      if (!table) throw new Error(`fake core has no table ${tableId}`);
      const count = Math.max(0, Math.min(limit, table.total - offset));
      const indices = Array.from({ length: count }, (_, i) => offset + i);
      const rows = indices.map((index) =>
        Array.from({ length: table.columns }, (_, c) => table.value(table.number(index), c)),
      );
      return { offset, rows, numbers: indices.map(table.number) };
    });
}

export const viewProps = (over: Partial<KindViewProps> = {}): KindViewProps => ({
  file: fakeFile(),
  line: null,
  mode: "file",
  cwd: null,
  visible: true,
  reloadKey: 0,
  openFile: vi.fn(),
  ...over,
});

export function renderTable(over: Partial<KindViewProps> = {}) {
  const result = render(<TableView {...viewProps(over)} />);
  const rerenderWith = (next: Partial<KindViewProps>) =>
    result.rerender(<TableView {...viewProps({ ...over, ...next })} />);
  return { ...result, rerenderWith };
}

export async function flush(ms = 0) {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

export function setPlatform(platform: "MacIntel" | "Win32") {
  vi.spyOn(navigator, "platform", "get").mockReturnValue(platform);
}

export const bodyText = () => (document.body.textContent ?? "").replace(/\s+/g, " ");

export const statusText = () =>
  screen
    .queryAllByRole("status")
    .map((el) => el.textContent ?? "")
    .join(" ")
    .replace(/\s+/g, " ");

export function textField(name: string | RegExp): HTMLInputElement | HTMLTextAreaElement {
  const hit = screen.queryByRole("textbox", { name }) ?? screen.queryByRole("searchbox", { name });
  if (!hit) throw new Error(`no text field named ${String(name)}`);
  return hit as HTMLInputElement;
}

export const queryTextField = (name: string | RegExp) =>
  screen.queryByRole("textbox", { name }) ?? screen.queryByRole("searchbox", { name });

export const filterFields = () => [
  ...screen.queryAllByRole("textbox", { name: /^Filter / }),
  ...screen.queryAllByRole("searchbox", { name: /^Filter / }),
];

export const filterField = (column: string) => textField(`Filter ${column}`);

export const anyField = () => textField(/^Rows containing/);

export const filterButton = () => screen.getByRole("button", { name: "Filter" });

export async function showFilterRow() {
  fireEvent.click(filterButton());
  return filterField(COLUMNS[0].name);
}

// The condition menu buttons, one a column, in column order.
export function conditionButton(column: string, index: number): HTMLElement {
  const menus = screen
    .getAllByRole("button")
    .filter((el) => ["menu", "true"].includes(el.getAttribute("aria-haspopup") ?? ""));
  const named = menus.filter((el) =>
    (el.getAttribute("aria-label") ?? el.textContent ?? "").includes(column),
  );
  const hit = named.length === 1 ? named[0] : menus[index];
  if (!hit) throw new Error(`no condition menu button for ${column}`);
  return hit;
}

export const menuItems = (): HTMLElement[] => [
  ...screen.getByRole("menu").querySelectorAll<HTMLElement>('[role^="menuitem"]'),
];

export function pick(column: string, index: number, label: RegExp) {
  fireEvent.click(conditionButton(column, index));
  const item = menuItems().find((el) => label.test((el.textContent ?? "").trim()));
  if (!item) throw new Error(`no menu item ${label} for ${column}`);
  fireEvent.click(item);
}

export const filterCalls = (): [string, TableFilter | null][] =>
  vi.mocked(viewerApi.tableFilter).mock.calls as [string, TableFilter | null][];

export const lastFilter = (): TableFilter | null | undefined => filterCalls().at(-1)?.[1];

export function selectedOrGrid(): HTMLElement {
  return (
    document.querySelector<HTMLElement>('[role="gridcell"][aria-selected="true"]') ??
    screen.getByRole("grid")
  );
}

export const rowNumbers = () =>
  screen.getAllByRole("rowheader").map((el) => (el.textContent ?? "").trim());

export const utf8Bytes = (text: string) => new TextEncoder().encode(text).length;
