---
id: P4-T24
title: "Filters in the core"
plan: plan-4b-viewers-follow-up
status: done
depends_on: [P4-T21]
test_commit: 926bba5616b56d9a7694e5fa8cd26c6a7d9327c4
feat_commit: 1a53e54b06ec5dbb9b5afe4af39a22740d7c8836
---

# P4-T24: Filters in the core

Lane B. Plan: `docs/plans/plan-4b-viewers-follow-up.md`; spec Section 2. Column conditions and an
any-cell text over every table, as a list of row numbers within the sort bound, on a worker
thread; sort and find inside the filter; in-memory result tables for SQL.

## Files

- Modify: `crates/peroun-tables/src/{lib,sort,find,filter,memory_table}.rs` (lane B owns `lib.rs`
  from P4-T21 on; `api.rs` and `model.rs` are frozen)
- Tests: new `crates/peroun-tables/tests/{filter,memory_table}.rs`,
  `app/src-tauri/tests/viewer_filter.rs`. The test author deletes
  `crates/peroun-tables/tests/stubs_b.rs` and `app/src-tauri/tests/stubs_4b_b.rs` in the
  `test(P4-T24)` commit
- Changelog: `changelog.d/viewers-table-filters.added.md` ("Tables can be filtered by column and
  by any cell's text.")

## Behaviour

- **Checks first.** More than `FILTERS_MAX` conditions, a value over `FILTER_VALUE_MAX` bytes, a
  column outside the table, a `between` without `value2`, or `empty`/`notEmpty` with a value are
  refused with `TableError::TooLarge(FILTER_REFUSED)` ("This filter cannot be used", a constant
  P4-T21 adds). `None` or an empty filter clears it.
- **Matching.** Text conditions compare the cell's display text, case-insensitive by Unicode
  simple case folding; `equals` is the whole text; `startsWith` its start; an empty cell is the
  empty text. Number conditions parse the cell as Plan 4's sort parses numbers (`f64`); a cell that
  is not a number never matches `eq` to `between`. Date conditions take `YYYY-MM-DD` and compare
  the cell's date as the sort does; `between` includes both ends. The column's type from `Info`
  decides number or date; `mixed` and `text` columns take only the text operators (a number
  operator there is refused). `any` matches when any cell of the row contains it.
- **Running.** `Table::filter` starts the pass on a worker thread and returns at once; `Info`
  says `filtering: true` and `filtered` the rows found so far; `rows(offset, limit)` serves the
  filtered rows (with the sort applied over them when a sort is set), and `row_numbers(offset,
  limit)` the file's row numbers of those rows, which the host's `TableOps::rows` puts in its
  `TablePage` and sends as `TableRows.numbers`. A new filter or a clear sets a stop flag the pass
  checks every 4,096 rows; the old pass ends before the new
  one starts. A CSV still counting is filtered up to the counted rows, and the pass continues as
  counting goes on. A table opened in the sealed reader (`open_isolated`) filters inline instead:
  `filter` returns when the pass is complete, so it shows no progress line; and wherever a worker
  thread cannot start, the pass also runs inline (the spec's final-review amendment 3).
- **Bounds.** Past `FILTER_MAX_ROWS` rows in the file, `filter` answers
  `TableError::TooLarge("Too many rows to filter")`. The list holds `u64` row numbers.
- **Sort and find.** A sort orders the filtered rows (its keys read only for them); find searches
  them from the selected cell in shown order; with both, find follows the sorted filtered order.
- **Resets.** `select_sheet` and `set_header` clear the filter; the host's reload reapplies the
  filter the view sends again.
- **Result tables.** `Table::from_rows(columns, rows, note)` holds the rows in memory and serves
  `info`, `rows`, `sort`, `find` and `filter` like a file's table; `Info.format` is `Csv` and its
  `note` is the given one.

## Interfaces

Copied verbatim from P4-T21:

```rust
pub enum FilterOp { Contains, NotContains, Equals, NotEquals, StartsWith, Empty, NotEmpty,
    Eq, Ne, Lt, Le, Gt, Ge, Between }
pub struct ColumnCondition { pub column: usize, pub op: FilterOp, pub value: Option<String>,
    pub value2: Option<String> }
pub struct TableFilter { pub any: Option<String>, pub columns: Vec<ColumnCondition> }
pub const FILTERS_MAX: usize = 16; pub const FILTER_VALUE_MAX: usize = 1024;
pub const FILTER_MAX_ROWS: u64 = SORT_MAX_ROWS;
impl Table {
    pub fn filter(&mut self, filter: Option<TableFilter>) -> Result<(), TableError>;
    #[doc(hidden)]
    pub fn filter_with_limit(&mut self, filter: Option<TableFilter>, max_rows: u64)
        -> Result<(), TableError>;
    pub fn from_rows(columns: Vec<Column>, rows: Vec<Row>, note: Option<String>) -> Table;
    pub fn row_numbers(&mut self, offset: u64, limit: usize) -> Result<Vec<u64>, TableError>;
}
pub struct TablePage { pub rows: Vec<Row>, pub numbers: Vec<u64> }
pub const FILTER_REFUSED: &str = "This filter cannot be used";
pub const FILTER_TOO_MANY: &str = "Too many rows to filter";
impl TableState {
    pub fn filter(&self, table_id: &str, filter: Option<TableFilter>) -> Result<TableInfo, String>;
}
```

`Info` gains `filtered: Option<u64>` and `filtering: bool`; `TableRows` gains `numbers` (P4-T21).

## Tests

- `every_operator_by_column_type`: a synthetic CSV with text, number, date, truth and mixed
  columns; each operator on each type it takes; a number operator on a text column refused.
- `numbers_and_dates_compare_as_values`: `9 < 10`, `2026-01-09 < 2026-01-10`, a cell `n/a` never
  matching `lt`.
- `conditions_combine_with_and`, `any_cell_text_matches_any_column` (case-insensitive, `ß` and
  `SS` folded as simple case folding does, which keeps them apart).
- `filter_limits_hold_at_n_and_n_plus_one`: 16 conditions pass, 17 refused; a 1,024-byte value
  passes, 1,025 refused.
- `too_many_rows_to_filter`: with `FILTER_MAX_ROWS` injected through Plan 4's `sort_with_limit`
  pattern (`filter_with_limit`, test-only), N rows filter and N + 1 answer the line.
- `sort_and_find_stay_inside_the_filter`: sorted filtered rows; find skips rows outside the filter,
  forwards and back.
- `row_numbers_stay_the_files`: the numbers of filtered and sorted rows are their rows in the file.
- `filters_run_while_counting`: a generated 1,000,000-row CSV filtered while counting; `filtering`
  true, `filtered` rising, the final count right (time bound 60 s).
- `a_new_filter_stops_the_running_one`: a second filter during the first's pass; only the second's
  rows are served.
- `sheet_and_header_reset_the_filter`.
- `result_tables_page_sort_and_find`: `from_rows` with 10,000 rows; pages, sort, find and filter.
- `table_filter_answers_the_filtered_count` (host): `table_filter` then `table_status` on a CSV id.
- `filters_survive_a_reload` (host): the same filter sent after a reload's `table_open` answers the
  same rows.

`filter_with_limit` is declared by P4-T21 beside `sort_with_limit`, `#[doc(hidden)]`. P4-T21's
`lib.rs` already holds `Reader::Memory` (with the stub `MemoryTable`), the `isolated` field and a
`row_numbers` right for Plan 4's tables; the constants and types above are in the frozen
`api.rs`.

## Steps

- [ ] Test author (blind): the tests above; delete lane B's stub tests in the `test(P4-T24)` commit.
- [ ] Implementer: green without editing tests; `cargo xtask check`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
