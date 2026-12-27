# Viewers follow-up (Plan 4b)

Status: decided on 2026-12-27 by the coordinator under the owner's delegation ("choose the
recommended option every time"). Every call is listed as decision — why — cost if wrong in
[Decisions](#decisions); the owner reviews them later. The probe P4-S2 may amend passages; its
rulings go under [Amendments from P4-S2](#amendments-from-p4-s2), and the final review's under
[Amendments from the final review](#amendments-from-the-final-review).

Parent: [Viewers (Plan 4)](2026-12-26-viewers.md). Everything that spec decided holds unless a
passage here changes it by name.

## Intent

Plan 4 gave every file the agent writes or reads a read-only viewer tab. Its spec's
[Plan 4b](2026-12-26-viewers.md#plan-4b) section lists what it left, and the owner asked to finish
all of it. Plan 4b turns the code viewer into a review surface (comments on lines sent to a
session, each change accepted or rejected), lets tables be filtered and queried, reads the table
formats Plan 4 refused in a reader process of their own whose memory the system caps, and fills
the documents' gaps: HTML with the files beside it, slides drawn with their layout, notebook
widgets and coloured tracebacks, PDF outlines and character maps, a system preview on Windows and
Linux, and opening a file by dropping it on a pane.

Every new view is a lazy chunk with a budget; the first paint grows by at most 512 B.

## Goals

1. **Review in the code viewer.** On any line or range of lines, in the file view, the inline
   diff or the side-by-side diff, a comment can be written; the tab collects them, and "Send to
   session" puts them, with the lines they name, into the message box of an open session working
   in that folder, for the owner to send. Each change (hunk) against the last commit can be
   accepted (marked reviewed) or rejected (its lines go back to the last commit's, written through
   the editor's write rule), with an undo.
2. **Filters and SQL on tables.** Every table can be filtered by column conditions and by a text
   that any cell holds, with sorting and find working inside the filtered rows. Where the owner
   has a query tool installed (`duckdb`), a table file can be queried with SQL, the tool running
   locked down: it loads only that file, then reads and writes nothing else.
3. **Hostile formats in a reader process.** `.parquet`, legacy `.xls`, `.xlsb` and `.ods` open as
   tables, read by `peroun-reader`, a small program of Peroun's that the app starts per file, whose
   memory is capped by a counting allocator on every system and by the system on Linux and
   Windows; if it runs out or crashes, the view says so and the app goes on. `.xls`, `.xlsb` and
   `.ods` are pre-scanned by Peroun's own record readers first.
4. **HTML with its files.** An HTML file shows with the stylesheets, images and fonts beside it
   inside its root, inlined into the sandboxed frame; scripts still never run and nothing outside
   the root loads.
5. **Slides with their layout.** A deck shows each slide drawn to scale from its shapes, text,
   pictures, tables and background, on every system, with the outline one switch away.
6. **Notebook widgets and colour.** Widget outputs show their saved state as still controls;
   tracebacks and stream output keep their terminal colours.
7. **PDF outline and character maps.** A PDF with an outline gets a side panel to move through it;
   PDFs that need the standard character maps render their text, the maps served from inside the
   app.
8. **System previews on Windows and Linux.** On Windows a file of kind `other` can show a still
   preview the system draws; on Linux, where the desktop has a file previewer, the header's
   "Quick preview" opens it, as on macOS.
9. **Drop to open.** Files dropped on a pane, outside a message box, open in viewer tabs there.
10. **Light.** Initial JavaScript stays within the gate (170 KiB gzip -9, 174,080 B) and within the
    plan cap; every new view and library is a lazy chunk with a budget.

## Non-goals

- Editing tables, or writing query results back to a file. Results can be copied.
- Staging, unstaging or discarding whole files (Plan 5b). Accept marks a change reviewed; it does
  not stage it. Reject reverts one change; discarding a file is Plan 5b's.
- Comments kept across a restart, threads, or comments sent to a session without the owner
  pressing Send.
- Language features while reading a file in the viewer (Plan 5b).
- Charts, joins across files, or a SQL editor with completion.
- Slide animations, transitions, video and audio; notebook outputs that need a script.
- An interactive preview pane on Windows (scrolling a document as the system's handler shows it);
  see [Not in this plan](#not-in-this-plan).

## Not in this plan

Each item of the Plan 4b list is in, cut where it is very large. What is cut, and why:

| Item | Left out | Reason | Brought back when |
| --- | --- | --- | --- |
| Notebook widgets | Live widgets, and outputs that are scripts (`application/javascript`, widget views without saved state) | No document script runs anywhere (Plan 4 anti-goal); live widgets need their script and a kernel | A script sandbox without network or access to Peroun that the owner approves; never by default |
| Slide rendering | Charts, diagrams without a drawn fallback, gradients past their first colour, pattern fills, effects (shadows, glow), 3D, text transforms, embedded media, equations without a fallback picture | Each is a renderer of its own; the cut keeps what most decks show (boxes, text, pictures, tables, backgrounds) | The owner names a deck that needs one; each is one more shape kind in the layout model |
| PDF character maps | The standard fonts that the PDF library ships beside its maps | Some of them are under the SIL Open Font License, which the allowlist does not hold; system fonts stand in, as today | The allowlist gains that licence, or an allowlisted font set covers the fourteen standard fonts |
| Preview on Windows | An interactive preview pane hosting the system's preview handlers inside Peroun's window | It needs native child windows over the webview and COM hosting with unsafe code across the app; a still image from the system gives the value for most files | The owner asks for scrolling previews on Windows after using the still preview |
| Preview on Linux | A preview inside the pane | Linux has no system preview service that draws into another program's window | A desktop offers one on the session bus |
| SQL on tables | `.xlsx`, `.xls` and `.ods` when the query tool has no reader for them installed | Its spreadsheet reader is an extension it would download, and Peroun never lets it reach the network | The owner installs the extension; Peroun then loads it from disk (`LOAD`, never `INSTALL`) |

These rows go to [P4-T38](../tasks/P4-T38-viewers-second-follow-up.md) (Plan 4c, planned), with
the conditions above.

## Anti-goals

- Peroun or a program it starts opening a network connection. The reader process has no network
  code; the query tool runs with extension downloads off and every file access off after it has
  loaded the one file.
- A document's script running: HTML, SVG, PDF, notebook and slide content stays inert; widgets are
  drawn from saved state by Peroun's own code.
- A table file crashing the app: every format whose reader cannot be bounded in process is read in
  the reader process.
- Writing a file the owner did not ask to write: only Reject (and its undo) writes, through the
  editor's write rule, after the core checks the change is still the one shown.
- Sending anything to an agent on its own: comments land in a message box; the owner sends.
- A heavier first paint.

## Approaches considered

### Hostile formats: a reader process (chosen), a pre-scan in the app, or the default app

A pre-scan in the app can only follow the reader library's allocations approximately; the Plan 4
final review found small files that abort the app past every pre-scan Peroun could write. In a
child process the worst a file can do is end that child, so the library can be used as it is,
with the pre-scan kept as a first check that turns most bombs into a fixed line instead of a
stopped reader. The default app stays one click away.

### The reader: a program of its own (chosen), or the app's binary started again in a reader mode

Starting the app's own binary with a hidden argument needs no packaging change, but puts a
counting allocator in the app itself, and a test of it would run the built app binary, which the
owner's window rule forbids. A separate program keeps the app's allocator untouched, can be built
and tested on its own, and ships beside the app as the bundler's external binary.

### Memory bound: a counting allocator everywhere plus the system's limit (chosen), or the system's limit only

Linux enforces an address-space limit and Windows a job memory limit, but macOS enforces neither
for a process's heap. A counting allocator (`cap`, MIT OR Apache-2.0) in the reader fails any
allocation past its cap on every system; the system limits catch what it cannot see (stacks,
mapped files). The reader ends on a failed allocation, which is its contract.

### SQL: an installed query tool (chosen), an embedded database, or SQL written in Rust

An embedded analytical database is tens of megabytes and a long native build (Plan 4 measured
it). A SQL engine in Rust would be a new large dependency for a feature some owners never use.
The query tool the owner installed is run the way git is: found on the login shell's PATH (or
picked in the core's own dialog), started as an argument list, given one file and then locked.

### Filters: in the core (chosen), or in the webview

The core already holds the row index, the sort keys and find; filtering there keeps pages small
over IPC and works on files of millions of rows. The webview only holds the conditions.

### Reject: the core rebuilds the text and saves it through the editor's rule (chosen), `git apply -R`, or the webview

`git apply -R` of one hunk writes the working file outside Peroun's write rule, and with a
config file outside Plan 8's checks. The webview could rebuild the text, but then the core would
write what the page sent. The core re-reads the file, asks git for the same whole-file diff,
finds the hunk by its fingerprint, rebuilds the text and saves it with
`editor_save_routed`, so the editor's rule, Plan 8's config rule, the hash check and the file's
encoding and line ends all apply.

### Comments: into the session's message box (chosen), sent at once, or a review file

Sending at once would make Peroun speak to the agent for the owner. A review file in the
repository would be a write the owner did not ask for. The message box holds the text until the
owner sends, edits or clears it, as a forked session's draft does today.

### HTML files: inlined in the webview from an inert parse (chosen), rewritten in the core, or served by URL

The webview's own parser, used without a document to run in (`DOMParser`), reads the file
without loading or running anything; the view collects relative references, reads each through
`viewer_open_relative` and `viewer_bytes`, and writes them back as `data:` URLs and inline
styles, so the frame's CSP stays as Plan 4 set it. An HTML parser in the core would be a new
dependency; a URL scheme would be a second access path to secure.

### Slides: drawn by Peroun from a layout model the core reads (chosen), or a library

Plan 4 measured the allowlisted renderers: none is light, maintained and free of HTML strings.
The core already reads the deck's parts within bounds; it adds positions, sizes, colours, text
styles and picture references, and a small view draws boxes with text nodes.

### Character maps: through IPC from the app's own files (chosen), a map URL, or map modules

The library fetches maps by URL from its worker or from the page; the page's CSP allows no fetch
but IPC, and a URL fetch from the worker would be the first request the app makes to its own
files outside the module graph. A map reader the page gives the library asks the core, which
answers the bytes from the frontend files the app already embeds, by a name from a fixed list.

### Windows preview: a still image from the system in the reader process (chosen), or a hosted preview handler

The shell's image factory draws a still for any file a handler is installed for (the first page
of a document, a frame of a video). Asking it from the reader process keeps a third-party handler
that crashes out of the app. Hosting an interactive preview handler needs a native child window
and COM with unsafe code in the app (see [Not in this plan](#not-in-this-plan)).

### Drop to open: the core's drop log (chosen), or paths from the webview

The attachments already record each native drop's paths in the core for 60 s and let the page
claim only those; a viewer drop claims from the same log, so a page cannot name a path that was
not dropped.

## Design

### Architecture

```text
Webview                                     Rust core                         Children
CodeView: comments, Accept/Reject  ──────► viewer_hunk_revert, editor_save  git (as Plan 4)
  Review bar → Send to session (draft)       peroun-git hunks.rs → editor_save_routed
TableView: filter row, SQL bar  ──────────► table_filter · table_query ───► query tool (`duckdb`)
                                            viewer/tables.rs: in process or isolated
                                              ReaderPool ─────────────────► peroun-reader
                                                                             (cap allocator,
                                                                              rlimit / job)
HtmlView: inert parse, inline files ──────► viewer_open_relative, viewer_bytes, viewer_text
PptxView ⇄ SlideView (lazy)  ─────────────► slides_layout · slides_media  (peroun-docs layout)
NotebookView: widgets, ANSI spans ────────► notebook_read                  (peroun-docs)
PdfView: outline panel, map reader ───────► viewer_pdf_cmap                (embedded assets)
Other view: system preview  ──────────────► viewer_system_preview ──────► peroun-reader (Windows)
Header: Quick preview (Linux) ────────────► viewer_quick_look ──────────► `gdbus` (Linux)
Pane drop target  ────────────────────────► viewer_open_dropped (DropLog claim)
```

### 1. Review in the code viewer

#### Behaviour

- **Comments.** In the file view and both diffs, a "Comment" button appears on the hovered or
  focused line's gutter, and on a selection of whole lines (Shift+click or Shift+arrows in the
  gutter extend the range); C on a focused line does the same. A comment box opens under the last
  line of the range: text, "Add" (⌘Enter, Ctrl+Enter) and "Cancel" (Escape). A comment on removed
  lines (the red rows, or the old side of the side-by-side diff) names the old line numbers. Added
  comments show as cards under their lines, with "Edit" and "Delete"; the gutter marks commented
  lines with a speech shape.
- **The review bar.** With one comment or more, a bar under the toolbar says "3 comments" with
  "Send to session ▾", "Copy" and "Clear". The menu lists the open sessions whose working folder
  holds the file (the tab's own session first, then the most recently used), each by its title and
  agent; with none, it says "No open session works in this folder" and offers Copy. Choosing one
  appends the review text to that session's message box (after a blank line if it holds text),
  focuses its chat tab and its message box, and clears the comments; nothing is sent. "Copy" puts
  the same text on the clipboard.
- **The review text.** In the session folder's terms:

  ```text
  Review of src/beta.ts:

  @src/beta.ts#12-14
  > const total = items.length;
  > return total;
  Rename total to count.

  @src/beta.ts#30 (removed lines, as in the last commit)
  > validate(input);
  Why did this go?
  ```

  The mention is written as the message box writes one (quoted when the path holds a space, `./`
  before a leading `~`, `@` or `-`); at most 10 quoted lines a comment, then `> …`; a line longer
  than 500 characters is cut with `…`.
- **When the file changes.** Comments keep their line numbers; one whose lines no longer hold the
  text they had shows "The lines changed" and is still sent, quoting the text it was written on.
- **Closing a tab with comments** asks in an in-app dialog: "Discard 3 comments?" with "Cancel"
  (first, focused) and "Discard".

#### Accept and reject

- **Where.** Each change (a git hunk with whole-file context, as Plan 4's overlay shows it) gets
  "Accept" and "Reject" at its first line's gutter in the file view, and in the header of the hunk
  in the inline diff and of the run in the side-by-side diff. F7 and Shift+F7 still step between
  changes; A and R act on the change at the caret.
- **Accept** marks the change reviewed: its tints fade, a check shows in the gutter, the summary
  line says "+12 −4 · 2 of 5 accepted", and "Undo accept" brings it back. Marks live in the
  window's memory, keyed by the repository, the file's path and the change's fingerprint (its old
  start line, and a hash of its removed and added lines), so a change the agent rewrites is no
  longer marked. "Accept all" marks every change of the file. Accept writes nothing and does not
  stage (Plan 5b stages).
- **Reject** puts the change's lines back as the last commit has them, in the working file: the
  core checks the file still has the hash the view read and the change still has its fingerprint,
  rebuilds the text and saves it through the editor's write rule. The view reloads; the summary
  line says "Change rejected" with "Undo" while the tab lives, which writes the text from before
  the reject back through `editor_save` when the file still has the hash the reject wrote.
- **When Reject is off**: while an agent turn runs in a session in that folder ("Wait for the
  agent's turn to end"), while the tab is in edit mode with unsaved text ("Save or discard your
  edits first"), and for a file the editor opens read-only (the editor's fixed line). A file under
  a configuration location saves through Plan 8's config rule, with its native confirmations.
- A hunk whose fingerprint no longer matches answers "The change moved; look again" and the view
  reloads; a changed hash answers "The file changed; look again".

**Security:** the core writes only through `editor_save_routed`, so a reject is an editor save:
known folders, no `.git`, no link out, the hash checked again, atomic replace, encoding and line
ends kept. The diff is Plan 4's `git_file_diff_full` with its rules. The review text holds only the
file's lines and the owner's words; it renders in the message box as text.

**Accessibility:** the comment box is a labelled form; comment cards are a list with their line
range as the name; the review bar is a toolbar; Accept and Reject are buttons named with the
change ("Accept change at lines 12 to 14"); accepted changes carry hidden text "accepted".

**Budget:** `CodeView` grows from 14 KiB to at most 18 KiB; the comments and review parts are the
lazy chunk `ReviewParts` (at most 6 KiB), loaded on the first Comment or Accept.

### 2. Filters

#### Behaviour

- **Filter row.** "Filter" (⌘⇧L, Ctrl+Shift+L) shows a row under the header: one field per
  column. Typing in a field filters that column by "contains" (case-insensitive) after 300 ms;
  the field's menu switches the condition: contains, does not contain, equals, does not equal,
  starts with, is empty, is not empty, and for number and date columns =, ≠, <, ≤, >, ≥ and
  between (two fields). Dates compare as `YYYY-MM-DD` values; a number condition on a cell that is
  not a number does not match.
- **Any cell.** A field above the grid, "Rows containing…", keeps rows where any cell contains the
  text.
- **Together.** Conditions on several columns all hold (AND); the status line says "1,234 of
  12,345 rows" with "Clear filters". Sorting orders the filtered rows; find searches them; the row
  numbers show each row's place in the file, so a filtered row 7 is row 7 of the file.
- **Large files.** A filter runs on a worker thread over the whole file; until it ends, the grid
  shows the rows found so far ("Filtering… 40,000 rows read"), and the filter can be changed or
  cleared at once (the running one stops). Filtering works up to 5,000,000 rows, as sorting does;
  past that "Too many rows to filter". A CSV still being counted filters as it is counted.
- Filters reset when the sheet changes or "First row is header" is switched; a reload keeps them.

**Security and bounds:** at most 16 conditions, each value at most 1,024 bytes; the filtered rows
are a list of row numbers (8 bytes each, so at most 40 MB at the row bound), held instead of the
sort order's when both apply. Every condition compares text Peroun already reads; nothing is
evaluated.

**Accessibility:** each filter field is labelled with its column; the menu is a WAI-ARIA menu
button; the count is in a status region.

### 3. SQL through the query tool

#### Behaviour

- **Finding the tool.** The core looks for `duckdb` on the login shell's PATH at start, as it finds
  git, and checks `duckdb --version` against the version the probe sets (P4-S2, E3). Settings →
  Viewers shows "Query tool: `duckdb` 1.x at /path" or "No query tool found", with "Choose…" (the
  core's own file dialog; the page never names a program) and "Use found". A tool older than the
  floor says "This query tool is too old for safe use here".
- **The SQL bar.** In a table view of a CSV, TSV, Parquet or (when the tool has its spreadsheet
  reader installed) `.xlsx` file, "SQL" opens a bar: a text field holding
  `SELECT * FROM t LIMIT 100`, "Run" (⌘Enter, Ctrl+Enter) and "Back to the file". The file is the
  table `t`, read with the view's delimiter and header choice. The result replaces the grid until
  "Back to the file": its columns and rows, sorting and find as for any table, and "1,000 rows
  (cut at 10,000)" when the tool gave more.
- **Errors.** The tool's error text shows under the bar, its first 2,000 characters as text. A
  query with a line that starts with `.` is refused before the tool runs: "Lines starting with a
  dot are not run here".
- **Time.** A query runs at most 60 s, loading included; "Stop" ends it. One query runs per table
  and at most two at once.

#### Security

Each run starts the tool as an argument list, `duckdb -init <empty file> -json`, with its working
folder a new empty scratch folder that is removed after, and writes to its standard input:

```sql
SET autoinstall_known_extensions = false;
SET autoload_known_extensions = false;
SET allow_community_extensions = false;
SET temp_directory = '<scratch>/tmp';
SET max_temp_directory_size = '4GiB';
SET memory_limit = '2GB';
SET threads = 4;
CREATE TABLE t AS SELECT * FROM read_csv('<path>', delim = '<d>', header = <h>);
SET enable_external_access = false;
SET lock_configuration = true;
.safe_mode
<the owner's query>
```

(`read_parquet('<path>')` for Parquet; `LOAD excel;` and `read_xlsx('<path>', header = <h>)` for
`.xlsx`, only when the probe's check finds the extension already installed.) The path is the
granted file's canonical path, checked against its root just before the run, with `'` doubled; a
path holding a control character is refused. After the load the tool can read and write no file
and change no setting; the owner's query sees only `t`. The tool's environment is the login
shell's with Peroun's own variables and every name `profiles::PROVIDER_SWITCHES` lists removed.
Standard output is read up to 16 MiB and standard error up to 64 KiB; past either the run is
stopped and says so. The tool is the owner's, not Peroun's: it is not sandboxed beyond these
settings, and the view says "Runs your query tool, `duckdb`, on this file".

**Accessibility:** the SQL field is a labelled multi-line text field; errors are in a status
region; Run and Stop are buttons.

**Budget:** `TableView` grows from 10 KiB to at most 13 KiB with the filter row; the SQL bar is
the lazy chunk `SqlBar` (at most 3 KiB).

### 4. The reader process

#### Behaviour

- **Formats.** `.parquet` (the Parquet magic at both ends), legacy `.xls` (a compound file holding
  a `Workbook` or `Book` stream), `.xlsb` (a ZIP holding `xl/workbook.bin`) and `.ods` (a ZIP whose
  `mimetype` is `application/vnd.oasis.opendocument.spreadsheet`) are kind `table` again, with
  `isolated: true` in the table's info. They open in the grid like any table: sheets, header
  switch, sort, find, filters (Section 2), and SQL for Parquet (Section 3). The status line adds
  "Read in a separate process".
- **Life.** The first open of such a file starts one `peroun-reader`; each open file has its own,
  at most 4 at once (the least recently used one ends first, and its view says "Closed to make
  room; Reload"). A reader with no request for 5 minutes ends; the next request starts it again
  and reopens the file at the view's place. Closing the tab ends it.
- **Failure.** A reader that runs out of memory, crashes, or stops answering in time ends; the view
  says "This file is too large or too damaged to read here" with "Open in default app", and the
  app goes on. Parquet's brotli-compressed files say "This compression is not supported here", as
  Plan 4 decided.

#### Security and bounds

- **The program.** `peroun-reader` is a Rust program of the workspace (crate `peroun-reader`), built
  for each target and shipped beside the app as the bundler's external binary. It links
  `peroun-tables` with the `parquet` feature; the app does not, so the app's binary holds no
  Parquet code. Its dependency tree holds no network or async runtime crate (a test reads
  `cargo metadata`).
- **Memory.** Its global allocator is `cap::Cap<System>`, set at start to 1 GiB; an allocation past
  it fails and the reader ends, as any allocation failure ends it. On Linux the reader also sets
  `RLIMIT_AS` to 4 GiB for itself (through `nix`, before it reads anything); on Windows the app
  puts it in a job with a 1.5 GiB process memory limit and kill-on-close (`peroun-winproc`). The
  probe (P4-S2, E1) measures both and may change the numbers.
- **Time.** Start within 10 s; open within 60 s; a page of rows within 30 s; sort, filter, count
  and find within 120 s each. Past a limit the host kills the reader (the job on Windows, the
  process elsewhere) and answers the fixed line.
- **Talking.** One JSON object a line on standard input and output, each line at most 32 MiB; a
  longer answer, or a line that does not parse, ends the reader. Standard error is read and
  dropped, at most 64 KiB kept for the log. The reader starts with an empty environment, its
  working folder the app's temporary folder, and no argument but `--serve`.
- **Files.** The host sends the granted file's canonical path and its root; the reader opens the
  file with `peroun-tables`' grant rules (a regular file, inside the root after links are resolved,
  the handle checked against the path on Unix), so a file swapped after the host's check is
  refused there too. It writes nothing.
- **Rows.** Pages, type samples and sorts keep Plan 4's budgets; the reader answers pages of at
  most 500 rows within the CSV page budget, so no answer nears the line limit.

### 5. Pre-scans

Before the reader hands `.xls`, `.xlsb` or `.ods` to the spreadsheet library, Peroun's own record
readers check what the library will allocate from, and refuse with "This sheet is too large to
show here" instead of letting the reader end:

- **`.xls`.** A compound-file reader of Peroun's (sector size 512 or 4,096, at most 2^20 sectors,
  every chain walked once with a visited set, no loop, at most 256 MiB a stream) finds the
  workbook stream; a `BIFF8` record walk (records at most 8,224 bytes, continued records followed)
  checks each sheet's `DIMENSIONS` against the 10,000,000-cell bound, the shared strings' declared
  count against 2,000,000, and the stream's records against 50,000,000.
- **`.xlsb`.** Plan 4's ZIP guards; each sheet's `BrtWsDim` against the cell bound; the shared
  strings' `BrtBeginSst` count against 2,000,000.
- **`.ods`.** Plan 4's ZIP guards; a streaming XML pass over `content.xml` (no DTD, no entities)
  sums repeated rows times repeated columns over cells that hold a value, and refuses past the
  cell bound, or a single repeat over 1,048,576 rows or 16,384 columns that holds a value.

A pre-scan is a first check, not the bound: what it misses, the reader's memory cap ends.

### 6. HTML with its files

#### Behaviour

- **On by default.** An HTML file shows with its files; the header's "Without its files" shows it
  as Plan 4 did, and "With its files" turns them back on (kept per window). While files load the
  frame shows the page without them, then once with all of them.
- **What loads.** Relative references only (no scheme, not starting with `//`), resolved from the
  HTML file's folder (or the stylesheet's, inside a stylesheet), inside the id's root:
  `link[rel~=stylesheet][href]` and `@import` (three levels deep) become `<style>` text;
  `url()` in stylesheets, `style` elements and `style` attributes, `img[src]`, the first candidate
  of `img[srcset]` and `picture source[srcset]`, `input[type=image][src]`, `video[poster]` and SVG
  `image` references become `data:` URLs. Fonts (`.woff2`, `.woff`, `.ttf`, `.otf`) load through
  `@font-face`. A reference that leaves the root, names a remote address, or is a script, frame,
  object, embed, audio or video source is not loaded; `<base>` elements are removed first.
- **What it says.** "12 files loaded" in the header; "3 files not loaded (outside the folder)" or
  "(too large)" when some were not, with their names in the tooltip.

**Security and bounds:** the file is parsed with `DOMParser` into a document without a browsing
context, which loads and runs nothing; the view serializes it after replacing the references, and
the frame gets it as `srcdoc` with Plan 4's CSP meta first, `sandbox=""` and
`referrerpolicy="no-referrer"`, unchanged. Images go through the core's kind check (an image's
bytes, never SVG as a document: SVG references load as `data:image/svg+xml` in an image only).
At most 128 files a page, 16 MiB each, 64 MiB in all, stylesheets 4 MiB of text each, and a
`srcdoc` of at most 96 MiB; four reads at a time; each probe's id is closed once read. Only the
HTML file's stamp is polled; Reload reads every file again.

**Budget:** `HtmlView` grows from 2 KiB to at most 6 KiB.

### 7. Slides with their layout

#### Behaviour

- **Slides first.** A deck opens as slides when its layout reads (else as the Plan 4 outline,
  with "Slides could not be drawn; showing the outline"); "Slides" and "Outline" switch, kept per
  window. Each slide is a card at the deck's aspect ratio, fitted to the view's width (or "Fit
  slide" to show one whole), with its number and "Hidden", drawn as it scrolls into view, notes
  folded under it as in the outline.
- **What is drawn.** In z-order: the background (a solid colour or a picture, else white); shapes
  with position, size, rotation and flips, rectangles, rounded rectangles, ellipses, lines and
  connectors, other preset shapes as their bounding rectangle; solid fills (a gradient by its
  first colour) and outlines with colour and width; text boxes with insets, vertical anchor,
  autofit's font scale, paragraphs with alignment, level, indent and bullets (a character, or a
  number for numbered bullets), runs with size, bold, italic, underline, colour and font family;
  pictures (PNG, JPEG, GIF, BMP, WebP) with their crop; tables with column widths, row heights,
  cell text and fills; groups with their own transform. Placeholders take their position and text
  styles from the slide's layout and master when the slide leaves them out; colours from the
  theme, with `lumMod`, `lumOff`, `tint` and `shade` applied. Alternate content takes its
  fallback.
- **What is not.** Charts, diagrams without a fallback, media and unsupported pictures (EMF, WMF,
  TIFF) show as a labelled box ("Chart not shown"); see [Not in this plan](#not-in-this-plan).
  Links are inert. Fonts the system lacks fall back to its sans-serif.

**Security and bounds:** the core reads the layout through Plan 4's ZIP and XML readers (no DTD,
each part at most 8 MB unpacked, 64 MB in all): at most 1,000 slides, 2,000 shapes a slide and
50,000 a deck, group depth 8, 200,000 text runs a deck, and 16 MiB of text; past a bound the deck
is cut and says so. Pictures come one at a time from `slides_media(id, part)`, only for parts the
layout names, at most 16 MiB each, their type taken from their bytes; the view loads at most 4 at
once, 256 a deck. Text renders as text nodes; no style from the file is applied as CSS text, only
as numbers and colours the core checked (`#rrggbb`).

**Budget:** `PptxView` grows from 4 KiB to at most 5 KiB with the switch; `SlideView` is a lazy
chunk of at most 8 KiB.

### 8. Notebook widgets and colour

#### Behaviour

- **Colour.** Stream output, `text/plain` results and error tracebacks keep their terminal colours:
  the 16 standard foreground and background colours, with 256-colour and true-colour codes mapped
  to the nearest of the 16, bold, italic, underline and reset. They draw from 16 `--ansi-*` tokens
  per theme, the terminal tab's palette, each at least 4.5:1 on the output background. Other escape
  sequences are removed, as Plan 4 removed all of them.
- **Widgets.** An output of type `application/vnd.jupyter.widget-view+json` shows its widget from
  the notebook's saved widget state (`metadata.widgets`), drawn as still, disabled controls with
  "Saved state; not interactive" once per cell: sliders and range sliders (value, bounds, label),
  progress bars, number and text fields, text areas, check boxes, toggle buttons, dropdowns, radio
  buttons, selects, toggle button groups, selection sliders, labels, buttons (their label), HTML
  and math-HTML widgets (in the sandboxed frame), images (from the state's buffers, as notebook
  images), and boxes, grid boxes, tabs and accordions laid out with their children; output widgets
  show their saved outputs. A widget whose state is missing says "Widget not shown: no saved
  state"; another model says "Widget not shown: <model name>".

**Security and bounds:** the core reads the state into the notebook model; no widget code runs and
nothing comes from outside the file. At most 500 widgets a notebook, depth 8, 16 MiB of state;
images in the state count toward Plan 4's image bounds (5 MB each, 20 MB in all); a value is shown
as text of at most 1,000 characters. ANSI spans: at most 20,000 an output, past which the output is
plain text. A model reference that loops is cut where it repeats.

**Budget:** `NotebookView` grows from 6 KiB to at most 10 KiB.

### 9. PDF outline and character maps

#### Behaviour

- **Outline.** A PDF with an outline gets "Outline" in its toolbar, which opens a side panel (a
  tree, open to its first level): titles as text, nesting folded and unfolded, a click or Enter
  moving to the item's page (and place, when the item names one). Items that link outside the
  document are inert, with their address as a tooltip. The panel's width is kept per window; at
  most 5,000 items and 10 levels, titles cut at 300 characters.
- **Character maps.** A PDF that needs one of the standard character maps (most often Chinese,
  Japanese or Korean text) renders that text. The maps are the PDF library's own `cmaps/` files
  (BSD-3-Clause, named in `THIRD_PARTY_NOTICES.md`), copied into the frontend's files under
  `assets/pdf-cmaps/` at build and embedded with them. The library gets `cMapPacked: true` and a
  map reader that calls `viewer_pdf_cmap(name)`, with `useWorkerFetch: false`, so it never fetches
  a URL; the core answers the embedded file's bytes for a name on the built list
  (`^[A-Za-z0-9_.+-]{1,64}$`), and an error otherwise.
- Standard fonts are not shipped (see [Not in this plan](#not-in-this-plan)); system fonts stand
  in, as in Plan 4.

**Budget:** `PdfView` grows from 8 KiB to at most 11 KiB; the maps are not JavaScript and count in
the binary table, about 1.5 MB (P4-S2, M2).

### 10. System previews on Windows and Linux

#### Behaviour

- **Windows.** The view of a file of kind `other`, and of an image the webview cannot decode,
  offers "Show a preview from the system". Pressed, it shows a still image of the file, at most
  1,024 px on its longer side, as the system's shell draws it with the handlers installed for that
  type (a document's first page, a video's frame), with "A still preview drawn by the system". A
  type with no handler says "The system has no preview for this file".
- **Linux.** Where the desktop's file previewer answers on the session bus (the
  `org.gnome.NautilusPreviewer` name, checked once per run with `gdbus`), the header's "Quick
  preview" (and File → Quick Preview) opens the file in it, a window of its own, as `qlmanage`
  does on macOS. Elsewhere the button stays absent.
- macOS is unchanged.

**Security:** on Windows the image is drawn in `peroun-reader` (`--serve`, the request
`thumbnail`), so a third-party handler that crashes or hangs ends the reader, not the app, within
its memory cap and a 20 s limit; the answer is PNG bytes of at most 16 MiB, shown through a `blob:`
URL like any image. On Linux the previewer is started as an argument list, one at a time, with the
URI built from the granted canonical path:

```text
gdbus call --session --dest org.gnome.NautilusPreviewer
  --object-path /org/gnome/NautilusPreviewer
  --method org.gnome.NautilusPreviewer.ShowFile <file URI> 0 false
```

Neither path reads or runs anything else.

**Budget:** `SystemPreview` is a lazy chunk of at most 3 KiB, loaded only on Windows.

### 11. Drop to open

#### Behaviour

- Files dragged from the system over a pane outline it with "Drop to open"; over a message box the
  box's own drop (attachments) wins, as today. Dropped there, each file opens in a viewer tab in
  that pane, at most 10 a drop ("10 of 14 files opened"). A folder says "Folders open from the
  sidebar", and an unreadable file the viewer's fixed line.
- The tab is the one a link or Open File… would open: one tab per file, focused if it exists.

**Security:** the page sends the dropped paths to `viewer_open_dropped`, which claims them from
the attachments' drop log (each path once, within 60 s of the native drop, all or nothing) and
grants them as the core's dialog grants a picked file: the file is its own root. A path the system
did not drop is refused with "Drop the file again".

**Budget:** the plan's whole initial JS share is 512 B: the pane's drop target, its routing and
the open call, and the workspace's `sendToSession` handler that the review bar calls (Section 1).

### Limits

Every row is a named constant in the place it names, each a file P4-T21 writes and freezes; the
tests check each at N and N + 1, and `viewer_follow_up_limits_match_the_spec` checks the table
against the constants.

| Limit | Value | Constant, where |
| --- | --- | --- |
| Comments a tab | 50 | `COMMENTS_MAX`, `app/ui/src/viewer/review/limits.ts` |
| Characters a comment | 4,000 | `COMMENT_MAX_CHARS`, same |
| Quoted lines a comment | 10 | `QUOTED_LINES_MAX`, same |
| Quoted line length | 500 characters | `QUOTED_LINE_MAX`, same |
| Review text | 64 KiB (UTF-8) | `REVIEW_TEXT_MAX`, same; past it "Too long to send at once" |
| Filter conditions | 16 | `FILTERS_MAX`, `crates/peroun-tables/src/lib.rs` |
| Filter value | 1,024 bytes | `FILTER_VALUE_MAX`, same |
| Rows a filter covers | 5,000,000 | `FILTER_MAX_ROWS` (= `SORT_MAX_ROWS`), same |
| SQL text | 64 KiB | `QUERY_MAX_BYTES`, `app/src-tauri/src/viewer/limits.rs` |
| SQL result rows | 10,000 | `QUERY_MAX_ROWS`, same |
| Query tool output | 16 MiB out, 64 KiB error | `QUERY_MAX_STDOUT`, `QUERY_MAX_STDERR`, same |
| Query time | 60 s | `QUERY_TIMEOUT`, same |
| Queries at once | 2 (1 a table) | `QUERIES_MAX`, same |
| Error text shown | 2,000 characters | `QUERY_ERROR_SHOWN`, same |
| Reader heap | 1 GiB | `READER_HEAP_MAX`, `crates/peroun-reader/src/limits.rs` |
| Reader address space (Linux) | 4 GiB | `READER_AS_MAX`, same |
| Reader job memory (Windows) | 1.5 GiB | `READER_JOB_MAX`, same |
| Readers at once | 4 | `READERS_MAX`, same |
| Reader idle end | 300 s | `READER_IDLE`, same |
| Reader start, open, page, long step | 10 s, 60 s, 30 s, 120 s | `READER_START`, `READER_OPEN`, `READER_PAGE`, `READER_LONG`, same |
| Reader line | 32 MiB | `READER_LINE_MAX`, same |
| Reader standard error kept | 64 KiB | `READER_STDERR_KEPT`, same |
| Compound-file sectors | 2^20 | `CFB_MAX_SECTORS`, `crates/peroun-tables/src/lib.rs` |
| Compound-file stream | 256 MiB | `CFB_MAX_STREAM`, same |
| `BIFF8` records | 50,000,000 | `BIFF_MAX_RECORDS`, same |
| `.ods` single repeat with a value | 1,048,576 rows, 16,384 columns | `ODS_MAX_ROW_REPEAT`, `ODS_MAX_COL_REPEAT`, same |
| HTML files a page | 128 | `HTML_FILES_MAX`, `app/ui/src/viewer/html/limits.ts` |
| HTML file, all files, stylesheet text | 16 MiB, 64 MiB, 4 MiB | `HTML_FILE_MAX`, `HTML_FILES_TOTAL`, `HTML_CSS_MAX`, same |
| `@import` depth | 3 | `HTML_IMPORT_DEPTH`, same |
| `srcdoc` | 96 MiB | `HTML_SRCDOC_MAX`, same |
| Slide shapes | 2,000 a slide, 50,000 a deck | `MAX_SHAPES_SLIDE`, `MAX_SHAPES_DECK`, `crates/peroun-docs/src/limits.rs` |
| Slide group depth | 8 | `MAX_GROUP_DEPTH`, same |
| Slide text | 200,000 runs, 16 MiB | `MAX_RUNS`, `MAX_LAYOUT_TEXT`, same |
| Slide picture | 16 MiB; 4 at once, 256 a deck | `MAX_MEDIA_BYTES` (core); `MEDIA_AT_ONCE`, `MEDIA_MAX` (`app/ui/src/viewer/slides/limits.ts`) |
| Widgets | 500, depth 8, 16 MiB of state | `MAX_WIDGETS`, `MAX_WIDGET_DEPTH`, `MAX_WIDGET_STATE`, same |
| Widget value shown | 1,000 characters | `MAX_WIDGET_TEXT`, same |
| ANSI spans an output | 20,000 | `MAX_SPANS`, same |
| PDF outline | 5,000 items, 10 levels, 300 characters a title | `OUTLINE_MAX_ITEMS`, `OUTLINE_MAX_DEPTH`, `OUTLINE_TITLE_MAX`, `app/ui/src/viewer/pdf/limits.ts` |
| System preview | 1,024 px, 16 MiB, 20 s | `PREVIEW_SIDE`, `PREVIEW_MAX_BYTES`, `PREVIEW_TIMEOUT`, `crates/peroun-reader/src/limits.rs` |
| Files a drop | 10 | `DROP_OPEN_MAX`, `app/ui/src/workspace/drop/limits.ts` |
| Filter typing pause | 300 ms | `FILTER_DEBOUNCE_MS`, `app/ui/src/viewer/table/limits.ts` |

## Interfaces

The exact signatures live in the task files; P4-T21 adds every one of them as types, stubs and
slots before the lanes start. Names here are binding.

### IPC commands (Rust core)

| Command | Arguments | Answer | Task |
| --- | --- | --- | --- |
| `viewer_hunk_revert` | `id`, `cwd`, `hunk: HunkRef`, `baseHash` | `RevertOutcome` | P4-T27 |
| `table_filter` | `tableId`, `filter: TableFilter \| null` | `TableInfo` | P4-T24 |
| `table_query` | `tableId`, `sql` | `QueryOutcome` | P4-T25 |
| `table_query_stop` | `tableId` | `()` | P4-T25 |
| `query_tool` | — | `QueryTool` | P4-T25 |
| `query_tool_pick` | — | `QueryTool` | P4-T25 |
| `query_tool_reset` | — | `QueryTool` | P4-T25 |
| `slides_layout` | `id` | `SlideLayoutDeck` | P4-T29 |
| `slides_media` | `id`, `part` | raw bytes | P4-T29 |
| `viewer_pdf_cmap` | `name` | raw bytes | P4-T34 |
| `viewer_system_preview` | `id` | raw bytes (PNG) | P4-T35 |
| `viewer_open_dropped` | `paths` | `DroppedOpen` | P4-T36 |

Changed: `table_open`, `table_status` and the other table commands also serve isolated tables
(P4-T23); `TableFormat` gains `xls`; `TableInfo` gains `isolated`, `filtered` and `filtering`;
`TableRows` gains `numbers` (the file's row numbers of the rows sent); the Changes view's `Hunk`
gains `fingerprint` (filled by the core, so the webview never hashes); `notebook_read`'s outputs
gain spans and widgets (P4-T30); `viewer_quick_look` runs the Linux previewer (P4-T35); kind
detection gives `table` for the isolated formats (P4-T23). `editor_save` (Plan 5) is the undo of a
reject, unchanged.

### The reader's protocol (`crates/peroun-reader/src/protocol.rs`)

```ts
type ReaderRequest = { id: number } & (
  | { op: "open"; path: string; root: string; format: "parquet" | "xls" | "xlsb" | "ods" }
  | { op: "info" } | { op: "selectSheet"; sheet: number } | { op: "setHeader"; header: boolean }
  | { op: "rows"; offset: number; limit: number }
  | { op: "sort"; column: number | null; descending: boolean }
  | { op: "find"; query: string; from: CellRef | null; backwards: boolean }
  | { op: "filter"; filter: TableFilter | null }
  | { op: "thumbnail"; path: string; root: string; side: number }   // Windows only
  | { op: "close" });
type ReaderAnswer = { id: number } & ({ ok: unknown } | { err: string });
```

`ok` holds the matching `peroun-tables` value as JSON (`ReaderInfo`, `TableRows`, `CellRef | null`,
PNG bytes as base64 for `thumbnail`); `err` is one of the fixed lines of `TableError::message` or
"The system has no preview for this file".

### Shared types (TypeScript; Rust mirrors them with `serde(rename_all = "camelCase")`)

```ts
type HunkRef = { oldStart: number; newStart: number; fingerprint: string };  // hex SHA-256
type RevertOutcome =
  | { kind: "reverted"; base: EditBase; before: string }   // before: the text to undo with
  | { kind: "moved" } | { kind: "changed" } | { kind: "refused"; line: string };
type FilterOp = "contains" | "notContains" | "equals" | "notEquals" | "startsWith" | "empty"
  | "notEmpty" | "eq" | "ne" | "lt" | "le" | "gt" | "ge" | "between";
type ColumnCondition = { column: number; op: FilterOp; value: string | null;
  value2: string | null };
type TableFilter = { any: string | null; columns: ColumnCondition[] };
// TableInfo (Plan 4) gains:
//   isolated: boolean; filtered: number | null; filtering: boolean
type QueryTool = { found: boolean; path: string | null; version: string | null;
  usable: boolean; line: string | null; chosen: boolean; spreadsheet: boolean };
type QueryOutcome =
  | { kind: "result"; table: TableInfo; cut: boolean }   // a result table, read by table_rows
  | { kind: "error"; text: string } | { kind: "stopped" } | { kind: "refused"; line: string };
type AnsiSpan = { text: string; fg: number | null; bg: number | null; bold: boolean;
  italic: boolean; underline: boolean };                  // fg, bg: 0–15
// NotebookOutput (Plan 4): "text" gains spans: AnsiSpan[] | null; "error" gains
//   tracebackSpans: AnsiSpan[][] | null; and a new kind:
//   | { kind: "widget"; widget: WidgetNode | null; reason: string | null }
type WidgetNode = { model: string; label: string | null; value: string | number | boolean | null;
  min: number | null; max: number | null; options: string[]; selected: number[];
  orientation: "horizontal" | "vertical" | null; titles: string[];
  image: NotebookImage | null; html: string | null; outputs: NotebookOutput[];
  children: WidgetNode[]; shown: boolean };              // shown false: "Widget not shown: model"
type Emu = number;                                        // 914,400 a inch
type Colour = string;                                     // "#rrggbb", checked by the core
type SlideRun = { text: string; size: number | null; bold: boolean; italic: boolean;
  underline: boolean; colour: Colour | null; font: string | null };
type SlideParagraph = { align: "left" | "center" | "right" | "justify"; level: number;
  indent: Emu; bullet: string | null; runs: SlideRun[] };
type SlideText = { insets: [Emu, Emu, Emu, Emu]; anchor: "top" | "middle" | "bottom";
  fontScale: number; paragraphs: SlideParagraph[] };
type SlideShape = { x: Emu; y: Emu; w: Emu; h: Emu; rotation: number; flipH: boolean;
  flipV: boolean } & (
  | { kind: "box"; geometry: "rect" | "roundRect" | "ellipse" | "line" | "other";
      fill: Colour | null; line: { colour: Colour; width: Emu } | null; text: SlideText | null }
  | { kind: "picture"; part: string; crop: [number, number, number, number] }  // fractions
  | { kind: "table"; columns: Emu[]; rows: { height: Emu;
      cells: { text: SlideText | null; fill: Colour | null; span: number }[] }[] }
  | { kind: "group"; shapes: SlideShape[] }
  | { kind: "missing"; label: string });                  // "Chart not shown"
type SlideLayout = { number: number; hidden: boolean;
  background: { colour: Colour } | { part: string } | null; shapes: SlideShape[];
  notes: string | null };
type SlideLayoutDeck = { width: Emu; height: Emu; slides: SlideLayout[]; truncated: boolean };
type DroppedOpen = { opened: ViewerFile[]; folders: number; refused: number; more: number };
```

The workspace gains `sendToSession(sessionKey: string, text: string): void` on the `OpenFile`
context, which appends to that session's draft and focuses its chat tab, and
`reviewSessions(path: string): ReviewSession[]` with
`type ReviewSession = { key: string; title: string; agentName: string; cwd: string }`, the open
sessions whose working folder holds the path, the tab's own first (P4-T21 declares both).

## Constraints

- Initial JS ≤ 170 KiB gzip -9 (174,080 B) and CSS ≤ 20 KiB (the existing gate); the plan adds at
  most 512 B of initial JS over 0.11.0's measure (173,191 B), so the plan cap is 173,703 B. If
  P4-S2's M1 finds the share larger, P4-T21 first moves a part of the first chunk into a lazy
  chunk that frees at least the excess, and the cap stays 173,703 B. The other follow-up plans
  (5b, 6b, 8b) start from what this plan leaves.
- Lazy chunks, each declared in `app/ui/lazy-chunks.d/` (KiB gzip): `ReviewParts` 6, `SqlBar` 3,
  `SlideView` 8, `SystemPreview` 3; the grown budgets `CodeView` 18, `TableView` 13, `HtmlView` 6,
  `PptxView` 5,
  `NotebookView` 10, `PdfView` 11; P4-T21 writes them all.
- New dependencies, and only these: Rust `cap` 0.1 (MIT OR Apache-2.0; `peroun-reader` only), the
  `resource` feature of `nix` 0.30 for `peroun-reader` on Linux, the `Win32_UI_Shell`,
  `Win32_Graphics_Gdi`, `Win32_Graphics_Imaging` and `Win32_System_Com` features of `windows-sys`
  0.61 for `peroun-winproc` (or the `windows` crate the probe names, if the image factory needs
  its interfaces), and the `parquet` feature of `peroun-tables` turned on by `peroun-reader`. No
  UI dependency. All are added by P4-T21, so no lane edits a manifest or a lock file; licences
  pass `cargo deny` and `cargo xtask check` without changing `deny.toml`; the Parquet crates and
  the character maps are named in `THIRD_PARTY_NOTICES.md`.
- The app's own build never enables `peroun-tables/parquet`: the release builds the app and the
  reader in separate cargo invocations, and the release check `app_binary_holds_no_parquet`
  reads `cargo tree -p peroun -e features`.
- The CSP is unchanged.
- The reader and the query tool are started as argument lists; the reader with an empty
  environment; neither through a shell.
- Every write goes through `editor_save_routed` (reject) or `editor_save` (its undo); nothing else
  writes a file the owner can see. The query tool's scratch folder is removed after each run.
- Light and dark from existing tokens plus 16 `--ansi-*` tokens per theme, which P4-T21 adds from
  the terminal's palette; AA contrast; colour never the only signal.
- macOS, Windows and Linux; OS-specific code only in `#[cfg]` modules; paths through `Path`; CRLF
  tolerated, and kept by a reject.
- In-app text names no product or brand; the query tool is "your query tool" with its command in
  code style.
- Synthetic test data only, made by the tests or committed under `fixtures/viewers-4b/` by P4-S2.
- No test runs the real query tool except P4-S2 and the `#[ignore]`d check
  `real_query_tool_lockdown`, which runs only when `PEROUN_QUERY_TOOL` names a binary under `/tmp`;
  host tests use a fake tool script. No test reads the owner's home or config.
- Blind-test TDD with the exact interfaces of each task file; task ids never in code.

## Tests

Each task file lists its tests by name. In outline:

- **Review:** comments on lines, ranges and removed lines in each mode; the review text's shape,
  mentions, quotes and caps; the session list and the draft append; discard on close. Hunk
  fingerprints; revert of first, middle and last hunks, a hunk at the end without a final line
  end, CRLF and UTF-16 files; a moved hunk and a changed hash refused; a config file through the
  config rule; a read-only and a lossy file refused; undo by hash.
- **Filters:** every operator by column type, AND, any-cell, the bound at N and N + 1, a filter
  over a CSV being counted, sort and find inside a filter, the filter kept across a reload and
  reset by sheet and header.
- **SQL:** finding and choosing the tool, the version floor, the exact arguments and standard input
  the fake tool receives, dot lines refused, the path quoting, results parsed and cut, errors, the
  time limit and Stop, the output caps, the environment, the scratch folder removed.
- **Reader:** the protocol round trip, the heap cap ending the reader on a bomb, the address-space
  limit on Linux and the job on Windows (hosted runner), the time limits, the pool's size and idle
  end, a crash answering the fixed line while the app goes on, the grant checks in the reader,
  the dependency tree without network crates, Parquet, `.xls`, `.xlsb` and `.ods` fixtures.
- **Pre-scans:** a forged `DIMENSIONS`, a looping sector chain, a sector count past the bound, an
  `.xlsb` box, an `.ods` repeat bomb, each refused before the library runs; honest files pass.
- **Documents:** HTML references of every kind inlined, outside and remote ones skipped, the caps,
  `<base>` removed, the frame's attributes unchanged; slide layouts from synthetic decks
  (placeholders inherited, theme colours, groups, tables, pictures, fallbacks, bounds); widget
  states of every listed model and the missing ones; ANSI spans; the PDF outline with a mocked
  library and the map reader's names.
- **System:** the Windows preview through the reader (hosted runner), the Linux previewer's
  argument list and its absence, the drop claim and the pane routing.
- **End to end and visual (P4-T37):** demo scenes for each feature at three sizes in both themes;
  the network log of a fresh load holds none of the new chunks, and no interaction makes a
  request outside the app.

## Decisions

Made by the coordinator on 2026-12-27 under the owner's delegation; each is decision — why — cost
if wrong.

1. **Every item of the Plan 4b list is in; very large ones are cut to their smallest useful
   version, and what is cut is listed in [Not in this plan](#not-in-this-plan) with the condition
   that brings it back (Plan 4c, P4-T38).** — The owner asked to finish everything planned. —
   An item cut too far needs Plan 4c sooner.
2. **Comments go into the chosen session's message box; the owner sends.** — Peroun never speaks
   to an agent for the owner; the box already holds drafts (forks). — One more key press per
   review.
3. **The review text uses mentions with line ranges (`@path#12-14`), quoted lines and the
   comment.** — The message box already writes mentions, and the agent reads the lines it names;
   quotes keep the text if the file changes. — An agent that does not read ranges still gets the
   quoted lines.
4. **Comments live in the tab's memory and are not kept across a restart; closing the tab asks.**
   — Viewer tabs are not kept either (Plan 4, Decision 2). — Comments lost with a crash.
5. **Sessions offered are the open ones whose working folder holds the file, the tab's own first;
   with none, Copy.** — Those are the agents that can read the path. — A session elsewhere needs
   Copy and paste.
6. **Accept marks a change reviewed in the window's memory, keyed by a fingerprint; it does not
   stage.** — Staging is Plan 5b's (designed at the same time), and the viewer's base is the last
   commit, which staging would not change. — Someone expecting Accept to stage uses Plan 5b's
   staging.
7. **Reject reverts one change to the last commit's lines through `editor_save_routed`, rebuilt in
   the core after checking the hash and the fingerprint.** — The editor's and Plan 8's write rules
   apply, with the file's encoding and line ends. — A change mixing the agent's and the owner's
   edits goes back as a whole.
8. **Reject asks nothing first and offers Undo while the tab lives.** — Review is many quick
   decisions; Undo by hash is safe and cheaper than a dialog each time. — A reject followed by a
   close loses the change; the agent's checkpoints (Plan 3c rewind) can still bring it back.
9. **Reject is off during an agent turn in that folder and with unsaved edits.** — Both would race
   the write. — A short wait.
10. **No whole-file "Reject all".** — Discarding a file is Plan 5b's. — Several rejects for a file
    the owner wants gone.
11. **Filters in the core, with column conditions, an any-cell text and AND only.** — Fast on
    millions of rows, small pages over IPC; OR and grouping need a query model, which SQL gives.
    — OR needs SQL.
12. **Filtering shares the 5,000,000-row bound of sorting.** — One bound for one row-number list. —
    Larger files need SQL or the default app.
13. **SQL through the owner's installed query tool, `duckdb`, found on the login shell's PATH or
    chosen in the core's dialog.** — The original design's analytical database without shipping
    it; the tool is run as git is. — Owners without it get filters only.
14. **The query tool's program is set only through the core's file dialog, never by the page.** —
    A script in the webview could otherwise run any program. — Typing a path is not possible.
15. **Each query starts the tool once: it loads the file into table `t`, then external access is
    turned off, the configuration locked and safe mode set, before the owner's query.** — Allowed
    paths in that tool are writable as well as readable, so nothing stays allowed while the owner's
    text runs. — Each query reloads the file (seconds on files of gigabytes).
16. **Lines starting with a dot are refused before the tool runs.** — The tool's own commands
    (shell, files) begin with a dot; safe mode is the second guard. — A line that starts with a
    number like `.5` must be written `0.5`.
17. **SQL on spreadsheets only when the tool's spreadsheet extension is already installed.** —
    Installing it would reach the network. — Most owners query CSV and Parquet only.
18. **Results cut at 10,000 rows and 16 MiB, shown in the same grid.** — A result is for looking;
    the grid's sorting and find work on it. — Larger results need `LIMIT` and paging by hand.
19. **Parquet, `.xls`, `.xlsb` and `.ods` are read in `peroun-reader`, a separate program.** — The
    final review of Plan 4 showed no in-process bound holds for them. — One more binary per target
    in the release (P4-T21 wires it).
20. **The reader is its own program shipped as the bundler's external binary, not the app started
    again in a reader mode.** — No counting allocator in the app, and tests run the reader, never
    the app's binary (the owner's window rule). — Packaging work in the release workflow, which
    P4-S2's E2 measures first.
21. **Memory: a counting allocator capped at 1 GiB on every system, plus `RLIMIT_AS` on Linux and a
    job memory limit on Windows.** — macOS enforces no heap limit for a process; the allocator
    covers it everywhere. — Memory the allocator does not see (mapped files) is bound only on
    Linux and Windows.
22. **One reader per open isolated file, at most 4, ended after 5 idle minutes.** — A crash costs
    one tab; idle readers hold no memory. — A fifth file closes the least recently used reader.
23. **The app's build never enables Parquet; only the reader does.** — The app binary keeps none
    of the code whose bounds failed review. — Two cargo invocations in the release.
24. **Pre-scans for `.xls`, `.xlsb` and `.ods` are Peroun's own record readers, run in the reader
    before the library.** — They turn most bombs into "too large" instead of a stopped reader; the
    process bound makes an inexact pre-scan safe. — Some honest files with forged-looking headers
    are refused.
25. **HTML files are inlined from an inert parse in the webview, on by default, inside the root
    only.** — The frame's CSP stays as Plan 4 set it; pages look as written. — A page that needs
    a script or a remote file still looks bare.
26. **Only the HTML file's stamp is polled.** — Polling every file would multiply the reads. — A
    changed stylesheet shows after Reload.
27. **Slides drawn by Peroun from a layout model the core reads; outline one switch away.** — No
    allowlisted renderer qualifies (Plan 4, Decision 20). — Decks lean on charts and effects that
    show as labelled boxes.
28. **Slide pictures come one at a time by part name, typed by their bytes.** — No large base64
    model; only named parts are served. — More IPC calls on picture-heavy decks.
29. **Notebook widgets drawn from saved state as still controls; no widget code runs.** — The
    anti-goal on document script. — Widgets without saved state show a line only.
30. **Coloured output maps every code to the 16 terminal colours from the terminal's tokens.** —
    One palette with checked contrast in both themes. — True-colour output looks approximate.
31. **PDF character maps served by `viewer_pdf_cmap` from the app's embedded frontend files, by a
    name on the built list, through a map reader the library gets.** — The CSP and the network log
    stay as they are; nothing is fetched. — About 1.5 MB more binary.
32. **No standard fonts shipped.** — Some are under a licence the allowlist does not hold. —
    PDFs relying on them render in system fonts, as today.
33. **Windows: a still preview from the shell's image factory, drawn in the reader process, on a
    button.** — A third-party handler stays out of the app; a button keeps handlers from running on
    every open. — No scrolling through a document's pages.
34. **Linux: the desktop's previewer over the session bus, where it answers.** — It is the
    closest match to the macOS quick preview. — Desktops without it get the default app.
35. **Drop to open claims paths from the attachments' drop log and grants each file as its own
    root.** — The page cannot name a path the system did not drop. — A dropped file's
    neighbours (Markdown images) do not load; Open File… behaves the same way.
36. **The plan's initial JS share is 512 B (drop target and `sendToSession`), with a room move
    first if the probe finds more.** — 889 B remain under the gate at 0.11.0 and three more
    follow-ups come next. — A move delays the first open of whatever is moved by a small chunk.
37. **A probe (P4-S2) runs first.** — The query tool's lockdown, the reader's limits per system,
    the bundler's external binary, the PDF map reader and the shell's image factory are not
    documented well enough to write blind tests from. — A day before the lanes.
38. **Version 0.12.0 after verification.** — New features; no change to stored data. — None.

## Amendments from P4-S2

None yet. The probe's rulings go here, each naming the passage it changes.

## Amendments from the final review

None yet.

## Plan 4c

A follow-up plan (`plan-4c-viewers-second-follow-up`, task P4-T38, planned) holds the rows of
[Not in this plan](#not-in-this-plan), each with its condition: live widgets and script outputs
(only with a sandbox the owner approves), the slide shapes left out, the PDF standard fonts, an
interactive preview pane on Windows, an in-pane preview on Linux, and SQL on spreadsheets without
the tool's extension.
