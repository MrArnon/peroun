import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { TableInfo } from "../../src/api";
import { FILTER_VALUE_MAX, FILTERS_MAX } from "../../src/viewer/table/filters";
import { FILTER_DEBOUNCE_MS } from "../../src/viewer/table/limits";
import * as viewerApi from "../../src/viewer/viewerApi";
import { mockVirtuoso } from "../helpers/virtuoso";
import {
  bodyText,
  fakeInfo,
  filterButton,
  filterCalls,
  filterField,
  filterFields,
  flush,
  lastFilter,
  renderTable,
  resetCore,
  rowNumbers,
  serve,
  showFilterRow,
  statusText,
  utf8Bytes,
} from "./helpers";

vi.mock("../../src/viewer/viewerApi");

beforeEach(() => {
  mockVirtuoso();
  resetCore();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const shown = () => screen.findByText("fake-c-0");

const FILTERED = fakeInfo({ filtered: 1_234 });

function answerFiltered(info: TableInfo = FILTERED) {
  serve(info.tableId, { total: info.filtered ?? info.rows, number: (index) => index * 10 + 6 });
  vi.mocked(viewerApi.tableFilter).mockResolvedValue(info);
  vi.mocked(viewerApi.tableStatus).mockResolvedValue(info);
}

function enter(column: string, value: string) {
  const field = filterField(column);
  fireEvent.change(field, { target: { value } });
  fireEvent.keyDown(field, { key: "Enter", code: "Enter" });
}

test("status_shows_filtered_of_total", async () => {
  renderTable();
  await shown();
  expect(statusText()).not.toMatch(/ of /);
  expect(screen.queryByRole("button", { name: "Clear filters" })).toBeNull();
  await showFilterRow();
  answerFiltered();
  enter("fake_name", "fake-a");

  await waitFor(() => expect(statusText()).toMatch(/1,234 of 12,345 rows/));
  expect(screen.getByRole("button", { name: "Clear filters" })).toBeInTheDocument();
  expect(await screen.findByText("fake-c-16")).toBeInTheDocument();
  expect(screen.getByRole("grid")).toHaveAttribute("aria-rowcount", "1235");
  const numbers = rowNumbers();
  expect(numbers).toContain("7");
  expect(numbers).toContain("17");
  expect(numbers).toContain("27");
  expect(numbers).not.toContain("2");
});

test("clear_filters", async () => {
  renderTable();
  await shown();
  await showFilterRow();
  answerFiltered();
  enter("fake_name", "fake-a");
  enter("fake_count", "1001");
  await waitFor(() => expect(statusText()).toMatch(/1,234 of 12,345 rows/));

  resetCore();
  fireEvent.click(screen.getByRole("button", { name: "Clear filters" }));
  await waitFor(() => expect(viewerApi.tableFilter).toHaveBeenCalledWith("t-fake-1", null));
  expect(viewerApi.tableFilter).toHaveBeenCalledTimes(1);
  await waitFor(() => expect(statusText()).not.toMatch(/ of /));
  expect(bodyText()).toMatch(/12,345 rows/);
  expect(screen.queryByRole("button", { name: "Clear filters" })).toBeNull();
  for (const field of filterFields()) expect(field).toHaveValue("");
  expect(await screen.findByText("fake-c-1")).toBeInTheDocument();
  expect(rowNumbers()).toContain("2");
});

test("filtering_progress_and_change", async () => {
  vi.useFakeTimers();
  resetCore(fakeInfo({ rows: 120_000 }));
  const running = fakeInfo({ rows: 120_000, filtering: true, filtered: 40_000 });
  vi.mocked(viewerApi.tableFilter).mockResolvedValue(running);
  vi.mocked(viewerApi.tableStatus)
    .mockReset()
    .mockResolvedValueOnce(fakeInfo({ rows: 120_000, filtering: true, filtered: 80_000 }))
    .mockResolvedValue(fakeInfo({ rows: 120_000, filtering: false, filtered: 1_234 }));
  renderTable();
  await flush();
  fireEvent.click(filterButton());
  await flush();

  enter("fake_name", "fake-a");
  await flush();
  expect(viewerApi.tableFilter).toHaveBeenCalledTimes(1);
  expect(bodyText()).toMatch(/Filtering… (40,000|120,000) rows read/);
  expect(viewerApi.tableStatus).not.toHaveBeenCalled();

  fireEvent.change(filterField("fake_count"), { target: { value: "1001" } });
  await flush(FILTER_DEBOUNCE_MS);
  expect(viewerApi.tableFilter).toHaveBeenCalledTimes(2);
  expect(
    lastFilter()
      ?.columns.map((c) => c.column)
      .sort(),
  ).toEqual([0, 1]);

  await flush(500);
  expect(viewerApi.tableStatus).toHaveBeenCalledWith("t-fake-1");
  expect(bodyText()).toMatch(/Filtering… (80,000|120,000) rows read/);
  await flush(500);
  await flush(500);
  expect(bodyText()).toMatch(/1,234 of 120,000 rows/);
  expect(bodyText()).not.toMatch(/Filtering…/);
  const polls = vi.mocked(viewerApi.tableStatus).mock.calls.length;
  await flush(3_000);
  expect(viewerApi.tableStatus).toHaveBeenCalledTimes(polls);
});

const WIDE = Array.from({ length: FILTERS_MAX + 2 }, (_, i) => ({
  name: `fake_col_${i}`,
  type: "text" as const,
}));

const hintOf = (el: HTMLElement) => {
  const ids = (el.getAttribute("aria-describedby") ?? "").split(/\s+/).filter(Boolean);
  const described = ids.map((id) => document.getElementById(id)?.textContent ?? "");
  return [el.title, el.getAttribute("aria-description") ?? "", ...described].join(" ");
};

test("filter_limits_are_checked_before_sending", async () => {
  resetCore(fakeInfo({ columns: WIDE }));
  serve("t-fake-1", { columns: WIDE.length, value: (row, column) => `fake-${column}-${row}` });
  renderTable();
  await screen.findByText("fake-2-0");
  fireEvent.click(filterButton());
  await waitFor(() => expect(filterFields()).toHaveLength(WIDE.length));

  for (let i = 0; i < FILTERS_MAX - 1; i++) {
    fireEvent.change(filterField(`fake_col_${i}`), { target: { value: `fake-v-${i}` } });
  }
  expect(filterField(`fake_col_${FILTERS_MAX}`)).toBeEnabled();
  expect(bodyText()).not.toMatch(/At most 16 filters/);
  fireEvent.change(filterField(`fake_col_${FILTERS_MAX - 1}`), { target: { value: "fake-v-15" } });
  for (const i of [FILTERS_MAX, FILTERS_MAX + 1]) {
    const field = filterField(`fake_col_${i}`);
    await waitFor(() => expect(field).toBeDisabled());
    expect(`${hintOf(field)} ${bodyText()}`).toMatch(/At most 16 filters/);
  }
  for (let i = 0; i < FILTERS_MAX; i++) expect(filterField(`fake_col_${i}`)).toBeEnabled();
  await waitFor(() => expect(lastFilter()?.columns).toHaveLength(FILTERS_MAX));
  for (const [, filter] of filterCalls()) {
    expect(filter?.columns.length ?? 0).toBeLessThanOrEqual(FILTERS_MAX);
  }

  fireEvent.keyDown(filterField("fake_col_3"), { key: "Escape", code: "Escape" });
  await waitFor(() => expect(filterField(`fake_col_${FILTERS_MAX}`)).toBeEnabled());

  const full = `${"a".repeat(FILTER_VALUE_MAX - 2)}é`;
  expect(utf8Bytes(full)).toBe(FILTER_VALUE_MAX);
  const first = filterField("fake_col_0");
  fireEvent.change(first, { target: { value: full } });
  expect(first).toHaveValue(full);
  fireEvent.change(first, { target: { value: `${full}b` } });
  expect(first).toHaveValue(full);

  const short = "a".repeat(FILTER_VALUE_MAX - 1);
  const second = filterField("fake_col_1");
  fireEvent.change(second, { target: { value: short } });
  expect(second).toHaveValue(short);
  fireEvent.change(second, { target: { value: `${short}é` } });
  expect(second).toHaveValue(short);
  fireEvent.keyDown(second, { key: "Enter", code: "Enter" });
  await waitFor(() => expect(lastFilter()?.columns.find((c) => c.column === 1)?.value).toBe(short));
  for (const [, filter] of filterCalls()) {
    for (const c of filter?.columns ?? []) {
      expect(utf8Bytes(c.value ?? "")).toBeLessThanOrEqual(FILTER_VALUE_MAX);
    }
  }

  vi.mocked(viewerApi.tableFilter).mockRejectedValueOnce("This filter cannot be used");
  fireEvent.change(second, { target: { value: "fake-refused" } });
  fireEvent.keyDown(second, { key: "Enter", code: "Enter" });
  await waitFor(() => expect(statusText()).toMatch(/This filter cannot be used/));
});
