import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as viewerApi from "../../src/viewer/viewerApi";
import { mockVirtuoso } from "../helpers/virtuoso";
import {
  bodyText,
  conditionButton,
  fakeFile,
  fakeInfo,
  fakeResult,
  fakeTool,
  filterButton,
  filterField,
  flush,
  renderTable,
  resetCore,
  serve,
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

const READER_FAILED = "This file is too large or too damaged to read here";
const READER_EVICTED = "Closed to make room; Reload";
const PARQUET = fakeInfo({
  format: "parquet",
  delimiter: null,
  encoding: null,
  isolated: true,
  counting: true,
});
const parquetFile = () => fakeFile({ name: "fake-rows.parquet", path: "/fake/root/fake.parquet" });

test("a cut result names the row cap, not its own count", async () => {
  vi.mocked(viewerApi.tableQuery).mockResolvedValueOnce({
    kind: "result",
    table: fakeResult({ rows: 3_200 }),
    cut: true,
  });
  serve("t-fake-result", { total: 3_200, columns: 2 });
  renderTable();
  await screen.findByText("fake-c-0");
  const sql = screen.getByRole("button", { name: "SQL" });
  await waitFor(() => expect(sql).toBeEnabled());
  fireEvent.click(sql);
  fireEvent.click(await screen.findByRole("button", { name: "Run" }));
  await waitFor(() => expect(bodyText()).toMatch(/3,200 rows \(cut at 10,000\)/));
});

test("a reader failure while polling shows the error view and stops polling", async () => {
  vi.useFakeTimers();
  resetCore(PARQUET);
  vi.mocked(viewerApi.tableStatus).mockRejectedValue(READER_FAILED);
  renderTable({ file: parquetFile() });
  await flush();
  await flush(500);
  await flush();
  expect(viewerApi.tableStatus).toHaveBeenCalled();
  expect(bodyText()).toContain(READER_FAILED);
  expect(screen.getByRole("button", { name: "Open in default app" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Reload" })).toBeInTheDocument();
  const polls = vi.mocked(viewerApi.tableStatus).mock.calls.length;
  await flush(3_000);
  expect(viewerApi.tableStatus).toHaveBeenCalledTimes(polls);
});

test("a reader eviction during find shows the error view", async () => {
  resetCore({ ...PARQUET, counting: false });
  vi.mocked(viewerApi.tableFind).mockRejectedValue(READER_EVICTED);
  renderTable({ file: parquetFile() });
  await screen.findByText("fake-c-0");
  fireEvent.click(screen.getByRole("button", { name: "Find" }));
  const field = await screen.findByRole("searchbox", { name: "Find in table" });
  fireEvent.change(field, { target: { value: "fake-c-9" } });
  fireEvent.keyDown(field, { key: "Enter", code: "Enter" });
  await waitFor(() => expect(bodyText()).toContain(READER_EVICTED));
  expect(screen.getByRole("button", { name: "Reload" })).toBeInTheDocument();
});

test("the disabled SQL button carries its reason as a description", async () => {
  resetCore(fakeInfo(), fakeTool({ found: false, usable: false, path: null, version: null }));
  renderTable();
  await screen.findByText("fake-c-0");
  const sql = screen.getByRole("button", { name: "SQL" });
  await waitFor(() => expect(sql).toHaveAccessibleDescription("No query tool found"));
});

test("scrolling closes the condition menu", async () => {
  renderTable();
  await screen.findByText("fake-c-0");
  fireEvent.click(filterButton());
  const button = conditionButton("fake_name", 0);
  fireEvent.click(button);
  expect(screen.getByRole("menu")).toBeInTheDocument();
  fireEvent.scroll(screen.getByRole("grid"));
  expect(screen.queryByRole("menu")).toBeNull();
  expect(button).toHaveFocus();
});

test("a scroll elsewhere in the app keeps the condition menu open", async () => {
  renderTable();
  await screen.findByText("fake-c-0");
  const elsewhere = document.createElement("div");
  document.body.append(elsewhere);
  fireEvent.click(filterButton());
  fireEvent.click(conditionButton("fake_name", 0));
  fireEvent.scroll(elsewhere);
  expect(screen.getByRole("menu")).toBeInTheDocument();
  fireEvent.scroll(document);
  expect(screen.queryByRole("menu")).toBeNull();
  elsewhere.remove();
});

test("closing the filter row from a field keeps focus on the Filter button", async () => {
  renderTable();
  await screen.findByText("fake-c-0");
  fireEvent.click(filterButton());
  const field = filterField("fake_name");
  field.focus();
  fireEvent.keyDown(field, {
    key: "L",
    code: "KeyL",
    shiftKey: true,
    ctrlKey: true,
    metaKey: true,
  });
  await waitFor(() =>
    expect(screen.queryByRole("textbox", { name: "Filter fake_name" })).toBeNull(),
  );
  expect(filterButton()).toHaveFocus();
});
