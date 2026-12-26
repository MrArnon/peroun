---
id: P4-T14
title: "Table grid"
plan: plan-4-viewers
status: done
depends_on: [P4-T02]
test_commit: 1282436e5ff28588c4c8e87648a1bf87611f545f
feat_commit: 99c348c179470d849e6e5d739724de69f81ffa27
---

# P4-T14: Table grid

Lane H. The lazy `TableView` shows any table the core opens as a paged virtual grid with a sticky
header, row numbers, typed alignment, sheet tabs, a header switch, keys, copy, a cell bar, sorting
and find.

## Files

- Modify: `app/ui/src/viewer/table/TableView.tsx` (the placeholder)
- Create: `app/ui/src/viewer/table/{pages.ts,Grid.tsx,HeaderRow.tsx,SheetTabs.tsx,FindBar.tsx,
  widths.ts,table.css}`, `app/ui/lazy-chunks.d/TableView.json` (`{ "kb": 10 }`)
- Tests: `app/ui/tests/table-viewer/**`, with `../../src/viewer/viewerApi` mocked and the virtual
  list through `tests/helpers/virtuoso.tsx` (the test sets the rendered range)
- Changelog: `changelog.d/table-viewer.added.md` ("Tables (CSV, TSV, spreadsheets and Parquet)
  show in a grid with sorting and find.")

## Behaviour

- **Open.** `tableOpen(file.id)` on mount and on each `reloadKey` (closing the previous table
  id; a reload keeps the selected cell, clamped to the new size, and the first shown row, passed
  back as `initialTopMostItemIndex`; a reload while sorted asks `tableSort` again for the same
  order), then pages of 500 rows from `tableRows(tableId, offset, 500)` as the visible range needs
  them, cached by page (at most 20 pages kept, the farthest dropped). Rows not loaded yet show as
  empty placeholder rows. While `counting`, `tableStatus` every 500 ms updates the row count; it
  stops when counting ends or the view hides.
- **Grid.** The chat's `Virtuoso` list renders the rows (props: `totalCount` = rows,
  `itemContent`, `rangeChanged` to load pages, `initialTopMostItemIndex`, and a ref whose
  `scrollToIndex` keeps the selection in view); a header row stays above it, scrolling
  sideways with it. `role="grid"` with `aria-rowcount` (rows + 1) and `aria-colcount`; each cell
  `role="gridcell"` with `aria-colindex`; the header cells `role="columnheader"`. A first column of
  row numbers (`rowheader`). Column widths from the header and the first 200 loaded rows: about 7.5
  px a character plus padding, clamped to 60–400 px. `number` and `date` columns are
  right-aligned. Long values end in an ellipsis.
- **Header and sort.** Each column header is a button with the column name and type in its
  tooltip; activating it cycles ascending → descending → the file's order through `tableSort`,
  showing an arrow and setting `aria-sort`; the grid returns to the top and drops its pages.
  "Too many rows to sort" and other refusals show in the status line.
- **Sheets.** More than one sheet: a tab list under the toolbar; choosing one calls
  `tableSelectSheet` and reloads columns and pages.
- **Header switch.** For CSV and TSV, "First row is header" (a toggle) calls `tableSetHeader`.
- **Selection and keys.** One selected cell (row 0, column 0 at first), shown with the focus
  ring; arrows move it, Page Up and Page Down by a screen, Home and End to the row's ends, ⌘Home
  and ⌘End (Ctrl elsewhere) to the first and last row; the selected row scrolls into view. A click
  selects. ⌘C (Ctrl+C) copies the value; Shift+⌘C (Ctrl+Shift+C) copies the row as tab-separated
  text; "Copied" is announced politely.
- **Cell bar.** Under the grid, the selected cell's address (`C12`) and full value, as text,
  scrolling when long.
- **Find.** ⌘F (Ctrl+F): a bar with a field, Previous, Next; Enter and Shift+Enter call
  `tableFind(tableId, query, selected, backwards)`; a hit selects and scrolls to the cell; `null`
  → "No more matches".
