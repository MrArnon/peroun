---
id: P4-T13
title: "Changes in the code viewer"
plan: plan-4-viewers
status: done
depends_on: [P4-T12]
test_commit: e0e583752552d69a251e8230e5c1c987f9f375c1
feat_commit: ace84ad123eda46ef416e78be06043f531dce97d
---

# P4-T13: Changes in the code viewer

Lane G, second. A file with changes against the last commit shows them in place, in the existing
diff colours with word marks and gutter bars, and switches to its diff, inline or side by side,
with three lines of context or the whole file.

## Files

- Modify: `app/ui/src/viewer/code/CodeView.tsx`, `app/ui/src/viewer/code/{lines.tsx,code.css}`
- Create: `app/ui/src/viewer/code/changes/{model.ts,Gutter.tsx,SummaryLine.tsx,ModeSwitch.tsx,
  SideBySide.tsx,InlineDiff.tsx,changes.css}`
- Tests: `app/ui/tests/code-viewer/changes/**`, with `../../src/api` (for `gitFileDiff`) and
  `../../src/viewer/viewerApi` (for `gitFileDiffFull`) mocked and the virtual list through
  `tests/helpers/virtuoso.tsx`
- Changelog: `changelog.d/code-changes.added.md` ("The code viewer shows a file's changes against
  the last commit in place, and as a diff inline or side by side.")

## Behaviour

- **When.** `file.repo` set: `gitFileDiffFull(repo.cwd, repo.path)` on mount and on each
  `reloadKey`; `file.repo` null asks nothing and shows "Not in a git repository" in the summary
  line, plainly.
- **Model.** From the answer's single hunk, in order: a run of removed lines followed by a run of
  added lines is one change block — its added lines are `changed`, its removed lines are shown as
  removed rows above the block's first new line, and `pairWords` gives word marks to the pairs; a
  run of added lines alone is `added`; a run of removed lines alone is a deletion marked above the
  next new line (or after the last line). The model keeps, per new line, its kind and parts; per
  position, the removed rows; and the start of every block in order.
- **File mode.** Rows of `changed` and `added` lines get `diff-add` tints with word marks; removed
  rows are `diff-del` tinted, with an old line number in the gutter and none in the new one. The
  gutter's change column: a green bar (`--add-bar`) for added, a blue bar (`--info-edge`) for
  changed, a red triangle (`--del-bar`) at a deletion. Each tinted row has hidden text "added",
  "changed" or "removed". "Hide removed lines" (a toggle in the toolbar) folds removed rows into
  their triangle.
- **Summary line** above the lines: "Changes against the last commit: +12 −4" with "Show diff";
  "No changes against the last commit"; or why there is no overlay: "Not in a git repository",
  "Binary file", "Ignored by git", "Too large to compare", or the core's message.
- **Mode switch** in the toolbar: "File" and "Diff" (a radio group; initial value from `mode`,
  reset when the prop changes). In Diff: "Inline" and "Side by side" (a radio group, kept in
  `peroun.viewer.diffLayout`) and "Whole file" (a toggle, off by default).
- **Inline.** Without "Whole file": `gitFileDiff(repo.cwd, repo.path)` rendered by the Changes
  view's `HunkView`. With it: the full answer through `HunkView`.
- **Side by side.** Two columns, old left and new right, each with its line numbers; context lines
  on both; within each block removed and added lines pair row by row with word marks, the longer
  side's extra rows facing an empty filler row; a hunk header row between hunks. A virtual list,
  so both columns scroll as one. Without "Whole file" from `gitFileDiff`, with it from the full
  answer.
- **Changes navigation.** "Previous change" and "Next change" buttons, F7 and Shift+F7, move to
  the start of the previous or next block (file mode) or hunk block (diff modes), scrolling it to
  the top third; at either end they do nothing.
- Diff text passes through `visibleText`; nothing renders as markup.

## Interfaces

Existing interfaces this task uses (unchanged):

```ts
// api.ts
export type ChangeStatus = "added" | "modified" | "deleted" | "renamed" | "untracked"
  | "typeChanged";
export type DiffLine = { op: " " | "-" | "+"; text: string; oldNo: number | null;
  newNo: number | null };
export type Hunk = { oldStart: number; oldLines: number; newStart: number; newLines: number;
  header: string; lines: DiffLine[] };
export type FileDiff = { path: string; status: ChangeStatus; binary: boolean; tooLarge: boolean;
  hunks: Hunk[] };
export const gitFileDiff = (cwd: string, path: string) =>
  invoke<FileDiff>("git_file_diff", { cwd, path });
// changes/HunkView.tsx
export const HunkView: React.MemoExoticComponent<(props: { hunks: Hunk[] }) => JSX.Element>;
  // a <figure aria-label="Diff"> of rows with classes diff-ctx, diff-del, diff-add
// changes/wordPairs.ts (P4-T02): pairWords, Marked, WORD_CELL_BUDGET
// changes/visible.tsx: visibleText(text: string): ReactNode
```

The side-by-side list uses `Virtuoso` with `totalCount`, `itemContent` and a ref's
`scrollToIndex` only.

New:

```ts
// code/changes/model.ts
export type LineKind = "added" | "changed" | null;
export type ChangeModel = {
  kinds: LineKind[];                       // per new line, index = newNo - 1
  parts: Map<number, WordPart[]>;          // word marks for changed lines, by index
  removedAt: Map<number, Marked[]>;        // removed rows shown before new line index (n = end)
  blocks: number[];                        // start index of each change block, ascending
  added: number; removed: number;
};
export function buildModel(diff: FileDiff, lineCount: number): ChangeModel;
export type SideRow =
  | { kind: "header"; text: string }
  | { kind: "pair"; left: Marked | null; right: Marked | null };
export function sideRows(hunks: Hunk[]): SideRow[];
```

## Tests

UI, `app/ui/tests/code-viewer/changes/`:

- `lines_are_classified_from_the_full_diff`: a full hunk with an added run, a removed run followed
  by an added run, and a removed run alone → kinds `added`, `changed`, and a deletion; `added` and
  `removed` counts match.
- `removed_rows_sit_above_the_next_line`: the removed rows of a block appear before its first new
  line; a deletion after the last line appears at the end.
- `changed_lines_get_word_marks`: `let a = 1` → `let a = 2` renders `<mark data-change="add">2`
  in the new row and `data-change="del"` in the removed row.
- `gutter_shapes_per_kind`: added, changed and deletion rows carry the gutter classes for a bar, a
  blue bar and a triangle; each has a distinct shape class, not only a colour.
- `hide_removed_lines`: the toggle hides removed rows and keeps the triangles.
- `summary_line_counts`: "+12 −4"; "Show diff" switches the radio group to Diff; an empty hunk
  list → "No changes against the last commit".
- `inline_diff_uses_three_lines_of_context`: Diff + Inline calls `gitFileDiff` and renders
  `HunkView` with its answer.
- `whole_file_widens_the_context`: "Whole file" renders the `gitFileDiffFull` answer instead, in
  both layouts.
- `side_by_side_pairs_runs_with_fillers`: `sideRows` of three removed and one added line → three
  pair rows, the last two with `right: null`; context lines on both sides; a header row per hunk.
- `next_and_previous_change`: with blocks at lines 5 and 40, F7 scrolls to index 4, F7 again to 39,
  Shift+F7 back; at the ends nothing happens.
- `not_shown_reasons`: answers with `binary`, `tooLarge`, a rejection with "This file is ignored by
  git" and another error → their summary lines; the lines stay plain.
- `outside_a_repository_asks_nothing`: `file.repo` null → no git call, "Not in a git repository".
- `refresh_on_reload`: a new `reloadKey` asks for the diff again.
- `hidden_text_names_each_kind`: rows' accessible text includes "added", "changed", "removed".
- `diff_text_is_inert`: a removed line `<img src=x onerror=alert(1)>` with U+202E renders as text
  with a visible mark, in file mode and side by side.

## Steps

- [ ] Write the tests above in a sparse worktree; run `npm run --workspace app/ui test:run --
  tests/code-viewer/changes`; they fail. Commit `test(P4-T13): …`.
- [ ] The model and side rows; the gutter, summary line and mode switch; file-mode tints and
  removed rows; inline and side-by-side diffs; navigation.
- [ ] The tests pass, P4-T12's still pass; `cargo xtask check` passes; `CodeView` within 14 KiB.
- [ ] `feat(P4-T13): …`.
