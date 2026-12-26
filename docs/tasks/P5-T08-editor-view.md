---
id: P5-T08
title: "Editor view"
plan: plan-5-editor
status: todo
depends_on: [P5-T02]
test_commit: null
feat_commit: null
---

# P5-T08: Editor view

Lane E, first. The lazy `EditorView` shows a text file in the editor library with the viewer's
syntax colours and change overlay, saves it through the core with its line ends, handles a change
on disk with or without unsaved text, and reports its unsaved state to the registry. Language
features come in P5-T09.

## Files

- Modify: `app/ui/src/editor/{EditorView.tsx,library.ts}` (the placeholders),
  `app/ui/src/viewer/code/CodeView.tsx` (the diff note)
- Create: `app/ui/src/editor/{setup.ts,theme.ts,keys.ts,tokens.ts,overlay.ts,marks.ts,indent.ts,
  comments.ts,lineEnds.ts,StatusStrip.tsx,ConflictBar.tsx,CompareDialog.tsx,editor.css}`
- Tests: `app/ui/tests/editor/**`, with `../../src/editor/editorApi` and
  `../../src/viewer/viewerApi` mocked, `../../src/viewer/tokens/tokenize` mocked except where a
  test says, the library real in the test DOM as P5-S1's ruling E1 allows (with the helper it
  names, if any)
- Changelog: `changelog.d/editor.added.md` ("Text files open for editing with the viewer's colours,
  their changes against the last commit, find and replace, and safe saves.")

## Behaviour

- **Load.** On mount and on each `reloadKey` without unsaved changes: `editorOpen(file.id)`. The
  text becomes the document; `base` and `lineEnds` are kept. `writable: false` makes the editor
  read-only (`EditorState.readOnly` and `EditorView.editable` off) with `readOnly` as one alert
  line above the text. An error answer shows as one alert line with "Reload".
- **Setup** (`setup.ts`): line numbers, the active line, `drawSelection` with multiple selections
  and rectangular selection (Alt-drag), history, bracket closing and matching, the search panel
  with replace, the visible marks below, the indentation unit from `guessIndent`, tab size 4, the
  wrap setting shared with the viewer (`peroun.viewer.wrap`, Alt+Z by `event.code` `KeyZ`), and a
  `contentAttributes` label "<name> editor". Line, column and selection reach the status strip.
- **Keys** (`keys.ts`): the library's default, history and search key maps without every binding
  P5-S1's E4 table gives to the app (at least `Mod-l`, `Mod-i`, `Mod-Alt-g`, and `Mod-g` off
  macOS), plus `Mod-s` save, `Mod-/` comment toggle, `Ctrl-g` go to line (the library's own
  go-to-line panel), `F3`/`Shift-F3` find next and previous, and `Escape` closing the panel. A key
  the app owns is never handled by the editor, so it reaches the app's handler.