- **Status line.** "12,345 rows × 8 columns" ("Counting rows… 1,200,000" while counting), the
  format, the delimiter ("comma", "tab", "semicolon", "pipe") and the encoding when known, and
  the core's `note`.
- **Unmount.** `tableClose(tableId)`; timers cleared.
- Every value renders as text nodes.

## Interfaces

```ts
// table/pages.ts
export const PAGE_ROWS = 500;
export const MAX_PAGES = 20;
export class PageCache {
  constructor(load: (offset: number) => Promise<TableRows>);
  row(index: number): (string | null)[] | undefined;   // undefined while not loaded
  need(first: number, last: number): Promise<void>;     // loads missing pages, drops far ones
  clear(): void;
}
// table/widths.ts
export function columnWidths(names: string[], rows: (string | null)[][]): number[];
export function cellAddress(row: number, column: number): string;   // (11, 2) → "C12"
```

## Tests

UI, `app/ui/tests/table-viewer/`:

- `opens_and_shows_the_first_page`: `tableOpen` answering three columns and 1,200 rows →
  the header names and the first rows' values; `tableRows(tableId, 0, 500)` called once.
- `pages_load_on_scroll`: a range of rows 900–950 → `tableRows(tableId, 500, 500)`; a 21st page
  drops the farthest.
- `counting_status_updates`: `counting: true` → `tableStatus` every 500 ms updates "Counting rows…
  N"; it stops after `counting: false`.
- `sheets_switch`: two sheets → a tab list; choosing the second calls `tableSelectSheet(id, 1)`
  and reloads.
- `header_toggle`: a CSV → the toggle calls `tableSetHeader(id, false)`; a spreadsheet → no toggle.
- `sort_cycles_and_sets_aria_sort`: three activations of a header → `tableSort(id, 1, false)`,
  `(id, 1, true)`, `(id, null, false)`; `aria-sort` `ascending`, `descending`, `none`.
- `numbers_align_right`: a `number` column's cells carry the right-aligned class; `text` cells do
  not.
- `widths_from_the_first_rows`: `columnWidths` clamps to 60 and 400 and grows with the longest
  value.
- `keys_move_the_selection`: arrows, Page Down, Home, End and ⌘End move the selected cell as
  described; the selected cell has `aria-selected`.
- `copy_cell_and_row`: ⌘C copies the value, Shift+⌘C the row joined by tabs (clipboard mocked);
  "Copied" is announced.
- `cell_bar_shows_the_full_value`: a 2,000-character value shows whole in the cell bar with its
  address.
- `find_selects_the_cell`: `tableFind` answering `{ row: 700, column: 2 }` → page 2 loads and the
  cell is selected.
- `no_more_matches`: `tableFind` answering `null` → "No more matches".
- `status_line`: "1,200 rows × 3 columns", "CSV", "comma", "UTF-8".
- `closes_on_unmount`: unmount → `tableClose(tableId)`.
- `reload_keeps_the_selection_and_first_row`: with cell (700, 2) selected and the range at row
  690, a new `reloadKey` → `tableOpen` again, the new `Virtuoso` gets `initialTopMostItemIndex`
  690, and (700, 2) is still selected; with only 100 rows after the reload it is clamped to
  (99, 2).
- `cell_text_is_inert`: a value `=HYPERLINK("http://x")` and `<b>x</b>` render as text.
- `table_view_is_lazy`: `VIEWS.table` imports `./table/TableView` dynamically; the grid imports
  only `Virtuoso` from the virtual list library.

## Steps

- [ ] Write the tests above in a sparse worktree; run `npm run --workspace app/ui test:run --
  tests/table-viewer`; they fail. Commit `test(P4-T14): …`.
- [ ] The page cache and widths; the grid, header, sheets, keys, copy, cell bar, find and status.
- [ ] The tests pass; `cargo xtask check` passes; `TableView` within 10 KiB and the initial chunk
  unchanged by this task.
- [ ] `feat(P4-T14): …`.
