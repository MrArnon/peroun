import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { cellAddress } from "../../src/viewer/table/widths";
import * as viewerApi from "../../src/viewer/viewerApi";
import { mockVirtuoso, type VirtuosoControl } from "../helpers/virtuoso";
import {
  bodyText,
  defaultValue,
  fakeInfo,
  gridcellWith,
  press,
  renderTable,
  resetCore,
  rowsShown,
  scrolledIndices,
  selectedCell,
  selectedPosition,
  served,
  setPlatform,
  topIndex,
} from "./helpers";

vi.mock("../../src/viewer/viewerApi");

let list: VirtuosoControl;

beforeEach(() => {
  list = mockVirtuoso();
  resetCore();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

async function showAllRows() {
  renderTable();
  await rowsShown();
  list.setRange(0, 1_199);
  await screen.findByText("fake-c-1199");
}

test("keys_move_the_selection", async () => {
  setPlatform("MacIntel");
  await showAllRows();
  expect(selectedPosition()).toEqual({ row: 0, column: 0 });
  const moves: [string, Parameters<typeof press>[1], { row: number; column: number }][] = [
    ["ArrowRight", {}, { row: 0, column: 1 }],
    ["ArrowDown", {}, { row: 1, column: 1 }],
    ["ArrowDown", {}, { row: 2, column: 1 }],
    ["ArrowLeft", {}, { row: 2, column: 0 }],
    ["ArrowUp", {}, { row: 1, column: 0 }],
    ["End", {}, { row: 1, column: 2 }],
    ["Home", {}, { row: 1, column: 0 }],
    ["ArrowLeft", {}, { row: 1, column: 0 }],
  ];
  for (const [key, mods, at] of moves) {
    press(key, mods);
    await waitFor(() => expect(selectedPosition()).toEqual(at));
  }

  press("PageDown");
  await waitFor(() => expect(selectedPosition().row).toBeGreaterThan(1));
  expect(selectedPosition().column).toBe(0);
  press("PageUp");
  await waitFor(() => expect(selectedPosition().row).toBe(0));

  press("End", { metaKey: true });
  await waitFor(() => expect(selectedPosition().row).toBe(1_199));
  expect(scrolledIndices(list.scrolls())).toContain(1_199);
  press("ArrowDown");
  await waitFor(() => expect(selectedPosition().row).toBe(1_199));
  press("Home", { metaKey: true });
  await waitFor(() => expect(selectedPosition().row).toBe(0));
  expect(scrolledIndices(list.scrolls()).at(-1)).toBe(0);

  fireEvent.click(gridcellWith("fake-c-5"));
  await waitFor(() => expect(selectedPosition()).toEqual({ row: 5, column: 2 }));
  expect(selectedCell()).toHaveAttribute("aria-selected", "true");
  expect(gridcellWith("fake-a-0")).not.toHaveAttribute("aria-selected", "true");
});

function mockClipboard() {
  const writeText = vi.fn(async (_text: string) => {});
  Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
  return writeText;
}

const announced = (text: string) =>
  screen
    .queryAllByText(text)
    .some((el) => el.closest('[aria-live="polite"], [role="status"]') !== null);

test("copy_cell_and_row", async () => {
  setPlatform("MacIntel");
  const writeText = mockClipboard();
  renderTable();
  await rowsShown();
  fireEvent.click(gridcellWith("1003"));
  await waitFor(() => expect(selectedPosition()).toEqual({ row: 3, column: 1 }));
  press("c", { metaKey: true });
  await waitFor(() => expect(writeText).toHaveBeenLastCalledWith("1003"));
  await waitFor(() => expect(announced("Copied")).toBe(true));
  press("C", { metaKey: true, shiftKey: true });
  await waitFor(() => expect(writeText).toHaveBeenLastCalledWith("fake-a-3\t1003\tfake-c-3"));
  expect(writeText).toHaveBeenCalledTimes(2);

  cleanup();
  setPlatform("Win32");
  writeText.mockClear();
  renderTable();
  await rowsShown();
  fireEvent.click(gridcellWith("fake-c-4"));
  await waitFor(() => expect(selectedPosition()).toEqual({ row: 4, column: 2 }));
  press("c", { ctrlKey: true });
  await waitFor(() => expect(writeText).toHaveBeenLastCalledWith("fake-c-4"));
  press("C", { ctrlKey: true, shiftKey: true });
  await waitFor(() => expect(writeText).toHaveBeenLastCalledWith("fake-a-4\t1004\tfake-c-4"));
  await waitFor(() => expect(announced("Copied")).toBe(true));
});

test("cell_bar_shows_the_full_value", async () => {
  const long = `fake-long-${"x".repeat(1_990)}`;
  expect(long).toHaveLength(2_000);
  expect(cellAddress(0, 0)).toBe("A1");
  expect(cellAddress(11, 2)).toBe("C12");
  expect(cellAddress(1_199, 25)).toBe("Z1200");
  served.value = (row, column) => (row === 11 && column === 2 ? long : defaultValue(row, column));
  renderTable();
  await rowsShown();
  expect(bodyText()).toMatch(/A1(?!\d)/);
  fireEvent.click(gridcellWith(long));
  await waitFor(() => expect(gridcellWith(long)).toHaveAttribute("aria-selected", "true"));
  await waitFor(() => expect(screen.getByText("C12")).toBeInTheDocument());
  const outside = screen
    .getAllByText(long)
    .filter((el) => el.closest('[role="gridcell"]') === null);
  expect(outside).toHaveLength(1);
  expect(outside[0].textContent).toBe(long);
});

test("reload_keeps_the_selection_and_first_row", async () => {
  vi.mocked(viewerApi.tableOpen)
    .mockResolvedValueOnce(fakeInfo({ tableId: "t-fake-1" }))
    .mockResolvedValueOnce(fakeInfo({ tableId: "t-fake-2" }))
    .mockResolvedValueOnce(fakeInfo({ tableId: "t-fake-3", rows: 100 }));
  const { rerenderWith } = renderTable({ reloadKey: 0 });
  await rowsShown();
  list.setRange(690, 740);
  await screen.findByText("fake-c-700");
  fireEvent.click(gridcellWith("fake-c-700"));
  await waitFor(() => expect(selectedPosition()).toEqual({ row: 700, column: 2 }));

  rerenderWith({ reloadKey: 1 });
  await waitFor(() => expect(viewerApi.tableOpen).toHaveBeenCalledTimes(2));
  expect(viewerApi.tableOpen).toHaveBeenLastCalledWith("v-fake-table");
  await waitFor(() => expect(viewerApi.tableClose).toHaveBeenCalledWith("t-fake-1"));
  await waitFor(() => expect(topIndex(list.props()?.initialTopMostItemIndex)).toBe(690));
  list.setRange(690, 740);
  await waitFor(() => expect(viewerApi.tableRows).toHaveBeenCalledWith("t-fake-2", 500, 500));
  await waitFor(() => expect(selectedPosition()).toEqual({ row: 700, column: 2 }));

  served.total = 100;
  rerenderWith({ reloadKey: 2 });
  await waitFor(() => expect(viewerApi.tableOpen).toHaveBeenCalledTimes(3));
  await waitFor(() => expect(viewerApi.tableClose).toHaveBeenCalledWith("t-fake-2"));
  list.setRange(50, 99);
  await waitFor(() => expect(viewerApi.tableRows).toHaveBeenCalledWith("t-fake-3", 0, 500));
  await waitFor(() => expect(selectedPosition()).toEqual({ row: 99, column: 2 }));
  expect(screen.getByText("C100")).toBeInTheDocument();
});
