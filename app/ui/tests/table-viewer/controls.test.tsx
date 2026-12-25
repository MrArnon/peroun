import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as viewerApi from "../../src/viewer/viewerApi";
import { mockVirtuoso, type VirtuosoControl } from "../helpers/virtuoso";
import { fakeInfo, gridcellWith, renderTable, resetCore, rowsShown, served } from "./helpers";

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

const NAME = "First row is header";
const headerToggle = () =>
  screen.queryByRole("switch", { name: NAME }) ??
  screen.queryByRole("checkbox", { name: NAME }) ??
  screen.queryByRole("button", { name: NAME });

test("sheets_switch", async () => {
  const sheets = ["Fake one", "Fake two"];
  resetCore(fakeInfo({ format: "xlsx", sheets, delimiter: null, encoding: null }));
  const second = fakeInfo({
    format: "xlsx",
    sheets,
    sheet: 1,
    delimiter: null,
    encoding: null,
    columns: [{ name: "fake_other", type: "text" }],
    rows: 40,
  });
  vi.mocked(viewerApi.tableSelectSheet).mockResolvedValue(second);
  renderTable();
  await rowsShown();
  const tabs = screen.getByRole("tablist");
  expect(within(tabs).getAllByRole("tab")).toHaveLength(2);
  const rowsBefore = vi.mocked(viewerApi.tableRows).mock.calls.length;

  served.total = 40;
  served.columns = 1;
  served.value = (row) => `fake-z-${row}`;
  fireEvent.click(within(tabs).getByRole("tab", { name: "Fake two" }));
  await waitFor(() => expect(viewerApi.tableSelectSheet).toHaveBeenCalledWith("t-fake-1", 1));
  expect(await screen.findByText("fake-z-3")).toBeInTheDocument();
  expect(screen.getByRole("columnheader", { name: /fake_other/ })).toBeInTheDocument();
  expect(screen.queryByRole("columnheader", { name: /fake_count/ })).toBeNull();
  expect(vi.mocked(viewerApi.tableRows).mock.calls.length).toBeGreaterThan(rowsBefore);
  expect(vi.mocked(viewerApi.tableRows).mock.calls.at(-1)?.[1]).toBe(0);
  expect(within(tabs).getByRole("tab", { name: "Fake two" })).toHaveAttribute(
    "aria-selected",
    "true",
  );

  cleanup();
  resetCore(fakeInfo({ format: "xlsx", sheets: ["Fake only"], delimiter: null, encoding: null }));
  renderTable();
  await rowsShown();
  expect(screen.queryByRole("tablist")).toBeNull();
});

test("header_toggle", async () => {
  renderTable();
  await rowsShown();
  const toggle = headerToggle();
  expect(toggle).not.toBeNull();
  vi.mocked(viewerApi.tableSetHeader).mockResolvedValue(fakeInfo({ header: false }));
  fireEvent.click(toggle as HTMLElement);
  await waitFor(() => expect(viewerApi.tableSetHeader).toHaveBeenCalledWith("t-fake-1", false));

  cleanup();
  resetCore(fakeInfo({ format: "xlsx", sheets: ["Fake one"], delimiter: null, encoding: null }));
  renderTable();
  await rowsShown();
  expect(headerToggle()).toBeNull();
});

test("sort_cycles_and_sets_aria_sort", async () => {
  renderTable();
  await rowsShown();
  const header = () => screen.getByRole("columnheader", { name: /fake_count/ });
  const button = () => within(header()).getByRole("button");
  expect(button()).toHaveAccessibleName(/fake_count/);
  const tooltip = button().getAttribute("title") ?? header().getAttribute("title") ?? "";
  expect(tooltip).toMatch(/fake_count/);
  expect(tooltip).toMatch(/number/);

  const steps: [number | null, boolean, string][] = [
    [1, false, "ascending"],
    [1, true, "descending"],
    [null, false, "none"],
  ];
  for (const [column, descending, aria] of steps) {
    const rowsBefore = vi.mocked(viewerApi.tableRows).mock.calls.length;
    vi.mocked(viewerApi.tableSort).mockResolvedValueOnce(
      fakeInfo({ sort: column === null ? null : { column, descending } }),
    );
    fireEvent.click(button());
    await waitFor(() =>
      expect(viewerApi.tableSort).toHaveBeenLastCalledWith("t-fake-1", column, descending),
    );
    await waitFor(() => expect(header()).toHaveAttribute("aria-sort", aria));
    await waitFor(() =>
      expect(vi.mocked(viewerApi.tableRows).mock.calls.length).toBeGreaterThan(rowsBefore),
    );
  }
  expect(viewerApi.tableSort).toHaveBeenCalledTimes(3);

  vi.mocked(viewerApi.tableSort).mockRejectedValueOnce("Too many rows to sort");
  fireEvent.click(button());
  expect(await screen.findByText(/Too many rows to sort/)).toBeInTheDocument();
});

const findField = () => screen.queryByRole("searchbox") ?? screen.getByRole("textbox");

async function openFind() {
  const cell = document.querySelector<HTMLElement>('[role="gridcell"][aria-selected="true"]');
  fireEvent.keyDown(cell ?? screen.getByRole("grid"), { key: "f", code: "KeyF", ctrlKey: true });
  return waitFor(findField);
}

test("find_selects_the_cell", async () => {
  vi.spyOn(navigator, "platform", "get").mockReturnValue("Win32");
  renderTable();
  await rowsShown();
  const field = await openFind();
  expect(screen.getByRole("button", { name: "Previous" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Next" })).toBeInTheDocument();
  vi.mocked(viewerApi.tableFind).mockResolvedValueOnce({ row: 700, column: 2 });
  fireEvent.change(field, { target: { value: "fake-c-70" } });
  fireEvent.keyDown(field, { key: "Enter", code: "Enter" });
  await waitFor(() =>
    expect(viewerApi.tableFind).toHaveBeenCalledWith(
      "t-fake-1",
      "fake-c-70",
      { row: 0, column: 0 },
      false,
    ),
  );
  await waitFor(() => expect(list.scrolls().map(indexOf)).toContain(700));
  list.setRange(690, 740);
  await waitFor(() => expect(viewerApi.tableRows).toHaveBeenCalledWith("t-fake-1", 500, 500));
  await waitFor(() => expect(gridcellWith("fake-c-700")).toHaveAttribute("aria-selected", "true"));

  vi.mocked(viewerApi.tableFind).mockResolvedValueOnce({ row: 699, column: 2 });
  fireEvent.keyDown(findField(), { key: "Enter", code: "Enter", shiftKey: true });
  await waitFor(() =>
    expect(viewerApi.tableFind).toHaveBeenLastCalledWith(
      "t-fake-1",
      "fake-c-70",
      { row: 700, column: 2 },
      true,
    ),
  );
});

test("no_more_matches", async () => {
  vi.spyOn(navigator, "platform", "get").mockReturnValue("Win32");
  renderTable();
  await rowsShown();
  const field = await openFind();
  vi.mocked(viewerApi.tableFind).mockResolvedValueOnce(null);
  fireEvent.change(field, { target: { value: "fake-missing" } });
  fireEvent.keyDown(field, { key: "Enter", code: "Enter" });
  expect(await screen.findByText(/No more matches/)).toBeInTheDocument();
});

const indexOf = (s: unknown) => (typeof s === "number" ? s : (s as { index: number }).index);
