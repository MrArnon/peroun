import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as viewerApi from "../../src/viewer/viewerApi";
import { mockVirtuoso } from "../helpers/virtuoso";
import {
  fakeInfo,
  gridcellWith,
  renderTable,
  resetCore,
  rowsShown,
  serveRows,
} from "../table-viewer/helpers";

vi.mock("../../src/viewer/viewerApi");

beforeEach(() => {
  mockVirtuoso();
  resetCore();
  vi.spyOn(navigator, "platform", "get").mockReturnValue("Win32");
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const openFind = async () => {
  fireEvent.keyDown(screen.getByRole("grid"), { key: "f", code: "KeyF", ctrlKey: true });
  return waitFor(() => screen.getByRole("searchbox", { name: "Find in table" }));
};

const sortButton = () =>
  within(screen.getByRole("columnheader", { name: /fake_count/ })).getByRole("button");

const search = (field: HTMLElement, text: string) => {
  fireEvent.change(field, { target: { value: text } });
  fireEvent.keyDown(field, { key: "Enter", code: "Enter" });
};

test("find starts at the first cell again after a sort", async () => {
  renderTable();
  await rowsShown();
  fireEvent.click(gridcellWith("fake-c-3"));
  const field = await openFind();
  search(field, "fake");
  await waitFor(() =>
    expect(viewerApi.tableFind).toHaveBeenLastCalledWith(
      "t-fake-1",
      "fake",
      { row: 3, column: 2 },
      false,
    ),
  );

  vi.mocked(viewerApi.tableSort).mockResolvedValueOnce(
    fakeInfo({ sort: { column: 1, descending: false } }),
  );
  fireEvent.click(sortButton());
  await waitFor(() => expect(viewerApi.tableSort).toHaveBeenCalled());
  await waitFor(() =>
    expect(screen.getByRole("columnheader", { name: /fake_count/ })).toHaveAttribute(
      "aria-sort",
      "ascending",
    ),
  );
  search(screen.getByRole("searchbox", { name: "Find in table" }), "fake-a-0");
  await waitFor(() =>
    expect(viewerApi.tableFind).toHaveBeenLastCalledWith("t-fake-1", "fake-a-0", null, false),
  );
});

test("a table the core closed opens again and keeps its rows", async () => {
  renderTable();
  await rowsShown();
  expect(viewerApi.tableOpen).toHaveBeenCalledTimes(1);
  vi.mocked(viewerApi.tableSort).mockRejectedValueOnce("This table is closed");
  fireEvent.click(sortButton());
  await waitFor(() => expect(viewerApi.tableOpen).toHaveBeenCalledTimes(2));
  serveRows();
  expect(await screen.findByText("fake-c-0")).toBeInTheDocument();
  expect(screen.queryByText(/This table is closed/)).toBeNull();
});

test("the bar has Find and Copy row controls", async () => {
  const writeText = vi.fn(async () => {});
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
  renderTable();
  await rowsShown();
  fireEvent.click(gridcellWith("fake-c-2"));
  fireEvent.click(screen.getByRole("button", { name: "Copy row" }));
  await waitFor(() => expect(writeText).toHaveBeenCalledWith("fake-a-2\t1002\tfake-c-2"));
  fireEvent.click(screen.getByRole("button", { name: "Find" }));
  await waitFor(() =>
    expect(screen.getByRole("searchbox", { name: "Find in table" })).toHaveFocus(),
  );
});
