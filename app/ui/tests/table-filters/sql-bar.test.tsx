import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { QueryOutcome, QueryTool, TableInfo } from "../../src/api";
import * as viewerApi from "../../src/viewer/viewerApi";
import { mockVirtuoso } from "../helpers/virtuoso";
import {
  bodyText,
  fakeFile,
  fakeInfo,
  fakeResult,
  fakeTool,
  filterButton,
  queryTextField,
  renderTable,
  resetCore,
  serve,
  setPlatform,
  statusText,
} from "./helpers";

vi.mock("../../src/viewer/viewerApi");

beforeEach(() => {
  mockVirtuoso();
  resetCore();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const FIRST_SQL = "SELECT * FROM t LIMIT 100";

const shown = () => screen.findByText("fake-c-0");

const sqlButton = () => screen.getByRole("button", { name: "SQL" });

function sqlField(): HTMLTextAreaElement {
  const hit = screen
    .getAllByRole("textbox")
    .find((el) => el.tagName === "TEXTAREA" || el.getAttribute("aria-multiline") === "true");
  if (!hit) throw new Error("no multi-line SQL field");
  return hit as HTMLTextAreaElement;
}

async function openSql() {
  await waitFor(() => expect(sqlButton()).toBeEnabled());
  fireEvent.click(sqlButton());
  return waitFor(sqlField);
}

const result = (table: TableInfo, cut: boolean): QueryOutcome => ({ kind: "result", table, cut });

const tipOf = (el: HTMLElement) => {
  const ids = (el.getAttribute("aria-describedby") ?? "").split(/\s+/).filter(Boolean);
  return [
    el.getAttribute("title") ?? "",
    el.closest("[title]")?.getAttribute("title") ?? "",
    el.getAttribute("aria-description") ?? "",
    ...ids.map((id) => document.getElementById(id)?.textContent ?? ""),
  ].join(" ");
};

test("sql_bar_runs_and_shows_results", async () => {
  setPlatform("MacIntel");
  vi.mocked(viewerApi.tableQuery).mockResolvedValueOnce(result(fakeResult(), true));
  renderTable();
  await shown();
  const field = await openSql();
  expect(field).toHaveAccessibleName(/\S/);
  expect(field).toHaveValue(FIRST_SQL);
  expect(bodyText()).toMatch(/Runs your query tool, duckdb, on this file/);

  fireEvent.click(screen.getByRole("button", { name: "Run" }));
  await waitFor(() => expect(viewerApi.tableQuery).toHaveBeenCalledWith("t-fake-1", FIRST_SQL));
  expect(await screen.findByText("fake-out-3")).toBeInTheDocument();
  expect(viewerApi.tableRows).toHaveBeenCalledWith("t-fake-result", 0, 500);
  expect(screen.getByRole("columnheader", { name: /fake_out_a/ })).toBeInTheDocument();
  expect(screen.queryByRole("columnheader", { name: /fake_count/ })).toBeNull();
  expect(screen.queryByText("fake-c-0")).toBeNull();
  expect(bodyText()).toMatch(/10,000 rows \(cut at 10,000\)/);

  const second = fakeResult({ tableId: "t-fake-result-2", rows: 3 });
  serve("t-fake-result-2", {
    total: 3,
    columns: 2,
    value: (row, column) => (column === 0 ? `fake-again-${row}` : `${8000 + row}`),
  });
  vi.mocked(viewerApi.tableQuery).mockResolvedValueOnce(result(second, false));
  fireEvent.change(sqlField(), { target: { value: "SELECT fake_name FROM t" } });
  fireEvent.keyDown(sqlField(), { key: "Enter", code: "Enter", metaKey: true });
  await waitFor(() =>
    expect(viewerApi.tableQuery).toHaveBeenLastCalledWith("t-fake-1", "SELECT fake_name FROM t"),
  );
  expect(viewerApi.tableQuery).toHaveBeenCalledTimes(2);
  expect(await screen.findByText("fake-again-2")).toBeInTheDocument();
  expect(bodyText()).not.toMatch(/cut at/);
});

test("back_to_the_file", async () => {
  renderTable();
  await shown();
  const sorted = fakeInfo({ sort: { column: 1, descending: false } });
  vi.mocked(viewerApi.tableSort).mockResolvedValue(sorted);
  vi.mocked(viewerApi.tableStatus).mockResolvedValue(sorted);
  const header = () => screen.getByRole("columnheader", { name: /fake_count/ });
  fireEvent.click(within(header()).getByRole("button"));
  await waitFor(() => expect(header()).toHaveAttribute("aria-sort", "ascending"));

  const filtered = fakeInfo({ sort: { column: 1, descending: false }, filtered: 1_234 });
  serve("t-fake-1", { total: 1_234, number: (index) => index * 10 + 6 });
  vi.mocked(viewerApi.tableFilter).mockResolvedValue(filtered);
  vi.mocked(viewerApi.tableStatus).mockResolvedValue(filtered);
  fireEvent.click(filterButton());
  const name = await waitFor(() => {
    const hit = queryTextField("Filter fake_name");
    if (!hit) throw new Error("no filter field");
    return hit;
  });
  fireEvent.change(name, { target: { value: "fake-a" } });
  fireEvent.keyDown(name, { key: "Enter", code: "Enter" });
  await waitFor(() => expect(statusText()).toMatch(/1,234 of 12,345 rows/));

  vi.mocked(viewerApi.tableQuery).mockResolvedValueOnce(result(fakeResult(), false));
  await openSql();
  fireEvent.click(screen.getByRole("button", { name: "Run" }));
  expect(await screen.findByText("fake-out-0")).toBeInTheDocument();
  expect(viewerApi.tableClose).not.toHaveBeenCalled();

  fireEvent.click(screen.getByRole("button", { name: "Back to the file" }));
  expect(await screen.findByText("fake-c-16")).toBeInTheDocument();
  await waitFor(() => expect(viewerApi.tableClose).toHaveBeenCalledTimes(1));
  expect(viewerApi.tableClose).toHaveBeenCalledWith("t-fake-result");
  expect(screen.queryByText("fake-out-0")).toBeNull();
  expect(header()).toHaveAttribute("aria-sort", "ascending");
  expect(statusText()).toMatch(/1,234 of 12,345 rows/);
  const field = queryTextField("Filter fake_name");
  if (field) expect(field).toHaveValue("fake-a");
  expect(viewerApi.tableFilter).not.toHaveBeenCalledWith("t-fake-1", null);
  expect(viewerApi.tableSort).not.toHaveBeenCalledWith("t-fake-1", null, false);
  expect(viewerApi.tableClose).not.toHaveBeenCalledWith("t-fake-1");
});

test("sql_errors_are_text", async () => {
  const text = "Fake error near <b>fake</b> & <i>more</i>";
  vi.mocked(viewerApi.tableQuery).mockResolvedValueOnce({ kind: "error", text });
  const { container } = renderTable();
  await shown();
  await openSql();
  fireEvent.click(screen.getByRole("button", { name: "Run" }));
  await waitFor(() => expect(statusText()).toContain(text));
  expect(container.querySelector("b")).toBeNull();
  expect(container.querySelector("i")).toBeNull();
  expect(screen.getByText("fake-c-0")).toBeInTheDocument();

  vi.mocked(viewerApi.tableQuery).mockResolvedValueOnce({
    kind: "refused",
    line: "Lines starting with a dot are not run here",
  });
  fireEvent.change(sqlField(), { target: { value: ".fake_dot" } });
  fireEvent.click(screen.getByRole("button", { name: "Run" }));
  expect(await screen.findByText(/Lines starting with a dot are not run here/)).toBeInTheDocument();
  expect(bodyText()).not.toContain(text);
});

test("stop_a_running_query", async () => {
  setPlatform("Win32");
  let answer: (outcome: QueryOutcome) => void = () => {};
  vi.mocked(viewerApi.tableQuery).mockImplementationOnce(
    () =>
      new Promise<QueryOutcome>((resolve) => {
        answer = resolve;
      }),
  );
  renderTable();
  await shown();
  const field = await openSql();
  expect(screen.queryByRole("button", { name: "Stop" })).toBeNull();
  fireEvent.keyDown(field, { key: "Enter", code: "Enter", ctrlKey: true });
  await waitFor(() => expect(viewerApi.tableQuery).toHaveBeenCalledWith("t-fake-1", FIRST_SQL));
  const stop = await screen.findByRole("button", { name: "Stop" });
  fireEvent.click(stop);
  await waitFor(() => expect(viewerApi.tableQueryStop).toHaveBeenCalledWith("t-fake-1"));
  expect(viewerApi.tableQueryStop).toHaveBeenCalledTimes(1);

  answer({ kind: "stopped" });
  expect(await screen.findByText(/^Stopped$/)).toBeInTheDocument();
  await waitFor(() => expect(screen.queryByRole("button", { name: "Stop" })).toBeNull());
  expect(screen.getByRole("button", { name: "Run" })).toBeEnabled();
  expect(screen.getByText("fake-c-0")).toBeInTheDocument();
});

const XLSX = { format: "xlsx" as const, sheets: ["Fake one"], delimiter: null, encoding: null };

test("sql_needs_a_usable_tool", async () => {
  const refused: [string, Partial<TableInfo>, QueryTool, RegExp][] = [
    [
      "no tool",
      {},
      fakeTool({
        found: false,
        path: null,
        version: null,
        usable: false,
        line: "No query tool found",
      }),
      /No query tool found/,
    ],
    [
      "too old",
      {},
      fakeTool({
        version: "1.1.3",
        usable: false,
        line: "This query tool is too old for safe use here",
      }),
      /This query tool is too old for safe use here/,
    ],
    [
      "no spreadsheet reader",
      XLSX,
      fakeTool({ spreadsheet: false }),
      /Your query tool has no reader for this format here/,
    ],
    [
      "isolated spreadsheet",
      { ...XLSX, format: "ods", isolated: true },
      fakeTool({ spreadsheet: true }),
      /Your query tool has no reader for this format here/,
    ],
  ];
  for (const [label, over, tool, why] of refused) {
    cleanup();
    resetCore(fakeInfo(over), tool);
    renderTable({ file: fakeFile({ name: `fake-rows.${over.format ?? "csv"}` }) });
    await shown();
    await waitFor(() => expect(viewerApi.queryTool).toHaveBeenCalled());
    await waitFor(() => expect(sqlButton(), label).toBeDisabled());
    await waitFor(() => expect(tipOf(sqlButton()), label).toMatch(why));
    fireEvent.click(sqlButton());
    expect(screen.queryByRole("button", { name: "Run" }), label).toBeNull();
    expect(viewerApi.tableQuery).not.toHaveBeenCalled();
  }

  const allowed: [string, Partial<TableInfo>, QueryTool][] = [
    ["csv", {}, fakeTool()],
    ["tsv", { format: "tsv", delimiter: "\t" }, fakeTool()],
    ["parquet", { format: "parquet", delimiter: null, encoding: null, isolated: true }, fakeTool()],
    ["xlsx", XLSX, fakeTool({ spreadsheet: true })],
    ["xlsm", { ...XLSX, format: "xlsm" }, fakeTool({ spreadsheet: true })],
  ];
  for (const [label, over, tool] of allowed) {
    cleanup();
    resetCore(fakeInfo(over), tool);
    renderTable();
    await shown();
    await waitFor(() => expect(sqlButton(), label).toBeEnabled());
  }
});
