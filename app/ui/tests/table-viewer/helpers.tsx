// Registers the virtual list mock before TableView loads react-virtuoso.
import "../helpers/virtuoso";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { vi } from "vitest";
import type { TableInfo, ViewerFile } from "../../src/api";
import TableView from "../../src/viewer/table/TableView";
import type { KindViewProps } from "../../src/viewer/types";
import * as viewerApi from "../../src/viewer/viewerApi";

export const COLUMNS: TableInfo["columns"] = [
  { name: "fake_name", type: "text" },
  { name: "fake_count", type: "number" },
  { name: "fake_note", type: "text" },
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
  rows: 1_200,
  counting: false,
  header: true,
  delimiter: ",",
  encoding: "UTF-8",
  sort: null,
  note: null,
  ...over,
});

export type CellValue = (row: number, column: number) => string | null;

export const defaultValue: CellValue = (row, column) =>
  column === 0 ? `fake-a-${row}` : column === 1 ? `${1000 + row}` : `fake-c-${row}`;

// The table the mocked core serves; tests change it between reloads.
export const served = { total: 1_200, columns: 3, value: defaultValue };

export function serveRows() {
  vi.mocked(viewerApi.tableRows).mockImplementation(async (_tableId, offset, limit) => {
    const count = Math.max(0, Math.min(limit, served.total - offset));
    const rows = Array.from({ length: count }, (_, i) =>
      Array.from({ length: served.columns }, (_, c) => served.value(offset + i, c)),
    );
    return { offset, rows };
  });
}

export function resetCore(info: TableInfo = fakeInfo()) {
  served.total = info.rows;
  served.columns = info.columns.length;
  served.value = defaultValue;
  vi.mocked(viewerApi.tableOpen).mockReset().mockResolvedValue(info);
  vi.mocked(viewerApi.tableStatus).mockReset().mockResolvedValue(info);
  vi.mocked(viewerApi.tableSelectSheet).mockReset().mockResolvedValue(info);
  vi.mocked(viewerApi.tableSort).mockReset().mockResolvedValue(info);
  vi.mocked(viewerApi.tableSetHeader).mockReset().mockResolvedValue(info);
  vi.mocked(viewerApi.tableFind).mockReset().mockResolvedValue(null);
  vi.mocked(viewerApi.tableClose).mockReset().mockResolvedValue(undefined);
  vi.mocked(viewerApi.tableRows).mockReset();
  serveRows();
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

export function gridcellWith(text: string): HTMLElement {
  const hits = screen
    .getAllByText(text)
    .map((el) => el.closest<HTMLElement>('[role="gridcell"]'))
    .filter((el): el is HTMLElement => el !== null);
  if (hits.length !== 1)
    throw new Error(`expected one grid cell holding ${text}, got ${hits.length}`);
  return hits[0];
}

export function selectedCell(): HTMLElement {
  const cells = screen
    .getByRole("grid")
    .querySelectorAll<HTMLElement>('[role="gridcell"][aria-selected="true"]');
  if (cells.length !== 1) throw new Error(`expected one selected cell, got ${cells.length}`);
  return cells[0];
}

// Reads the position back from the default values the fake core serves.
export function selectedPosition(): { row: number; column: number } {
  const text = selectedCell().textContent ?? "";
  const a = /^fake-a-(\d+)$/.exec(text);
  if (a) return { row: Number(a[1]), column: 0 };
  const c = /^fake-c-(\d+)$/.exec(text);
  if (c) return { row: Number(c[1]), column: 2 };
  if (/^\d+$/.test(text)) return { row: Number(text) - 1000, column: 1 };
  throw new Error(`unexpected selected cell text: ${text}`);
}

export function press(
  key: string,
  mods: Partial<Record<"metaKey" | "ctrlKey" | "shiftKey", boolean>> = {},
) {
  const code = key.length === 1 ? `Key${key.toUpperCase()}` : key;
  fireEvent.keyDown(selectedCell(), { key, code, ...mods });
}

export const scrolledIndices = (scrolls: unknown[]): number[] =>
  scrolls.map((s) => (typeof s === "number" ? s : (s as { index: number }).index));

export const topIndex = (value: unknown): number | undefined =>
  typeof value === "number" ? value : (value as { index?: number } | undefined)?.index;

export const bodyText = () => document.body.textContent ?? "";

export const rowsShown = (text = "fake-c-0") => screen.findByText(text);
