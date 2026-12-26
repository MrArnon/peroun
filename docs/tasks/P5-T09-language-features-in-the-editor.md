---
id: P5-T09
title: "Language features in the editor"
plan: plan-5-editor
status: done
depends_on: [P5-T08]
test_commit: ced9057a37ffda84f662d7a2ea17b90c3c829165
feat_commit: 787a110a426e7862182ed01966cd69593b8bb61b
---

# P5-T09: Language features in the editor

Lane E, second. The editor opens its file with a language server through the core, asks the owner
before a folder's first server starts, sends edits as UTF-16 ranges, shows diagnostics, hover,
go to definition and completion, and shows the server's state; Settings gains the language list.

## Files

- Modify: `app/ui/src/editor/EditorView.tsx` (the `lspOpen` call, the lazy load of the glue and the
  strip's slot), `app/ui/src/editor/lsp/{editorLanguage.ts,LanguageSettings.tsx}` (the placeholders)
- Create: `app/ui/src/editor/lsp/{useLanguage.ts,sync.ts,diagnostics.ts,hover.ts,definition.ts,
  completion.ts,snippets.ts,ConsentBar.tsx,ServerItem.tsx,lsp.css}`
- Tests: `app/ui/tests/editor-lsp/**`, with `../../src/editor/editorApi` mocked and
  `@tauri-apps/api/event`'s `listen` mocked so tests send `lsp://diagnostics` and `lsp://status`
- Changelog: `changelog.d/language-features.added.md` ("Diagnostics, hover, go to definition and
  completion from language servers you have installed, once you turn them on for a folder.")

## Behaviour

- **Opening.** When the editor is writable and visible for the first time: `lspOpen(file.id, 1,
  text)` (the core decides whether a server applies), from `EditorView` itself. Only an answer other
  than state `none` loads the glue, `import("./lsp/editorLanguage")` (the `editorLanguage` chunk, at
  most 7 KiB), so a file with no server loads none of it. The answer's `docId` and `status` are
  kept; state `none` hides every language feature and the strip's item; `consent` shows the bar;
  `notFound` shows the strip's item "No <name> language server" with the program list in its tooltip
  and a link to Settings → Language servers.
- **Consent bar** (`ConsentBar.tsx`, a status region): "Language features run `<program>` (its
  absolute path, `status.program`, as the code's tooltip) on this folder's code, and it may run the
  project's own tools. Turn them on for <folder name>?" with "Turn on" (`lspSetFolder(status.folder,
  true)`, then `lspOpen` again) and "Not now" (hidden for every editor of that folder until the
  window closes, kept in module state).
- **Sync** (`sync.ts`): each transaction's changes become `TextChange`s with UTF-16 ranges computed
  on the document before the change (the library's positions are UTF-16 offsets; lines and
  characters from its `Text`), listed from the last position to the first, so each applies to the
  result of the ones before it, as the protocol and the core read a change list (a change of several
  cursors is relative to the state before all of them), collected and sent at most every 100 ms with
  a version one higher than the last; `resync: true` sends the whole text once (`range: null`) with
  the next version. A save sends `lspSave`; closing the editor or leaving edit mode `lspClose`.
- **Diagnostics** (`diagnostics.ts`): `lsp://diagnostics` events for this `docId` whose version is
  `null` or the last version sent to the core become the library's diagnostics (`setDiagnostics`;
  messages as text, never markup) with a gutter marker per line by the worst severity (error ✕,
  warning ▲, information ●, hint ○, with the `--diag-*` colours), and the strip's "2 errors, 1
  warning" item; F8 and Shift+F8 (and a click on the item) move to the next and previous diagnostic
  and open its tooltip. An older version's event is dropped. Diagnostics map through edits until the
  next event.
- **Hover** (`hover.ts`): the library's hover tooltip after 600 ms of rest on a word, and at the
  cursor with ⌘I (Ctrl+I); `lspHover(docId, position)`; the Markdown renders with Plan 4's
  `MarkdownBody` inside the tooltip (text nodes; links inert with their address as a tooltip;
  code fences through `CodeBlock`); a `null` answer shows nothing. An answer that arrives after the
  pointer moved on is dropped.
