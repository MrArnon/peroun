---
id: P3-T34
title: "Changes view"
plan: plan-3c-composer-and-sessions
status: done
depends_on: [P3-T19]
test_commit: 0b00e7dd604f595f019a66be578d020cb713d3c1
feat_commit: bcb050c7e28dbad4e877abdbe46f831b822c5f39
---

# P3-T34: Changes view

Lane G. The lazy `ChangesView` lists the files a session changed and shows each one's diff
against the last commit in the existing diff style. It replaces P3-T19's placeholder; P3-T36
opens it in a tab. The core lands in P3-T26 (mocked in tests).

## Files

- Modify: `app/ui/src/changes/ChangesView.tsx` and `touched.ts` (the placeholders)
- Create: `app/ui/src/changes/{visible.tsx,FileRows.tsx,HunkView.tsx,changes.css}`
- Tests: `app/ui/tests/changes/touched.test.ts`, `app/ui/tests/changes/visible.test.tsx`,
  `app/ui/tests/changes/changes-view.test.tsx`
- Changelog: `changelog.d/changes-view.added.md`

## Behaviour

- **Touched files** (`touchedFiles`): from the session's chat items, every tool item named
  `Write`, `Edit`, `MultiEdit` or `NotebookEdit` whose input has a string `file_path` (or
  `notebook_path`). Paths inside `cwd` become relative with `/`; others stay absolute and are
  listed under "Outside this folder" without a diff. Each path once, sorted.
- **Scope:** a radio group "Show": "This session's files" (default) or "All changes in this
  folder". The first asks `gitChanges(cwd, <the relative touched paths>)` (nothing to ask when there
  are none: "This session has not changed any files yet."); the second `gitChanges(cwd, null)`.
- **Header:** "Changes", the folder, "Compared with the last commit", a Refresh button. The view
  refreshes on mount, on Refresh, and when the session's `lastTurn` changes (a turn ended), keeping
  the shown file when it is still listed.
- **List:** one button per file (`aria-current="true"` on the shown one): the status letter and
  word ("A Added", "M Modified", "D Deleted", "R Renamed", "U Untracked", "T Type changed"), the
  path (a rename shows "old → new"), and `+N −M`, or "Binary". Touched files git reports no change
  for are counted in a line "N touched files have no changes against the last commit." Paths in
  `ignored` are listed under "Not shown: ignored by git", without buttons. `truncated` adds "More
  files changed than are listed."
- **Not a repository:** the touched files are listed without buttons, with "Diffs need a git
  repository."
- **Diff:** the first listed file is shown at the start. `gitFileDiff(cwd, path)`: `binary` →
  "Binary file"; `tooLarge` → "Too large to show"; else each hunk as a muted header line, then its
  lines with the chat's diff classes (`diff-line`, `diff-add`, `diff-del`, `diff-ctx`), old and new
  numbers in `diff-gutter` cells, the `+`, `-` or space prefix and one space as text, and word marks
  (`<mark data-change>`) on a removed line directly followed by an added one, from
  `chat/wordDiff`. An "Open" button opens the file with the system's default app
  (`resolvePath(cwd, path)`, then `openPath`); a deleted file has no Open button.
- **Visible controls** (`visibleText`): in file paths and diff text, bidi formatting characters
  (U+061C, U+200E, U+200F, U+202A–U+202E, U+2066–U+2069), zero-width ones (U+200B–U+200D, U+2060,
  U+FEFF) and C0 controls other than tab become a marked `<U+202E>`-style span
  (`class="text-control"`, with a `title` "Hidden character U+202E"); the rest stays text.
- **Errors:** a rejected call shows its message under the header (the core's messages are fixed
  phrases), and the rest of the view stays usable.
- Styles reuse the diff tokens; no new colours. The chunk stays within 16 KiB.

## Interfaces

```tsx
// app/ui/src/changes/touched.ts
export const EDIT_TOOLS: readonly string[]; // Write, Edit, MultiEdit, NotebookEdit
export function touchedFiles(items: ChatItem[], cwd: string):
  { inside: string[]; outside: string[] };
// app/ui/src/changes/visible.tsx
export function visibleText(text: string): ReactNode;
export function hiddenCharacters(text: string): string[];   // e.g. ["U+202E"]
// app/ui/src/changes/ChangesView.tsx
export default function ChangesView(props: ChangesViewProps): JSX.Element;
```

