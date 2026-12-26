import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { TableInfo } from "../../src/api";
import { columnWidths } from "../../src/viewer/table/widths";
import * as viewerApi from "../../src/viewer/viewerApi";
import { mockVirtuoso, type VirtuosoControl } from "../helpers/virtuoso";
import {
  fakeInfo,
  gridcellWith,
  press,
  renderTable,
  resetCore,
  rowsShown,
  selectedCell,
  selectedPosition,
  served,
  setPlatform,
} from "./helpers";

vi.mock("../../src/viewer/viewerApi");

let list: VirtuosoControl;

beforeEach(() => {
  list = mockVirtuoso();
  resetCore();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const headButton = (name: RegExp) =>
  within(screen.getByRole("columnheader", { name })).getByRole("button");

test("header_row_sits_above_the_list_with_the_rows_width", async () => {
  renderTable();
  await rowsShown();
  const head = screen.getAllByRole("row")[0];
  expect(head).toHaveAttribute("aria-rowindex", "1");
  expect(head.closest("[data-fake-virtuoso]")).toBeNull();
  expect(screen.getByRole("grid")).toContainElement(head);
  const firstRow = gridcellWith("fake-a-0").closest<HTMLElement>('[role="row"]');
  expect(head.style.width).not.toBe("");
  expect(head.style.width).toBe(firstRow?.style.width);
});

test("focus_follows_a_jump_past_the_rendered_rows", async () => {
  setPlatform("MacIntel");
  renderTable();
  await rowsShown();
  act(() => selectedCell().focus());
  press("End", { metaKey: true });
  list.setRange(1_150, 1_199);
  await waitFor(() => expect(selectedPosition()).toEqual({ row: 1_199, column: 0 }));
  expect(document.activeElement).toBe(selectedCell());
  press("ArrowUp");
  await waitFor(() => expect(selectedPosition()).toEqual({ row: 1_198, column: 0 }));
  expect(document.activeElement).toBe(selectedCell());
});

test("header_has_one_tab_stop_and_arrow_keys_reach_it", async () => {
  renderTable();
  await rowsShown();
  const buttons = screen
    .getAllByRole("columnheader")
    .flatMap((h) => within(h).queryAllByRole("button"));
  expect(buttons.filter((b) => b.tabIndex === 0)).toEqual([headButton(/fake_name/)]);

  act(() => selectedCell().focus());
  press("ArrowUp");
  expect(document.activeElement).toBe(headButton(/fake_name/));
  fireEvent.keyDown(document.activeElement as HTMLElement, { key: "ArrowRight" });
  await waitFor(() => expect(document.activeElement).toBe(headButton(/fake_count/)));
  expect(selectedPosition()).toEqual({ row: 0, column: 1 });
  fireEvent.keyDown(document.activeElement as HTMLElement, { key: "ArrowDown" });
  await waitFor(() => expect(document.activeElement).toBe(selectedCell()));
  expect(selectedPosition()).toEqual({ row: 0, column: 1 });
});

test("find_opens_from_outside_the_grid", async () => {
  setPlatform("Win32");
  renderTable();
  await rowsShown();
  fireEvent.keyDown(screen.getByRole("switch"), { key: "f", code: "KeyF", ctrlKey: true });
  expect(await screen.findByRole("button", { name: "Next" })).toBeInTheDocument();
});

test("a_failed_status_poll_tries_again", async () => {
  vi.useFakeTimers();
  vi.mocked(viewerApi.tableOpen).mockResolvedValue(fakeInfo({ counting: true, rows: 10 }));
  vi.mocked(viewerApi.tableStatus)
    .mockRejectedValueOnce("Fake status failure")
    .mockResolvedValue(fakeInfo({ counting: false, rows: 1_200 }));
  renderTable();
  await act(async () => {
    await vi.advanceTimersByTimeAsync(0);
  });
  await act(async () => {
    await vi.advanceTimersByTimeAsync(500);
  });
  expect(screen.getByRole("status")).toHaveTextContent("Fake status failure");
  await act(async () => {
    await vi.advanceTimersByTimeAsync(500);
  });
  expect(viewerApi.tableStatus).toHaveBeenCalledTimes(2);
  expect(document.body.textContent).toMatch(/1,200 rows × 3 columns/);
  expect(screen.getByRole("status")).toBeEmptyDOMElement();
});

test("refusals_are_announced", async () => {
  renderTable();
  await rowsShown();
  vi.mocked(viewerApi.tableSort).mockRejectedValueOnce("Too many rows to sort");
  fireEvent.click(headButton(/fake_count/));
  await waitFor(() =>
    expect(screen.getByRole("status")).toHaveTextContent("Too many rows to sort"),
  );
});

test("a_reload_drops_actions_and_answers_for_the_closed_table", async () => {
  let answerSort: (info: TableInfo) => void = () => {};
  vi.mocked(viewerApi.tableSort).mockImplementationOnce(
    () => new Promise<TableInfo>((resolve) => (answerSort = resolve)),
  );
  let answerOpen: (info: TableInfo) => void = () => {};
  vi.mocked(viewerApi.tableOpen)
    .mockResolvedValueOnce(fakeInfo({ tableId: "t-fake-1" }))
    .mockImplementationOnce(() => new Promise<TableInfo>((resolve) => (answerOpen = resolve)));
  const { rerenderWith } = renderTable({ reloadKey: 0 });
  await rowsShown();
  fireEvent.click(headButton(/fake_count/));
  expect(viewerApi.tableSort).toHaveBeenCalledWith("t-fake-1", 1, false);

  rerenderWith({ reloadKey: 1 });
  await waitFor(() => expect(viewerApi.tableClose).toHaveBeenCalledWith("t-fake-1"));
  fireEvent.click(headButton(/fake_name/));
  expect(viewerApi.tableSort).toHaveBeenCalledTimes(1);
  await act(async () => {
    answerSort(fakeInfo({ tableId: "t-fake-1", sort: { column: 1, descending: false } }));
  });
  await act(async () => {
    answerOpen(fakeInfo({ tableId: "t-fake-2" }));
  });
  await waitFor(() =>
    expect(screen.getByRole("columnheader", { name: /fake_count/ })).toHaveAttribute(
      "aria-sort",
      "none",
    ),
  );
  expect(viewerApi.tableRows).not.toHaveBeenCalledWith("t-fake-1", 500, 500);
});

test("widths_come_from_the_loaded_rows_after_a_reload", async () => {
  vi.mocked(viewerApi.tableOpen)
    .mockResolvedValueOnce(fakeInfo({ tableId: "t-fake-1" }))
    .mockResolvedValueOnce(fakeInfo({ tableId: "t-fake-2" }));
  const { rerenderWith } = renderTable({ reloadKey: 0 });
  await rowsShown();
  list.setRange(690, 740);
  await screen.findByText("fake-c-700");
  const long = "fake-long-value-for-the-width-sample";
  served.value = (row, column) => (column === 0 ? `${long}-${row}` : `fake-${row}`);
  rerenderWith({ reloadKey: 1 });
  await waitFor(() => expect(viewerApi.tableRows).toHaveBeenCalledWith("t-fake-2", 500, 500));
  await screen.findByText(`${long}-700`);
  const expected = columnWidths(["fake_name"], [[`${long}-700`]])[0];
  await waitFor(() =>
    expect(screen.getByRole("columnheader", { name: /fake_name/ }).style.width).toBe(
      `${expected}px`,
    ),
  );
});

test("an_empty_table_shows_no_cell_address", async () => {
  resetCore(fakeInfo({ rows: 0 }));
  renderTable();
  await screen.findByText(/0 rows × 3 columns/);
  expect(screen.queryByText("A1")).toBeNull();
});

test("sheet_tabs_control_the_grid", async () => {
  resetCore(fakeInfo({ format: "xlsx", sheets: ["Fake one", "Fake two"], delimiter: null }));
  renderTable();
  await rowsShown();
  const grid = screen.getByRole("grid");
  expect(grid.id).not.toBe("");
  for (const tab of screen.getAllByRole("tab")) {
    expect(tab).toHaveAttribute("aria-controls", grid.id);
  }
});
