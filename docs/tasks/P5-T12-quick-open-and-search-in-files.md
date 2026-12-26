---
id: P5-T12
title: "Quick open and search in files"
plan: plan-5-editor
status: done
depends_on: [P5-T11]
test_commit: 7664beda764db7d97570507e902ee4da47eb4668
feat_commit: 916fa6281ad3e9ed49dc42282607211c5fcbbbe2
---

# P5-T12: Quick open and search in files

Lane G, second. The lazy `QuickOpen` dialog finds a file by name in the focused folder, and the
lazy `SearchPanel` finds text in its files; both open results for editing.

## Files

- Modify: `app/ui/src/quickopen/QuickOpen.tsx`, `app/ui/src/search/SearchPanel.tsx` (the
  placeholders)
- Create: `app/ui/src/quickopen/{parse.ts,quickopen.css}`, `app/ui/src/search/{Results.tsx,
  search.css}`
- Tests: `app/ui/tests/{quick-open,search}/**`, with `../../src/api` mocked (`workspaceFiles`) and
  `../../src/editor/editorApi` mocked (`filesSearch`)
- Changelog: `changelog.d/find-files.added.md` ("Quick Open finds a file by name, and Search in
  Files finds text in a folder's files.")

## Behaviour

### Quick open

- A modal dialog over the focused pane, labelled "Quick open", with a field and a list. Typing asks
  `workspaceFiles(folder, query, 50)` 80 ms after the last keystroke (a newer answer replaces an
  older one; an older one arriving late is dropped); files only (folders left out), each row its
  name and its folder relative to `folder`, the matched letters marked.
- `parse(text)`: `name:42` or `name:42:7` asks for `name` and opens at line 42 (column 7); a
  trailing `:` alone is part of the name.
- An empty field lists `recent` (newest first, at most 20) then nothing else.
- Up and Down move (wrapping), Enter opens `openFile(<folder>/<path>, { edit: true, line?,
  column? })` and closes; ⌘Enter (Ctrl+Enter) opens with `side: true`; Escape closes and focus
  returns to where it was. `truncated` adds "Showing 50; type more to narrow"; no folder says
  "Open a session or a repository first"; no match "No files match".

**Accessibility:** the WAI-ARIA combobox pattern: the field `role="combobox"` with
`aria-controls`, `aria-activedescendant`, the list `role="listbox"`; the count in a status region.

**Budget:** `QuickOpen` at most 3 KiB gzip.

### Search in files

- The panel: a search field, three toggle buttons ("Match case", "Whole word", "Regular
  expression", each with `aria-pressed`), a "Files to include" field, and the results. A search
  runs 300 ms after the last change of any of them, with `filesSearch(folder, { text, matchCase,
  wholeWord, regex, include })`; an empty text shows nothing; a newer answer replaces an older,
  and a late older one is dropped. "Searching…" shows while one runs.
- Results (`Results.tsx`): one group per file (its relative path, its match count, open by
  default), one row per hit with its line number and its `text` with the match marked (`cut` and
  `column` place the mark), shown through Plan 4's `visibleText`; a summary line "12 matches in 3
  files", plus "Showing the first 2,000 matches" when `capped` and "The search stopped after
  10 s" when `timedOut`; an `error` shows "This pattern is not valid" and its text.
- Enter or a click on a hit: `openFile(<folder>/<path>, { edit: true, line, column: column + 1 })`.
  "Collapse all" closes every group.
- Up and Down move through rows (a tree of files and hits, as the file tree's keys).

**Accessibility:** results as a WAI-ARIA tree; the toggles are buttons with `aria-pressed`; the
summary is a status region.

**Budget:** `SearchPanel` at most 5 KiB gzip.

## Interfaces

```ts
// quickopen/QuickOpen.tsx and search/SearchPanel.tsx: default exports taking P5-T02's
// QuickOpenProps and SearchProps
// quickopen/parse.ts
export function parse(text: string): { query: string; line: number | null; column: number | null };
export const QUICK_OPEN_DELAY_MS = 80;
// search/SearchPanel.tsx
export const SEARCH_DELAY_MS = 300;
```

## Tests

UI, `app/ui/tests/quick-open/`:

- `asks_workspace_files_after_a_pause`: typing `bet` calls `workspaceFiles(folder, "bet", 50)` once
  after 80 ms; folders in the answer are left out.
- `late_answers_are_dropped`: an answer for `be` arriving after the one for `bet` changes nothing.
- `keys_move_and_open_for_editing`: Down, Enter → `openFile("<folder>/src/beta.ts", { edit: true
  })` and `onClose`.
- `mod_enter_opens_to_the_side`.
- `name_colon_line`: `parse("beta.ts:42:7")` → `beta.ts`, 42, 7; Enter opens with `line: 42,
  column: 7`; `parse("a:")` keeps `a:` as the query.
- `empty_field_shows_recent`.
- `notes`: `truncated` → "Showing 50; type more to narrow"; none → "No files match"; no folder →
  "Open a session or a repository first".
- `escape_returns_focus`.
- `combobox_roles`: `role="combobox"` with `aria-activedescendant` following the selection.
- `quick_open_is_lazy`: `QuickOpenSlot` imports `./QuickOpen` dynamically, only when `open`.

UI, `app/ui/tests/search/`:

- `searches_after_a_pause`: typing `alpha` calls `filesSearch` once after 300 ms with the toggles'
  values and `include: null`.
- `toggles_and_include_reach_the_query`: pressing "Match case" and typing `src/**` in "Files to
  include" search again with `matchCase: true, include: "src/**"`.
- `late_answers_are_dropped`.
- `results_group_by_file`: two files with 2 and 1 hits → two groups with counts and "3 matches in
  2 files".
- `marks_sit_on_the_match`: a hit with `cut` 10, `column` 15, `length` 5 marks the five characters
  starting at index 5 of `text`; a U+202E in `text` shows as `<U+202E>`.
- `opens_at_line_and_column`: Enter on a hit at line 7, column 4 → `openFile(…, { edit: true,
  line: 7, column: 5 })`.
- `caps_and_time_notes`: `capped` and `timedOut` show their lines.
- `invalid_pattern_says_so`: `error` shows "This pattern is not valid" with its text.
- `collapse_all`.
- `result_text_is_inert`: a hit text `<b>x</b>` shows as text.
- `search_panel_is_lazy`: `SearchSlot` imports `./SearchPanel` dynamically.

## Steps

- [ ] Write the tests above in a sparse worktree; run `npm run --workspace app/ui test:run --
  tests/quick-open tests/search`; they fail. Commit `test(P5-T12): …`.
- [ ] Quick open with its parser; the search panel with its results.
- [ ] The tests pass; `cargo xtask check` passes; both chunks within their budgets.
- [ ] `feat(P5-T12): …`.