- **Go to definition** (`definition.ts`): F12, or ⌘-click (Ctrl-click elsewhere) on a word;
  `lspDefinition`; one target in this file moves the cursor there (start of its range); one in
  another file calls `openFile(path, { line, column, edit: true })` (1-based line and column, from
  the range's start); several show a small list (file name, line, the relative path as the
  tooltip), Enter or a click opens one; none says "No definition found" in the strip for 3 s.
- **Completion** (`completion.ts`): the library's completion with one source: after an identifier
  character or one of the server's trigger characters, or Ctrl+Space; `lspComplete(docId,
  position, trigger)`; items with their label, kind (the library's icon names for the
  protocol's kinds), detail, and documentation as text in the info panel (fetched with
  `lspResolve` when the item has none, when selected); `sortText` and `filterText` used when
  given; `range` replaces that range, else the word before the cursor; a newer request makes an
  older answer drop; `incomplete` asks again as the owner types. Enter and Tab accept, Escape
  closes. The completion is set up with `defaultKeymap: false` and the library's completion key
  map without its macOS `Alt-i` and `` Alt-` `` (dead keys for the circumflex and the grave accent;
  P5-S1's E4), so on macOS it opens as one types and with Ctrl+Space.
- **Snippets** (`snippets.ts`): `toTemplate(snippet)` turns the protocol's snippet syntax (`$1`,
  `${1:text}`, `${1|a,b|}` (the first choice), `$0`, `\$`, `\}`, `\\`, and variables `$NAME` and
  `${NAME:default}` as their default or empty) into the library's template with fields, the first
  field selected; text over 8,000 characters or a malformed snippet inserts as plain text with
  the markers removed.
- **Server item** (`ServerItem.tsx`): in the status strip, from the `lspOpen` answer and
  `lsp://status` events for its group and root: "Starting <name>", "Indexing 40%", "<name>",
  "Off for this folder" (with "Turn on"), "No <name> language server", "<name> stopped" (with
  "Restart", `lspRestart`, and the reason as its tooltip); its menu holds "Show output"
  (`lspOutput` in a dialog, as preformatted text) and "Restart".
- **Language settings** (`LanguageSettings.tsx`, lazy inside Settings): a section "Language
  servers" with one row per `lspLanguages()` entry: the name, the program found (its path) or
  "Not found" with the hint as a command in code style, "Choose program…" (`lspPickProgram`) and,
  when one is chosen, "Use the default" (`lspClearProgram`); then "Folders with language features"
  from `lspFolders()`, each with "Turn off" (`lspSetFolder(folder, false)`).

**Accessibility:** the consent bar and the server item are status regions; diagnostics carry
their severity as text in the tooltip and in the strip, and as a shape in the gutter; the
definition list is a listbox; completion follows the library's listbox pattern.

**Budget:** `editorLanguage` (everything under `editor/lsp/` but the settings) at most 7 KiB;
`EditorView` keeps its 16 KiB for P5-T08's code and the `lspOpen` call; `LanguageSettings` at most
3 KiB.

## Interfaces

```ts
// editor/lsp/sync.ts
export function toChanges(changes: ChangeSet, before: Text): TextChange[];  // UTF-16 ranges
export const SYNC_EVERY_MS = 100;
// editor/lsp/snippets.ts
export function toTemplate(snippet: string): { template: string; plain: string };
  // template: the library's snippet syntax; plain: the text without markers
// editor/lsp/completion.ts
export function kindName(kind: string | null): string;    // the library's completion type name
// editor/lsp/hover.ts and definition.ts: what the pointer and the keys call, so tests need no layout
export function hoverAt(view: EditorView, pos: number): Promise<Tooltip | null>;
export function goToDefinition(view: EditorView, pos: number): Promise<void>;
// editor/lsp/useLanguage.ts
export function useLanguage(view: EditorView | null, props: EditorProps, text: () => string)
  : { status: ServerStatus | null; docId: string | null };
```

`ChangeSet`, `Text`, `EditorView` and `Tooltip` are the library's types, from `editor/library.ts`.

As built, `useLanguage` takes one `LanguageProps` object (`view`, the `LspDoc` that
`EditorView`'s `lspOpen` answered, the text it was opened with, the file, `openFile`, the
status slot, `install`, `reopen` and the save handle) and also returns the problem counts, the
note and the definition targets.

