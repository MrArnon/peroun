import { cleanup, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { MAX_PAGES, PAGE_ROWS, PageCache } from "../../src/viewer/table/pages";
import * as viewerApi from "../../src/viewer/viewerApi";
import { mockVirtuoso, type VirtuosoControl } from "../helpers/virtuoso";
import {
  bodyText,
  defaultValue,
  fakeInfo,
  flush,
  gridcellWith,
  renderTable,
  resetCore,
  rowsShown,
  served,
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

test("opens_and_shows_the_first_page", async () => {
  renderTable();
  expect(await rowsShown()).toBeInTheDocument();
  expect(viewerApi.tableOpen).toHaveBeenCalledWith("v-fake-table");
  for (const name of ["fake_name", "fake_count", "fake_note"]) {
    expect(screen.getByRole("columnheader", { name: new RegExp(name) })).toBeInTheDocument();
  }
  expect(gridcellWith("fake-c-1")).toBeInTheDocument();
  expect(gridcellWith("1002")).toBeInTheDocument();
  const grid = screen.getByRole("grid");
  expect(grid).toHaveAttribute("aria-rowcount", "1201");
  expect(grid).toHaveAttribute("aria-colcount");
  expect(screen.getAllByRole("rowheader").some((el) => el.textContent?.trim() === "1")).toBe(true);
  expect(vi.mocked(viewerApi.tableRows).mock.calls).toEqual([["t-fake-1", 0, 500]]);
});

test("pages_load_on_scroll", async () => {
  renderTable();
  await rowsShown();
  list.setRange(900, 950);
  await waitFor(() => expect(viewerApi.tableRows).toHaveBeenCalledWith("t-fake-1", 500, 500));
  expect(await screen.findByText("fake-c-920")).toBeInTheDocument();

  expect(PAGE_ROWS).toBe(500);
  expect(MAX_PAGES).toBe(20);
  const load = vi.fn(async (offset: number) => ({
    offset,
    rows: Array.from({ length: PAGE_ROWS }, (_, i) => [defaultValue(offset + i, 0)]),
  }));
  const cache = new PageCache(load);
  expect(cache.row(0)).toBeUndefined();
  for (let page = 0; page < 20; page++) await cache.need(page * 500, page * 500 + 10);
  expect(cache.row(0)).toEqual(["fake-a-0"]);
  expect(cache.row(9_999)).toEqual(["fake-a-9999"]);
  await cache.need(10_000, 10_010);
  expect(load).toHaveBeenCalledWith(10_000);
  expect(cache.row(10_001)).toEqual(["fake-a-10001"]);
  expect(cache.row(0)).toBeUndefined();
  expect(cache.row(500)).toEqual(["fake-a-500"]);
  const kept = Array.from({ length: 21 }, (_, p) => cache.row(p * 500)).filter(Boolean);
  expect(kept.length).toBeLessThanOrEqual(20);
  load.mockClear();
  await cache.need(0, 5);
  expect(load).toHaveBeenCalledWith(0);
  cache.clear();
  expect(cache.row(0)).toBeUndefined();
});

test("counting_status_updates", async () => {
  vi.useFakeTimers();
  vi.mocked(viewerApi.tableOpen).mockResolvedValue(fakeInfo({ counting: true }));
  vi.mocked(viewerApi.tableStatus)
    .mockResolvedValueOnce(fakeInfo({ counting: true, rows: 1_200_000 }))
    .mockResolvedValueOnce(fakeInfo({ counting: false, rows: 2_500_000 }));
  renderTable();
  await flush();
  expect(bodyText()).toMatch(/Counting rows… 1,200(?![,\d])/);
  expect(viewerApi.tableStatus).not.toHaveBeenCalled();
  await flush(500);
  expect(viewerApi.tableStatus).toHaveBeenCalledTimes(1);
  expect(viewerApi.tableStatus).toHaveBeenCalledWith("t-fake-1");
  expect(bodyText()).toMatch(/Counting rows… 1,200,000/);
  await flush(500);
  expect(viewerApi.tableStatus).toHaveBeenCalledTimes(2);
  expect(bodyText()).toMatch(/2,500,000 rows × 3 columns/);
  expect(bodyText()).not.toMatch(/Counting rows/);
  await flush(3_000);
  expect(viewerApi.tableStatus).toHaveBeenCalledTimes(2);

  cleanup();
  vi.mocked(viewerApi.tableStatus)
    .mockReset()
    .mockResolvedValue(fakeInfo({ counting: true }));
  const { rerenderWith } = renderTable();
  await flush();
  rerenderWith({ visible: false });
  await flush(3_000);
  expect(viewerApi.tableStatus).not.toHaveBeenCalled();
});

test("numbers_align_right", async () => {
  const info = fakeInfo({
    columns: [
      { name: "fake_name", type: "text" },
      { name: "fake_count", type: "number" },
      { name: "fake_day", type: "date" },
    ],
  });
  resetCore(info);
  served.value = (row, column) =>
    column === 0 ? `fake-a-${row}` : column === 1 ? `${1000 + row}` : `${2000 + row}-01-02`;
  renderTable();
  await rowsShown("fake-a-1");
  const text = gridcellWith("fake-a-1");
  const number = gridcellWith("1001");
  const date = gridcellWith("2001-01-02");
  const extra = [...number.classList].filter((c) => !text.classList.contains(c));
  const right = extra.filter((c) => /right|num|end/i.test(c));
  expect(right.length).toBeGreaterThan(0);
  for (const c of right) expect(date).toHaveClass(c);
  const other = gridcellWith("fake-a-2");
  for (const c of right) expect(other).not.toHaveClass(c);
});

test("status_line", async () => {
  resetCore(fakeInfo({ note: "Fake note for the status line" }));
  renderTable();
  await rowsShown();
  const text = bodyText();
  expect(text).toMatch(/1,200 rows × 3 columns/);
  expect(text).toMatch(/\bCSV\b/);
  expect(text).toMatch(/\bcomma\b/);
  expect(text).toMatch(/\bUTF-8\b/);
  expect(text).toMatch(/Fake note for the status line/);

  cleanup();
  resetCore(fakeInfo({ delimiter: "|", encoding: "Windows-1252" }));
  renderTable();
  await rowsShown();
  expect(bodyText()).toMatch(/\bpipe\b/);
  expect(bodyText()).toMatch(/Windows-1252/);
});

test("closes_on_unmount", async () => {
  vi.useFakeTimers();
  vi.mocked(viewerApi.tableOpen).mockResolvedValue(fakeInfo({ counting: true }));
  vi.mocked(viewerApi.tableStatus).mockResolvedValue(fakeInfo({ counting: true }));
  const { unmount } = renderTable();
  await flush();
  expect(viewerApi.tableOpen).toHaveBeenCalledTimes(1);
  unmount();
  expect(viewerApi.tableClose).toHaveBeenCalledWith("t-fake-1");
  const polls = vi.mocked(viewerApi.tableStatus).mock.calls.length;
  await flush(3_000);
  expect(viewerApi.tableStatus).toHaveBeenCalledTimes(polls);
});

test("cell_text_is_inert", async () => {
  served.value = (row, column) =>
    row === 0 && column === 0
      ? '=HYPERLINK("http://x")'
      : row === 0 && column === 2
        ? "<b>x</b>"
        : defaultValue(row, column);
  const { container } = renderTable();
  await rowsShown("fake-c-1");
  expect(gridcellWith('=HYPERLINK("http://x")')).toHaveTextContent('=HYPERLINK("http://x")');
  expect(gridcellWith("<b>x</b>")).toHaveTextContent("<b>x</b>");
  expect(container.querySelector("b")).toBeNull();
  expect(container.querySelector("a")).toBeNull();
  expect(container.querySelector("[href]")).toBeNull();
  expect(screen.queryByRole("link")).toBeNull();
});
