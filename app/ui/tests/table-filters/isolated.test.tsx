import { cleanup, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as viewerApi from "../../src/viewer/viewerApi";
import { mockVirtuoso } from "../helpers/virtuoso";
import { bodyText, fakeFile, fakeInfo, renderTable, resetCore } from "./helpers";

vi.mock("../../src/viewer/viewerApi");

beforeEach(() => {
  mockVirtuoso();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const READER_FAILED = "This file is too large or too damaged to read here";
const READER_EVICTED = "Closed to make room; Reload";

const PARQUET = fakeInfo({
  format: "parquet",
  delimiter: null,
  encoding: null,
  isolated: true,
});
const parquetFile = () => fakeFile({ name: "fake-rows.parquet", path: "/fake/root/fake.parquet" });

test("isolated_tables_say_so", async () => {
  resetCore(PARQUET);
  renderTable({ file: parquetFile() });
  expect(await screen.findByText("fake-c-0")).toBeInTheDocument();
  expect(bodyText()).toMatch(/Read in a separate process/);

  cleanup();
  resetCore(fakeInfo());
  renderTable();
  await screen.findByText("fake-c-0");
  expect(bodyText()).not.toMatch(/Read in a separate process/);

  for (const line of [READER_FAILED, READER_EVICTED]) {
    cleanup();
    resetCore(PARQUET);
    vi.mocked(viewerApi.tableRows).mockRejectedValue(line);
    renderTable({ file: parquetFile() });
    await waitFor(() => expect(bodyText()).toContain(line));
    expect(screen.getByRole("button", { name: "Open in default app" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Reload" })).toBeInTheDocument();
    expect(screen.queryByText("fake-c-0")).toBeNull();
  }
});