The tests use `tests/helpers/editor.ts` (P5-S1's ruling 6): hover and go to definition through
`hoverAt` and `goToDefinition` with a document position (the test DOM has no layout, so a pointer
never reaches the library's hover source), keys through `key()`.

## Tests

UI, `app/ui/tests/editor-lsp/`:

- `opens_a_document_once`: a writable editor calls `lspOpen(id, 1, text)` once; a read-only one
  never; state `none` shows no server item.
- `consent_bar_turns_the_folder_on`: state `consent` → the bar naming the program, its absolute
  path as the tooltip; "Turn on" calls
  `lspSetFolder(folder, true)` and `lspOpen` again.
- `not_now_lasts_the_window`: "Not now" hides the bar for a second editor in the same folder.
- `changes_are_sent_as_utf16_ranges`: typing `x` after `é😀` on line 0 sends `{ range: { start:
  { line: 0, character: 3 }, end: … }, text: "x" }` with version 2, within 100 ms;
  `toChanges` on a deletion across lines gives the old range.
- `multi_cursor_changes_apply_in_sequence`: two cursors typing `x` at characters 2 and 6 of
  `abcdefgh` give changes listed last first; applying them in order (the P5-T06
  `Document::apply` rule, re-implemented in the test) to `abcdefgh` gives the editor's text
  `abxcdefxgh`.
- `no_server_loads_no_glue`: an `lspOpen` answer with state `none` never imports
  `./lsp/editorLanguage`.
- `resync_sends_the_whole_text`: an answer `resync: true` makes the next send `range: null` with
  the whole text.
- `diagnostics_show_marks_and_messages_as_text`: an event with an error and a warning → two
  diagnostics, gutter markers ✕ and ▲, "1 error, 1 warning", and a message holding `<b>x</b>`
  shown as text.
- `stale_diagnostics_are_dropped`: an event with an older version changes nothing.
- `problems_step_with_f8`: F8 moves the cursor to the next diagnostic, Shift+F8 back.
- `hover_renders_markdown_as_text`: a hover answer `**bold** <img src=x>` renders `bold` in
  `strong` and the tag as text; no `img` element exists.
- `definition_moves_in_the_file`: a target in the same path moves the cursor to its start.
- `definition_opens_other_files_at_the_line`: a target in another path calls `openFile(path,
  { line: 8, column: 3, edit: true })` for a range starting at line 7, character 2.
- `several_targets_show_a_list`; `no_definition_says_so`.
- `completion_lists_and_accepts`: `lspComplete` items show with labels and details; Enter inserts
  the selected item's `insert` over its `range`.
- `documentation_is_resolved_and_shown_as_text`: selecting an item without documentation calls
  `lspResolve(docId, index)` and shows the answer as text.
- `snippets_select_the_first_placeholder`: `toTemplate("f(${1:a}, $2)$0")` gives a template whose
  first field is `a`; inserting it selects `a`; a malformed `${1:` inserts `f(` plain.
- `older_completion_answers_are_dropped`: a slow first answer after a second request is ignored.
- `server_item_follows_status`: status events `starting`, `indexing` 40, `ready`, `stopped` show
  the four texts; "Restart" calls `lspRestart`; "Show output" shows `lspOutput`'s text as text.
- `closing_the_editor_closes_the_document`: unmount or `onMode("file")` calls `lspClose(docId)`.
- `language_settings_list_programs_and_folders`: two languages (one found, one not with its hint
  in code style) and one folder; "Choose program…" calls `lspPickProgram(group)`; "Turn off" calls
  `lspSetFolder(folder, false)`.
- `language_settings_is_lazy`: `LanguageSettingsSlot` imports `./LanguageSettings` dynamically.

## Steps

- [ ] Write the tests above in a sparse worktree; run `npm run --workspace app/ui test:run --
  tests/editor-lsp`; they fail. Commit `test(P5-T09): …`.
- [ ] Sync, diagnostics, hover, definition, completion, snippets, the bar, the item, the settings.
- [ ] The tests pass; `cargo xtask check` passes; `EditorView` within 16 KiB and `editorLanguage`
  within 7 KiB.
- [ ] `feat(P5-T09): …`.
