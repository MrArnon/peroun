---
id: P4-T26
title: "Filters and SQL in the grid"
plan: plan-4b-viewers-follow-up
status: done
depends_on: [P4-T21]
test_commit: c795c3cf65f8882fa6a67a2e7953cc9b831dec7b
feat_commit: c48514b2d9ae8c9ecd6ae996a232686cec08c8ec
---

# P4-T26: Filters and SQL in the grid

Lane I. Plan: `docs/plans/plan-4b-viewers-follow-up.md`; spec Sections 2, 3 and 4 (the status
line). The filter row and the any-cell field in `TableView`, the lazy `SqlBar`, the query tool row
in Settings → Viewers, and the isolated tables' status. Tested against mocks of
`viewer/viewerApi.ts`.

## Files

- Modify: `app/ui/src/viewer/table/**` (not `limits.ts` or `sql/SqlBarSlot.tsx`), including
  `TableView.tsx`, new `FilterRow.tsx`, `ConditionMenu.tsx`, `AnyCell.tsx`, `sql/SqlBar.tsx` (the
  placeholder P4-T21 made), `QueryToolSetting.tsx` (the placeholder), `table.css`
- Tests: new `app/ui/tests/table-filters/**`
- Changelog: none (P4-T24 and P4-T25 carry the lines)

## Behaviour

- **Filter row.** "Filter" in the table toolbar (and ⌘⇧L, Ctrl+Shift+L) toggles a row under the
  sticky header: one text field per column, labelled "Filter <column name>", with a condition
  menu button (WAI-ARIA menu button) at its start. The menu offers the text operators for every
  column and the number or date operators for `number` and `date` columns; `between` shows a
  second field; `empty` and `not empty` hide the field. Typing sends `tableFilter` after
  `FILTER_DEBOUNCE_MS`; Enter sends at once; Escape in a field clears it.
- **Any cell.** "Rows containing…" above the grid while the filter row shows.
- **Status.** "1,234 of 12,345 rows" in the status line while a filter holds, with "Clear filters";
  while `filtering`, "Filtering… 40,000 rows read" (from polling `table_status` every 500 ms while
  visible, as Plan 4's counting does). The row-number column shows `TableRows.numbers`.
- **Checks.** The UI keeps at most `FILTERS_MAX` conditions (the field after the 16th set is
  disabled with "At most 16 filters") and at most `FILTER_VALUE_MAX` bytes a value (measured in
  UTF-8; the field stops taking text). A refusal from the core shows in the status region.
- **SQL bar.** "SQL" in the toolbar, shown when `queryTool().usable` and the format is CSV, TSV,
  Parquet, or `.xlsx`/`.xlsm` with `spreadsheet`; else absent, with a tooltip on a disabled button
  saying why ("No query tool found", "This query tool is too old for safe use here", "Your query
  tool has no reader for this format here"). It loads `SqlBar` through `SqlBarSlot`: a labelled
  multi-line field (`SELECT * FROM t LIMIT 100` at first, kept per table in the window), "Run"
  (⌘Enter, Ctrl+Enter), "Stop" while running, and the line "Runs your query tool, `duckdb`, on
  this file". A `result` replaces the grid's table id with the result's (sorting, find and filters
  work on it), with "Back to the file" (which calls Plan 4's `tableClose` on the result id; the
  core closes a result on each new Run too) and "N rows (cut at 10,000)" when `cut`; an `error`
  shows its
  text as text under the bar; `refused` shows its line; `stopped` shows "Stopped".
- **Settings → Viewers.** `QueryToolSetting`: "Query tool: `duckdb` <version> at <path>" or "No
  query tool found", "Choose…" (calls `queryToolPick`) and "Use found" (calls `queryToolReset`,
  shown when a chosen program is set), and the too-old line when it applies.
- **Isolated tables.** When `info.isolated`, the status line adds "Read in a separate process"; a
  `READER_FAILED` or `READER_EVICTED` answer shows the view's error with "Open in default app" and
  Reload.

## Interfaces

Copied verbatim from P4-T21:

```ts
export const tableFilter = (tableId: string, filter: TableFilter | null) =>
  invoke<TableInfo>("table_filter", { tableId, filter });
export const tableQuery = (tableId: string, sql: string) =>
  invoke<QueryOutcome>("table_query", { tableId, sql });
export const tableQueryStop = (tableId: string) => invoke<void>("table_query_stop", { tableId });
export const queryTool = () => invoke<QueryTool>("query_tool");
export const queryToolPick = () => invoke<QueryTool>("query_tool_pick");
export const queryToolReset = () => invoke<QueryTool>("query_tool_reset");
export const tableClose = (tableId: string) => invoke<void>("table_close", { tableId }); // Plan 4
type SqlBarSlotProps = { info: TableInfo; tool: QueryTool; onResult: (r: TableInfo | null) => void };
```

The spec's `TableFilter`, `ColumnCondition`, `FilterOp`, `QueryTool`, `QueryOutcome` and the
grown `TableInfo` and `TableRows` (with `numbers: number[]`) are in `api.ts` from P4-T21;
`FILTERS_MAX`, `FILTER_VALUE_MAX` and `FILTER_DEBOUNCE_MS` are in `viewer/table/limits.ts`.

## Tests

With mocks of the wrappers above and Plan 4's table mocks (`app/ui/tests/helpers/**`):

- `filter_row_fields_per_column`: Filter and ⌘⇧L/Ctrl+Shift+L toggle the row; one labelled field
  per column.
- `condition_menu_by_column_type`: text columns offer seven operators, number and date columns
  thirteen; `between` adds a field; `empty` hides it.
- `typing_filters_after_the_pause`: fake timers; one `tableFilter` call after
  `FILTER_DEBOUNCE_MS` with the spec's shape; Enter sends at once; Escape clears.
- `any_cell_field`: the `any` member.
- `status_shows_filtered_of_total`, `clear_filters` (sends `null`).
- `filtering_progress_and_change`: `filtering` true shows the progress line; a new filter while it
  runs sends at once.
- `filter_limits_are_checked_before_sending`: the 17th field disabled; a value stops at 1,024 UTF-8
  bytes (a multi-byte character not split).
- `sql_bar_runs_and_shows_results`: Run and ⌘Enter call `tableQuery`; a `result` shows its rows in
  the grid and the cut line.
- `back_to_the_file`: the file's table id again, its sort and filter kept; `tableClose` called once
  with the result's id.
- `sql_errors_are_text`: an error holding `<b>` shows the characters.
- `stop_a_running_query`: Stop calls `tableQueryStop`; `stopped` shows its line.
- `sql_needs_a_usable_tool`: each of the three reasons as the disabled button's tooltip.
- `query_tool_setting_shows_and_chooses`: the found and chosen states, Choose… and Use found.
- `isolated_tables_say_so`: the status line; `READER_FAILED` and `READER_EVICTED` show the error
  view with its buttons.
- `sql_bar_is_lazy`: the table view without SQL loads no `SqlBar` chunk.
- `filter_fields_are_labelled`: names, the menu's roles, the status region.

## Steps

- [ ] Test author (blind): the tests above, in the `test(P4-T26)` commit.
- [ ] Implementer: green without editing tests; `cargo xtask check` (the chunk budgets).
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
