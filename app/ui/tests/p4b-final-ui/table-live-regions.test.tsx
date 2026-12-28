// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { cleanup, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { mockVirtuoso } from "../helpers/virtuoso";
import { renderTable, resetCore, showFilterRow } from "../table-filters/helpers";

vi.mock("../../src/viewer/viewerApi");

beforeEach(() => {
  mockVirtuoso();
  resetCore();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("the_sql_status_line_stays_in_the_accessibility_tree_while_empty", () => {
  const css = readFileSync(
    new URL("../../src/viewer/table/table.css", import.meta.url),
    "utf8",
  ).replace(/\/\*[\s\S]*?\*\//g, "");
  for (const rule of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    if (!rule[1].includes(".tv-sql-line")) continue;
    expect(rule[2], rule[1].trim()).not.toMatch(/display\s*:\s*none|visibility\s*:\s*hidden/);
  }
});

test("the_rows_part_is_one_element_that_turns_live_with_the_filter_row", async () => {
  renderTable();
  const status = await waitFor(() => {
    const el = document.querySelector(".tv-status > span");
    expect(el?.textContent).toMatch(/rows/);
    return el as HTMLElement;
  });
  expect(status).not.toHaveAttribute("role", "status");
  await showFilterRow();
  await waitFor(() => expect(status).toHaveAttribute("role", "status"));
  expect(status.isConnected).toBe(true);
  expect(screen.getAllByRole("status")).toContain(status);
});