## Tests

`app/ui/tests/changes/touched.test.ts`:

- `edit_tools_give_paths`: tool items `Write /repo/src/a.ts`, `Edit /repo/src/a.ts`,
  `MultiEdit /repo/b.md`, `NotebookEdit` with `notebook_path /repo/n.ipynb`, `Read /repo/c.ts`,
  `Write /elsewhere/x.txt` with `cwd` `/repo` → inside `b.md`, `n.ipynb`, `src/a.ts`; outside
  `/elsewhere/x.txt`; no `c.ts`.
- `windows_paths`: `C:\repo\src\a.ts` with `cwd` `C:\repo` → `src/a.ts`.
- `bad_inputs_are_skipped`: a tool input without a string path, or `null`, is skipped.

`app/ui/tests/changes/visible.test.tsx`:

- `bidi_and_zero_width_are_marked`: `"a\u202Eb\u200Bc"` renders `a`, a mark "<U+202E>", `b`,
  a mark "<U+200B>", `c`; `hiddenCharacters` gives both codes.
- `tabs_and_plain_text_stay`: `"a\tb é"` renders as it is, no marks.
- `markup_is_text`: `"<script>x</script>"` renders as text; no `script` element.

`app/ui/tests/changes/changes-view.test.tsx`, rendering `ChangesView` with a `ChatStore` holding
tool items, and `gitChanges`, `gitFileDiff`, `resolvePath` and `openPath` mocked:

- `session_scope_asks_for_touched_files`: → `gitChanges("/repo", ["src/a.ts", "b.md"])`.
- `folder_scope_asks_for_everything`: choosing "All changes in this folder" →
  `gitChanges("/repo", null)`.
- `rows_show_status_path_and_counts`: modified `src/a.ts` +2 −1, renamed `c.txt → c2.txt`, a
  binary file → "M Modified … +2 −1", "R Renamed c.txt → c2.txt", "Binary".
- `first_file_is_shown`: → `gitFileDiff("/repo", "src/a.ts")`; its row has `aria-current`.
- `hunks_render_with_numbers_and_marks`: a hunk with a context line, a removed and an added line →
  the header line, three `diff-line` rows with the right classes and gutter numbers, `-` and `+`
  prefixes, and a `mark` on the changed word.
- `binary_and_large`: `binary` → "Binary file"; `tooLarge` → "Too large to show".
- `ignored_and_unchanged`: `ignored: [".env"]` → ".env" under "Not shown: ignored by git" with no
  button; a touched file absent from the answer → "1 touched file has no changes against the last
  commit."
- `not_a_repository`: `repo: false` → the touched files and "Diffs need a git repository."; no
  `gitFileDiff` call.
- `no_touched_files`: an empty session → "This session has not changed any files yet."; no call.
- `refresh_after_a_turn`: a `turnEnd` dispatched to the store → `gitChanges` called again; the
  shown file stays.
- `open_uses_the_system_app`: "Open" → `resolvePath("/repo", "src/a.ts")` then `openPath`.
- `errors_are_shown`: `gitChanges` rejects "Git took too long" → that text.
- `diff_text_is_inert`: a diff line `<img src=x>` and `\u202E` → text and a visible mark.

## Steps

- [ ] Write the tests above in a sparse worktree without implementation sources.
- [ ] Run `npm run --workspace app/ui test:run -- tests/changes`; they fail. Commit
  `test(P3-T34): …`.
- [ ] `touched.ts`, `visible.tsx`, the rows, the hunk view and the view.
- [ ] The tests pass; `npm run --workspace app/ui typecheck`; `cargo xtask check` (the chunk is
  not yet rendered by the app, so its budget file comes with P3-T36).
- [ ] Changelog fragment ("A Changes view lists the files a session changed and shows each diff
  against the last commit.") and `feat(P3-T34): …`.
