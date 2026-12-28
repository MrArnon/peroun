import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ColumnCondition, TableFilter } from "../../src/api";
import { FILTER_DEBOUNCE_MS } from "../../src/viewer/table/limits";
import * as viewerApi from "../../src/viewer/viewerApi";
import { mockVirtuoso } from "../helpers/virtuoso";
import {
  anyField,
  COLUMNS,
  conditionButton,
  fakeInfo,
  filterButton,
  filterCalls,
  filterField,
  filterFields,
  flush,
  lastFilter,
  menuItems,
  pick,
  queryTextField,
  renderTable,
  resetCore,
  selectedOrGrid,
  setPlatform,
  showFilterRow,
  statusText,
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

const TEXT_OPS = [
  /^contains/i,
  /^does not contain/i,
  /^equals/i,
  /^does not equal/i,
  /^starts with/i,
  /^(is )?empty/i,
  /^(is )?not empty/i,
];
const NUMBER_OPS = [/^=/, /^≠/, /^</, /^≤/, /^>/, /^≥/, /^between/i];

const labels = () => menuItems().map((el) => (el.textContent ?? "").trim());

const condition = (over: Partial<ColumnCondition> & { column: number }): ColumnCondition => ({
  op: "contains",
  value: null,
  value2: null,
  ...over,
});

const byColumn = (filter: TableFilter | null | undefined) =>
  filter ? { ...filter, columns: [...filter.columns].sort((a, b) => a.column - b.column) } : filter;

const fieldsNamed = (name: RegExp) => [
  ...screen.queryAllByRole("textbox", { name }),
  ...screen.queryAllByRole("searchbox", { name }),
];

const toggleKey = (mods: { metaKey?: boolean; ctrlKey?: boolean }) =>
  fireEvent.keyDown(selectedOrGrid(), { key: "L", code: "KeyL", shiftKey: true, ...mods });

test("filter_row_fields_per_column", async () => {
  setPlatform("MacIntel");
  renderTable();
  await shown();
  expect(filterFields()).toHaveLength(0);

  fireEvent.click(filterButton());
  await waitFor(() => expect(filterFields()).toHaveLength(COLUMNS.length));
  for (const column of COLUMNS) expect(filterField(column.name)).toBeInTheDocument();
  fireEvent.click(filterButton());
  await waitFor(() => expect(filterFields()).toHaveLength(0));

  toggleKey({ metaKey: true });
  await waitFor(() => expect(filterFields()).toHaveLength(COLUMNS.length));
  toggleKey({ metaKey: true });
  await waitFor(() => expect(filterFields()).toHaveLength(0));

  cleanup();
  setPlatform("Win32");
  renderTable();
  await shown();
  toggleKey({ ctrlKey: true });
  await waitFor(() => expect(filterFields()).toHaveLength(COLUMNS.length));
  toggleKey({ ctrlKey: true });
  await waitFor(() => expect(filterFields()).toHaveLength(0));
});

test("condition_menu_by_column_type", async () => {
  renderTable();
  await shown();
  await showFilterRow();

  fireEvent.click(conditionButton("fake_name", 0));
  expect(menuItems()).toHaveLength(7);
  for (const op of TEXT_OPS)
    expect(
      labels().some((l) => op.test(l)),
      String(op),
    ).toBe(true);
  for (const op of NUMBER_OPS)
    expect(
      labels().some((l) => op.test(l)),
      String(op),
    ).toBe(false);
  fireEvent.click(menuItems()[0]);

  for (const [name, index] of [
    ["fake_count", 1],
    ["fake_day", 3],
  ] as const) {
    fireEvent.click(conditionButton(name, index));
    expect(menuItems()).toHaveLength(TEXT_OPS.length + NUMBER_OPS.length);
    for (const op of [...TEXT_OPS, ...NUMBER_OPS]) {
      expect(
        labels().some((l) => op.test(l)),
        `${name} ${op}`,
      ).toBe(true);
    }
    fireEvent.click(menuItems()[0]);
  }

  expect(fieldsNamed(/fake_count/)).toHaveLength(1);
  pick("fake_count", 1, /^between/i);
  await waitFor(() => expect(fieldsNamed(/fake_count/)).toHaveLength(2));

  pick("fake_note", 2, /^(is )?empty/i);
  await waitFor(() => expect(queryTextField(/fake_note/)).toBeNull());
  await waitFor(() =>
    expect(lastFilter()?.columns).toContainEqual(condition({ column: 2, op: "empty" })),
  );

  pick("fake_name", 0, /^(is )?not empty/i);
  await waitFor(() => expect(queryTextField(/fake_name/)).toBeNull());
  expect(filterField("fake_day")).toBeInTheDocument();
});

test("typing_filters_after_the_pause", async () => {
  vi.useFakeTimers();
  renderTable();
  await flush();
  fireEvent.click(filterButton());
  await flush();
  const name = filterField("fake_name");

  fireEvent.change(name, { target: { value: "fake-a" } });
  await flush(FILTER_DEBOUNCE_MS - 1);
  fireEvent.change(name, { target: { value: "fake-a-1" } });
  await flush(FILTER_DEBOUNCE_MS - 1);
  expect(viewerApi.tableFilter).not.toHaveBeenCalled();
  await flush(1);
  expect(viewerApi.tableFilter).toHaveBeenCalledTimes(1);
  expect(viewerApi.tableFilter).toHaveBeenCalledWith("t-fake-1", {
    any: null,
    columns: [condition({ column: 0, value: "fake-a-1" })],
  });

  const count = filterField("fake_count");
  fireEvent.change(count, { target: { value: "1001" } });
  fireEvent.keyDown(count, { key: "Enter", code: "Enter" });
  await flush();
  expect(viewerApi.tableFilter).toHaveBeenCalledTimes(2);
  expect(byColumn(lastFilter())).toEqual({
    any: null,
    columns: [condition({ column: 0, value: "fake-a-1" }), condition({ column: 1, value: "1001" })],
  });
  await flush(FILTER_DEBOUNCE_MS * 2);
  expect(viewerApi.tableFilter).toHaveBeenCalledTimes(2);

  fireEvent.keyDown(filterField("fake_name"), { key: "Escape", code: "Escape" });
  await flush(FILTER_DEBOUNCE_MS);
  expect(filterField("fake_name")).toHaveValue("");
  expect(viewerApi.tableFilter).toHaveBeenCalledTimes(3);
  expect(lastFilter()).toEqual({
    any: null,
    columns: [condition({ column: 1, value: "1001" })],
  });
  expect(filterFields()).toHaveLength(COLUMNS.length);
});

test("any_cell_field", async () => {
  renderTable();
  await shown();
  expect(queryTextField(/^Rows containing/)).toBeNull();
  fireEvent.click(filterButton());
  const any = await waitFor(anyField);

  fireEvent.change(any, { target: { value: "fake-c-7" } });
  fireEvent.keyDown(any, { key: "Enter", code: "Enter" });
  await waitFor(() =>
    expect(viewerApi.tableFilter).toHaveBeenLastCalledWith("t-fake-1", {
      any: "fake-c-7",
      columns: [],
    }),
  );

  const name = filterField("fake_name");
  fireEvent.change(name, { target: { value: "fake-a" } });
  fireEvent.keyDown(name, { key: "Enter", code: "Enter" });
  await waitFor(() =>
    expect(lastFilter()).toEqual({
      any: "fake-c-7",
      columns: [condition({ column: 0, value: "fake-a" })],
    }),
  );

  fireEvent.click(filterButton());
  await waitFor(() => expect(queryTextField(/^Rows containing/)).toBeNull());
});

test("filter_fields_are_labelled", async () => {
  vi.mocked(viewerApi.tableFilter).mockResolvedValue(fakeInfo({ filtered: 1_234 }));
  renderTable();
  await shown();
  await showFilterRow();
  for (const column of COLUMNS) {
    expect(filterField(column.name)).toHaveAccessibleName(`Filter ${column.name}`);
  }
  expect(anyField()).toHaveAccessibleName(/^Rows containing/);

  COLUMNS.forEach((column, index) => {
    const button = conditionButton(column.name, index);
    expect(button.tagName === "BUTTON" || button.getAttribute("role") === "button").toBe(true);
    expect(button).toHaveAccessibleName(/\S/);
    expect(button).toHaveAttribute("aria-expanded", "false");
  });

  const button = conditionButton("fake_count", 1);
  fireEvent.click(button);
  expect(button).toHaveAttribute("aria-expanded", "true");
  const menu = screen.getByRole("menu");
  const items = menuItems();
  expect(items.length).toBeGreaterThan(0);
  for (const item of items) {
    expect(["menuitem", "menuitemradio", "menuitemcheckbox"]).toContain(item.getAttribute("role"));
    expect(item).toHaveAccessibleName(/\S/);
  }
  const focused = document.activeElement;
  const target = focused && menu.contains(focused) ? focused : menu;
  fireEvent.keyDown(target, { key: "Escape", code: "Escape" });
  await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
  expect(button).toHaveAttribute("aria-expanded", "false");
  expect(button).toHaveFocus();

  const name = filterField("fake_name");
  fireEvent.change(name, { target: { value: "fake-a" } });
  fireEvent.keyDown(name, { key: "Enter", code: "Enter" });
  await waitFor(() => expect(statusText()).toMatch(/1,234 of 12,345 rows/));
  expect(filterCalls()).toHaveLength(1);
});