- **Tokens** (`tokens.ts`): a view plugin that, 200 ms after the last change (and once at load),
  sends the whole text to `tokenize(text, language)` (Plan 4) with `languageFor(file.language,
  firstLine)`; an answer for an older text is mapped through the changes since (each token run a
  range, mapped with the change set), so colours stay where their text went; an answer for the
  current text replaces them. Runs become mark decorations with `class="tok tok-<type>"` (the
  viewer's `tokens.css` colours). Files over 2,000,000 B or 50,000 lines, and lines over 10,000
  characters, are not sent (the viewer's constants) and the status strip notes "Highlighting is
  off for large files".
- **Visible marks** (`marks.ts`): the library's special-character highlighting with
  `VISIBLE_CHARS` (U+0000–U+0008, U+000B–U+001F, U+007F–U+009F, U+200B–U+200F, U+202A–U+202E,
  U+2060, U+2066–U+2069, U+FEFF) rendered as a widget whose text is `<U+XXXX>` (upper-case hex,
  as the viewer's `visibleText` writes it) with that code point as its title. The text keeps the
  characters.
- **Overlay** (`overlay.ts`): with `file.repo` set, `gitFileDiffFull(repo.cwd, repo.path)` after
  each load and save, `buildModel` (Plan 4) on the saved text, then line decorations
  (`cm-line-added`, `cm-line-changed`), gutter markers (Plan 4's bar shapes: added, changed, the
  removed triangle), the changed lines' word marks, and the removed rows as block widgets placed
  before the line that follows them (not part of the text; `contenteditable=false`), with the
  hidden texts "added", "changed", "removed". "Hide removed lines" folds the widgets into the
  triangle. A line touched by an unsaved change loses its git mark and gets the hatched
  `not-saved` gutter marker; the marks of untouched lines map through edits. Plan 4's reasons
  ("Not in a repository", too large, binary, ignored) show in the summary line, as the viewer
  shows them. "Show diff" calls `onMode("diff")`; the code viewer's diff mode then adds the note
  "The diff shows the saved file" while `isDirty(file.path)` (a small change to
  `viewer/code/CodeView.tsx`, which this lane owns in Plan 5).
- **Unsaved state.** Any change to the text marks the editor dirty: `setDirty(file.path, true)`,
  and `registerEditor(file.path, { save, discard })` from mount to unmount; a save that answers
  `saved`, a reload and `discard` clear it. The document compares against the last saved text, so
  undoing back to it clears the mark too.
- **Save.** ⌘S (Ctrl+S) or the registry's `save()`: with `lineEnds` `mixed` and no choice yet, a
  one-time question "This file mixes line ends. Save with LF or CRLF?" (LF, CRLF, Cancel) first;
  then `editorSave(file.id, text, base.hash, ends)` where `ends` is the choice, else `crlf` for
  `crlf` files and `lf` otherwise. `saved` → the new base, not dirty, the overlay again, and
  "Saved" for 2 s in the status strip; `conflict` → the conflict bar; an error → one alert line
  with the core's text. `save()` answers whether the file was saved. The text in the editor is
  never changed by a save.
- **A change on disk** (`reloadKey` grows): not dirty → `editorOpen` again; the cursor's line and
  column, the selection and the first shown line are kept where they still exist; undo history is
  cleared; "Reloaded: the file changed on disk" shows for 5 s. Dirty → nothing is reloaded and the
  conflict bar shows.
- **Conflict bar** (`ConflictBar.tsx`, an alert): "The file changed on disk" with "Show changes"
  (`editorCompare(file.id, text, ends)` in `CompareDialog`, the hunks in Plan 4's `HunkView`
  style), "Reload" (asks "Drop your unsaved changes?" then loads), and "Keep mine" (asks "Replace
  the file on disk with your text?" then saves with the hash of the `conflict` answer's `disk`, or,
  when it was `null` or came from the stamp, of a fresh `editorOpen`). A conflict whose `disk` is
  `null` (the file is gone) shows "The file was moved or deleted" with "Copy text" (the whole text
  to the clipboard) and "Close" (asks when dirty, then `onMode("file")` closes the editor view).
- **Line ends** (`lineEnds.ts`): the status strip's line-end item opens a two-item menu ("LF",
  "CRLF"); a choice changes the ends the next save writes and marks the editor dirty.
- **Status strip** (`StatusStrip.tsx`, a status region): "Ln 12, Col 4" ("(3 selected)" with a
  selection; columns in characters, tabs counted as one), the line ends, the encoding name
  ("UTF-8", "UTF-8 with BOM", "UTF-16 LE", "UTF-16 BE"), the language name (`languageName`), notes
  ("Highlighting is off for large files"), "The agent is working in this folder" while
  `agentBusy`, and a slot for P5-T09's server item.
- **Toolbar.** "Done" (`onMode("file")` when not dirty; when dirty asks "Save changes to
  <name>?" Save, Don't Save, Cancel), "Find" (⌘F, Ctrl+F), "Go to line" (Ctrl+G), "Wrap lines"
  (Alt+Z), the overlay's "Hide removed lines", "Previous change" and "Next change" (Shift+F7, F7,
  over the overlay's blocks), "Show diff".
- **Comments** (`comments.ts`): `COMMENT_MARKS` gives each of the 28 grammars its line and block
  marks (`//` and `/* */` for the C family, `#` for Python, shell, YAML, TOML, Ruby, PowerShell
  (`<# #>` block), Dockerfile and INI (`;` too), `--` for SQL, `<!-- -->` only for markup and
  Markdown, none for JSON and diff), exposed as the library's language data so `Mod-/` toggles
  them.
- **Indentation** (`indent.ts`): `guessIndent(text)` looks at the first 1,000 lines that start with
  white space: mostly tabs → `"\t"`; else the most common step between successive indented lines
  among 2, 4 and 8 → that many spaces; nothing to go on → 4 spaces.
- **Line and column.** `line` and `column` (on mount and when they change) put the cursor there,
  scrolled to the middle, and mark the line as the viewer's `line-target` does.
- **Theme** (`theme.ts`): the library's theme from the `--editor-*` and `--syntax-*` tokens; no
  animation under reduced motion.

## Interfaces

```ts
// editor/EditorView.tsx
export default function EditorView(props: EditorProps): JSX.Element;   // P5-T02's EditorProps
// editor/keys.ts
export const APP_KEYS: readonly string[];      // the library's key names the editor gives up
export function editorKeymap(platform: "mac" | "other", save: () => void): KeyBinding[];
// editor/marks.ts
export const VISIBLE_CHARS: RegExp;
export function markText(codePoint: number): string;     // "<U+202E>"
// editor/indent.ts
export function guessIndent(text: string): string;       // "\t", "  ", "    " or "        "
// editor/comments.ts
export const COMMENT_MARKS: Record<string, { line?: string; block?: { open: string; close: string } }>;
// editor/lineEnds.ts
export function endsToWrite(read: LineEnds, chosen: "lf" | "crlf" | null): "lf" | "crlf" | null;
  // null: ask first (mixed with no choice)
// editor/overlay.ts
export type LineMarkKind = "added" | "changed" | "notSaved" | null;
export function lineMarks(model: ChangeModel, touched: ReadonlySet<number>, lineCount: number)
  : LineMarkKind[];                              // touched: 0-based lines edited since the save
// editor/tokens.ts
export const TOKENS_DELAY_MS = 200;
```

Tests may import these modules directly; they render `EditorView` with a `ViewerFile` built in the
test.

## Tests

UI, `app/ui/tests/editor/`:

- `opens_the_text_with_its_base`: `editorOpen` answering `"a\nb\n"` → the editor holds that text;
  the status strip shows "Ln 1, Col 1", "LF", "UTF-8" and the language name.
- `edits_mark_the_file_unsaved`: typing calls `setDirty(path, true)` once; undoing back clears it.
- `save_sends_text_base_and_line_ends`: Mod-s → `editorSave(id, text, base.hash, "lf")`; a CRLF
  file → `"crlf"`; the text in the editor is unchanged.
- `saved_answer_updates_the_base`: after `saved`, the next save sends the new hash, the file is not
  dirty, "Saved" shows, and `gitFileDiffFull` is asked again.
- `conflict_shows_the_bar`: a `conflict` answer → the bar's alert with its three buttons; nothing
  else changes.
- `keep_mine_saves_with_the_disk_hash`: after confirming, the save sends the conflict's
  `disk.hash`.
- `reload_drops_changes_after_asking`: Reload → the question; confirming loads the disk text and
  clears the mark; cancelling keeps the text.
- `show_changes_opens_the_compare_dialog`: `editorCompare` is called with the text and ends, and
  its hunks show with `-` and `+` rows.
- `clean_editor_reloads_and_keeps_the_cursor`: not dirty, a new `reloadKey` with a changed text →
  the new text, the cursor on the same line and column, "Reloaded: the file changed on disk".
- `dirty_editor_does_not_reload`: dirty, a new `reloadKey` → `editorOpen` not called, the bar
  shows.
- `gone_file_offers_copy_and_close`: `conflict` with `disk: null` → "The file was moved or
  deleted", "Copy text" writes the text to the clipboard.
- `mixed_line_ends_ask_once`: `lineEnds: "mixed"` → the first save asks; choosing CRLF saves with
  `"crlf"`; the next save does not ask. `endsToWrite` answers `null` only for mixed without a
  choice.
- `line_end_switch`: choosing LF on a CRLF file marks it dirty and the next save sends `"lf"`.
- `read_only_states_say_why`: `writable: false` with a `readOnly` line → the line as an alert,
  typing changes nothing, Mod-s calls nothing.
- `tokens_become_decorations`: `tokenize` answering a keyword run → a `span.tok.tok-keyword` with
  the text.
- `tokens_map_through_edits_until_the_answer`: with `tokenize` pending after an insert before a
  keyword, the keyword's span still covers the keyword; the pending answer for the older text maps
  to the same place; `tokenize` is called after `TOKENS_DELAY_MS`.
- `large_files_stay_plain`: 50,001 lines → `tokenize` not called and the note shows.
- `bidi_marks_are_visible`: U+202E and U+200B show as `<U+202E>` and `<U+200B>` widgets; the
  document still holds the characters; `markText(0x202e)` is `<U+202E>`.
- `markup_is_text`: `<script>alert(1)</script>` and an ANSI escape render as text; no `script`
  element exists.
- `overlay_marks_lines_from_the_full_diff`: a mocked full diff with an added, a changed and a
  removed run → line classes, the three gutter shapes, a removed-row widget before the next line
  with the hidden "removed" text, not part of the document text.
- `edited_lines_get_the_not_saved_mark`: `lineMarks` gives `notSaved` for touched lines and the git
  kind for the rest; typing on an added line shows the hatched marker there.
- `hide_removed_lines_folds_the_widgets`.
- `app_keys_win`: `APP_KEYS` holds `Mod-l` and `Mod-i`; Mod-l dispatched in the editor is not
  handled (its event is not prevented) and the selection is unchanged.
- `go_to_line_with_ctrl_g`: Ctrl+G opens the go-to-line panel on every platform.
- `find_and_replace_panel`: Mod-f opens the search panel with a replace field; replacing all
  `alpha` with `beta` changes the text and marks it dirty.
- `comment_toggle_uses_the_language_marks`: Mod-/ on a Python line adds `#` and a space; on
  TypeScript `//` and a space.
- `indentation_is_guessed`: `guessIndent` on 2-space, 4-space, tab and empty texts.
- `link_line_and_column`: `line: 12, column: 5` → the cursor at line 12, character 5, and the line
  marked.
- `agent_busy_line`: `agentBusy: true` → "The agent is working in this folder".
- `done_returns_to_the_viewer`: not dirty → `onMode("file")`; dirty → the question first.
- `diff_note_for_unsaved_files`: the code viewer in diff mode with `isDirty(path)` shows "The diff
  shows the saved file".
- `editor_is_lazy`: `kinds.ts`'s `EDITOR` imports `../editor/EditorView` dynamically and no
  initial module imports `editor/library.ts` or `@codemirror/*`.

## Steps

- [ ] Write the tests above in a sparse worktree; run `npm run --workspace app/ui test:run --
  tests/editor`; they fail. Commit `test(P5-T08): …`.
- [ ] Setup, keys, theme, tokens, marks, overlay, indentation, comments; the bars, the dialog and
  the status strip; the diff note.
- [ ] The tests pass; `cargo xtask check` passes; `EditorView` within 16 KiB and `editorLibrary`
  within 118 KiB (record both).
- [ ] `feat(P5-T08): …`.
