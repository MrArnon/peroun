---
id: P5-T06
title: "Language server client"
plan: plan-5-editor
status: done
depends_on: [P5-T02]
test_commit: 0da29731b171787da4c9887b308316f95ecf4f0a
feat_commit: 38400b2182cc45b8fb6433d13d373ac070aa0bec
---

# P5-T06: Language server client

Lane D, first. `peroun-lsp` starts a language server from a table row, reads its messages through
a framing reader capped in bytes, decodes only the fields Peroun uses into capped types, keeps
each open document's text, answers the server's requests with fixed answers, and stops it in
order. It knows nothing of the app framework; P5-T07 wires it to the app, and lane L adds the rows.

## Files

- Create the bodies of `crates/peroun-lsp/src/{documents,framing,sample,server,types}.rs` (empty
  files from P5-T02) and add the other functions to `table.rs`, keeping P5-T02's `Row` and
  `row_for` as they are; not `lib.rs` (frozen) and not `languages/` (lane L)
- Tests: `crates/peroun-lsp/tests/{framing,documents,types,decode_peak,server,table}.rs`, with the
  fake server `fixtures/editor/fake-lsp.mjs` (read-only) run by the `node` on the test's `PATH`, and
  scenarios the tests write to temporary files; test rows built in the tests (`Row` is public)
- Changelog: none (P5-T09 describes the features)

## Behaviour

### Framing (`framing.rs`)

- `read_message(reader)` reads header lines ending in `\r\n` up to an empty line: at most 8,192 B
  of headers in all, ASCII only; exactly one `Content-Length` (case-insensitive name) holding
  decimal digits only, at most 16,777,216; a `Content-Type` is accepted and ignored; any other
  header is ignored. Then it reads exactly that many bytes. Before the length is known nothing
  larger than the header budget is held; the body is read into a buffer reserved only after the
  length passed the cap. End of input before any byte → `Closed`; inside a message → `Malformed`.
- `write_message(writer, body)` writes `Content-Length: <n>\r\n\r\n` and the body, and flushes.

### Types (`types.rs`)

- Fixed types for the messages Peroun reads (`Incoming`: a response with `id` and `result` or
  `error`, a request with `id` and `method`, a notification), decoded with `serde_json` from the
  body bytes straight into them, never into a free-form value of the whole message; the `result`
  of a response, and a notification's `params`, are kept as raw JSON (`Box<RawValue>`, from
  `serde_json`'s `raw_value` feature, which P5-T02 turns on), one message at a time, and decoded
  only by the code that waits for them, into their own types. Unknown fields are skipped.
- Caps are applied while decoding, never after: every list the server controls (completion items,
  `MarkedString` lists, diagnostics, locations, `contents` arrays) is read by a `DeserializeSeed`
  whose visitor keeps the first N elements and skips the rest with `serde::de::IgnoredAny` (so they
  are never built), setting `incomplete`; every string the server controls is read by a capped
  string type that keeps whole characters up to its cap and skips the rest. So decoding one 16 MiB
  message allocates a small multiple of the caps. Caps: completion 1,000 items, label 200
  characters, detail 500, documentation 8,000 (kept per item for `resolve` only, never in a list's
  answer), and a list's kept items within `MAX_COMPLETION_BYTES` by the measure in Interfaces;
  hover 32,000; 1,000 diagnostics a document, a message 4,000; 100 definition targets; log
  and progress text 500. Cutting keeps whole characters; control characters other than tab and
  newline are removed. Markup content (`MarkupContent`, `MarkedString`, a list of them) becomes one
  Markdown string (plain text in a fenced block when its kind is `plaintext`).
- A completion item's edit is kept only when its range lies on one line, the line it starts on;
  else its `insertText` or `label` is used. `insertTextFormat` 2 marks it a snippet.

### Documents (`documents.rs`)

- A document holds its text, version and language id. `apply(changes)` applies each
  `TextChange` in order: `range: None` replaces the text; a range is two `{ line, character }`
  positions in UTF-16 code units, converted to byte offsets on the current text (a character past
  a line's end clamps to the end; a line past the end, an end before a start, or a position inside
  a surrogate pair is `Resync`). A text that would pass 10,485,760 B is `Resync`. On `Resync` the
  document is left as it was.

### Server (`server.rs`)

- `Server::start(config, events)` starts `config.program` with `config.args`, in `config.root`,
  with `config.env` (the full environment), standard input and output piped and standard error
  read by a thread into a ring of the last 262,144 B; on Windows with `CREATE_NO_WINDOW` and inside
  a job object (`process-wrap`), on Unix as the leader of its own process group (`process-wrap`'s
  `ProcessGroup`, P5-S1's E6). It returns at once: the server's
  state is `starting`, and a server thread sends `initialize` (the root as `rootUri` and one
  workspace folder, `processId`, `clientInfo` `{ name: "Peroun" }`, the capabilities below,
  `initializationOptions` from the row) and waits up to `config.init_timeout` (30 s by default),
  then sends `initialized` and
  `workspace/didChangeConfiguration` with the row's settings and the event `Ready`; no answer in
  that time sends `Exited` with "The language server did not start" and kills it. Documents opened
  meanwhile wait in the queue and go out after `initialized`.
- **Writing.** One writer thread owns the server's standard input and writes messages from a queue
  of at most 33,554,432 B; nothing else writes to the pipe, so no caller blocks on it. A message
  that would pass the queue's bound stops the server with "The language server stopped reading"
  (`Exited`). A reader thread reads messages, queues answers to the server's requests, routes
  responses to their waiters and sends events. Every request times out by its own clock; a kill
  never waits on the queue.
- Client capabilities, exactly this object (`capabilities` of `initialize`):

  ```json
  { "general": { "positionEncodings": ["utf-16"] },
    "textDocument": {
      "synchronization": { "didSave": true, "willSave": false, "willSaveWaitUntil": false },
      "hover": { "contentFormat": ["markdown", "plaintext"] },
      "definition": { "linkSupport": true },
      "completion": { "completionItem": { "snippetSupport": true,
        "documentationFormat": ["markdown", "plaintext"],
        "resolveSupport": { "properties": ["documentation", "detail"] } } },
      "publishDiagnostics": {},
      "diagnostic": { "dynamicRegistration": false, "relatedDocumentSupport": false } },
    "window": { "workDoneProgress": true },
    "workspace": { "configuration": true, "workspaceFolders": true,
      "diagnostics": { "refreshSupport": true } } }
  ```

- Server requests get fixed answers: `workspace/configuration` → one entry per item: the row's
  settings for an item whose `section` is empty or absent, the value at its dotted path otherwise
  (`python.analysis` is `settings["python"]["analysis"]`), else `null`; `client/registerCapability`,
  `client/unregisterCapability` and `window/workDoneProgress/create` → `null` result;
  `window/showMessageRequest` → `null` (its text to the log); `workspace/diagnostic/refresh` →
  `null`, then a pull for every open document (below); `workspace/applyEdit` → `{ applied:
  false }`; `workspace/workspaceFolders` → the one folder; anything else → error `-32601` "method
  not found". A server's notification `textDocument/publishDiagnostics`, `$/progress`,
  `window/logMessage` and `window/showMessage` become events; others are ignored.
- Requests: `hover`, `definition`, `completion`, `resolve` (an item of that document's last
  completion list, whose raw JSON the server keeps per document, capped to the list's 1,000
  items) send their method with a new id and
  wait for the answer or the time-out (5 s hover, completion and resolve; 10 s definition); a
  newer request of the same kind for the same document cancels the older one with
  `$/cancelRequest`, and the older answers `None` at once. A response that does not decode into its
  type answers `None` and counts in the log.
- Documents: `open(uri, language_id, version, text)` sends `didOpen`; `change(uri, version,
  changes)` applies them to the document and sends `didChange` with the changes when the server's
  `textDocumentSync` change kind is incremental (2), the whole text when it is full (1), nothing
  when it is none (0); `save(uri)` sends `didSave` (with the text when the server asks for
  `includeText`); `close(uri)` sends `didClose` and forgets the document.
- Pulled diagnostics (P5-S1's E7: `csharp-ls` 0.16.0 sends none and only answers requests): when
  the server's capabilities hold `diagnosticProvider`, the server sends `textDocument/diagnostic`
  (`{ textDocument: { uri } }`, 10 s time-out) for a document after `didOpen`, 300 ms after its last
  `didChange`, on `workspace/diagnostic/refresh`, and for every open document when a work-done
  progress the server began ends. A `full` report's `items` become `ServerEvent::Diagnostics`
  (the document's version, the same caps as a published set); an `unchanged` report, an error or
  a time-out sends nothing. A newer pull for a document cancels the older one with
  `$/cancelRequest`.
- A message the framing reader refuses stops the server: the event `Exited` carries the reason
  (`TooLarge` → "The language server sent a message too large", `Malformed` → "…a malformed
  message"); the process is killed. The process ending by itself sends `Exited` with its exit
  status.
- `begin_shutdown(&self)` queues `shutdown`, records the time and returns; `finish_shutdown(self)`
  queues `exit` at 1 s after that recorded time and kills the process (its job object on Windows)
  at 2 s after it unless it ended, sleeping only until those deadlines, so after the hub calls
  `begin_shutdown` on every server, its `finish_shutdown` calls in turn still end within 2 s of the
  first; every
  waiting request answers `None`. So the hub stops all servers in parallel within 3 s.
  `shutdown(self)` does both for one server. Dropping a `Server` kills it without waiting.
- Process groups: on Windows the job object, always (a `.cmd` shim's `node` child would outlive
  `cmd.exe`); on Unix the server's own process group, and every kill is a kill of the group
  (P5-S1's E6: a child that does not watch its input outlives a killed or abandoned server, on
  macOS and Linux alike).

### Table (`table.rs`)

- `row_for(rows, path)`: the row whose `files` holds the path's extension (case-insensitive), and
  its language id; the first such row wins.
- `find_program(row, path_var, pathext)`: the first of `row.programs` found as an executable file
  in the absolute directories of `path_var` (the login-shell `PATH` the hub passes in; relative
  entries are skipped), in order;
  on Windows each name is tried with each extension of `pathext` (`.COM;.EXE;.BAT;.CMD` by
  default) and as is.
- `root_for(row, file, folder)`: from the file's folder up to `folder` (inclusive), the nearest
  folder holding a file named by one of `row.root_markers` (a marker with `*` matches by glob on
  the name); with `topmost_root` the farthest such folder within `folder`; none → `folder`.

### Sample (`sample.rs`)

- `check(row, program, project, file, call)` drives one real server over a sample project for the
  language tasks: starts it with the row (in `project` as root, with the process environment),
  opens `file`, waits up to 60 s for a non-empty diagnostics event for it, asks for the definition
  at `call` when it is given (up to 60 s, retried each second while the server answers nothing),
  shuts the server down, and answers what it saw.

## Interfaces

```rust
// framing.rs
pub const MAX_HEADER_BYTES: usize = 8_192;
pub const MAX_MESSAGE_BYTES: usize = 16_777_216;
#[derive(Debug, PartialEq, Eq)] pub enum FrameError { Closed, TooLarge, Malformed, Io(String) }
pub fn read_message(reader: &mut impl std::io::BufRead) -> Result<Vec<u8>, FrameError>;
pub fn write_message(writer: &mut impl std::io::Write, body: &[u8]) -> std::io::Result<()>;
// types.rs (positions are UTF-16 code units, 0-based)
pub const MAX_COMPLETION_ITEMS: usize = 1_000;
pub const MAX_LABEL_CHARS: usize = 200;
pub const MAX_DETAIL_CHARS: usize = 500;
pub const MAX_DOC_CHARS: usize = 8_000;
pub const MAX_HOVER_CHARS: usize = 32_000;
pub const MAX_DIAGNOSTICS: usize = 1_000;
pub const MAX_MESSAGE_CHARS: usize = 4_000;
pub const MAX_TARGETS: usize = 100;
pub const MAX_LOG_CHARS: usize = 500;
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub struct Position { pub line: u32, pub character: u32 }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub struct Range { pub start: Position, pub end: Position }
#[derive(Debug, Clone, PartialEq, Eq)] pub struct TextChange { pub range: Option<Range>, pub text: String }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Severity { Error, Warning, Information, Hint }
#[derive(Debug, Clone, PartialEq, Eq)] pub struct Diagnostic { pub range: Range,
    pub severity: Severity, pub message: String, pub source: Option<String>, pub code: Option<String> }
#[derive(Debug, Clone, PartialEq, Eq)] pub struct Hover { pub markdown: String, pub range: Option<Range> }
#[derive(Debug, Clone, PartialEq, Eq)] pub struct Location { pub uri: String, pub range: Range }
#[derive(Debug, Clone, PartialEq, Eq)] pub struct Completion { pub label: String,
    pub kind: Option<String>, pub detail: Option<String>, pub documentation: Option<String>,
    pub insert: String, pub snippet: bool, pub range: Option<Range>, pub sort_text: Option<String>,
    pub filter_text: Option<String> }                  // kind: the protocol's name, "function"
#[derive(Debug, Clone, PartialEq, Eq)] pub struct Completions { pub items: Vec<Completion>, pub incomplete: bool }
pub fn clean_text(text: &str, max_chars: usize) -> String;
pub fn diagnostics_from(raw: &[u8]) -> Option<(String, Option<i32>, Vec<Diagnostic>)>; // uri, version, items
pub fn hover_from(raw: &[u8]) -> Option<Hover>;
pub fn locations_from(raw: &[u8]) -> Vec<Location>;  // Location, Location[], LocationLink[]
pub fn completions_from(raw: &[u8]) -> Completions;  // CompletionItem[] or CompletionList;
    // items carry no documentation (it is kept for resolve); the kept items' measure stays
    // within MAX_COMPLETION_BYTES: the sum over kept items of the UTF-8 lengths of label,
    // detail, insert, sort_text and filter_text, plus 64 B an item; the first item past it
    // and every later one are dropped, and `incomplete` set
pub const MAX_COMPLETION_BYTES: usize = 524_288;
pub const COMPLETION_ITEM_OVERHEAD: usize = 64;
// documents.rs
pub const MAX_DOCUMENT_BYTES: usize = 10_485_760;
#[derive(Debug, PartialEq, Eq)] pub struct Resync;
pub struct Document { pub text: String, pub version: i32, pub language_id: String }
impl Document { pub fn apply(&mut self, changes: &[TextChange]) -> Result<(), Resync>; }
pub fn offset_of(text: &str, at: Position) -> Option<usize>;   // a byte offset; None past the end
// server.rs
pub struct ServerConfig { pub program: PathBuf, pub args: Vec<String>, pub root: PathBuf,
    pub env: Vec<(String, String)>, pub settings: serde_json::Value,
    pub init_options: serde_json::Value,
    pub init_timeout: std::time::Duration }    // 30 s in the hub; tests pass a short one
pub enum ServerEvent { Diagnostics { uri: String, version: Option<i32>, items: Vec<Diagnostic> },
    Progress { title: Option<String>, percent: Option<u32>, done: bool }, Log(String),
    Ready, Exited { reason: String } }
pub struct Server { /* the process, the reader thread, the documents */ }
impl Server {
    pub fn start(config: ServerConfig, events: std::sync::mpsc::Sender<ServerEvent>)
        -> Result<Server, String>;
    pub fn open(&self, uri: &str, language_id: &str, version: i32, text: &str);
    pub fn change(&self, uri: &str, version: i32, changes: &[TextChange]) -> Result<(), Resync>;
    pub fn save(&self, uri: &str);
    pub fn close(&self, uri: &str);
    pub fn hover(&self, uri: &str, at: Position) -> Option<Hover>;
    pub fn definition(&self, uri: &str, at: Position) -> Vec<Location>;
    pub fn completion(&self, uri: &str, at: Position, trigger: Option<&str>) -> Option<Completions>;
    pub fn resolve(&self, uri: &str, index: usize) -> Option<Completion>;  // of uri's last list
    pub fn output(&self) -> String;                // the error ring and the log, as text
    pub fn state(&self) -> ServerPhase;            // Starting, Ready, Stopped
    pub fn begin_shutdown(&self);
    pub fn finish_shutdown(self);
    pub fn shutdown(self);
}
pub const STDERR_RING_BYTES: usize = 262_144;
pub const WRITE_QUEUE_BYTES: usize = 33_554_432;
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum ServerPhase { Starting, Ready, Stopped }
// table.rs (Row as P5-T02 froze it)
pub fn row_for<'a>(rows: &'a [Row], path: &Path) -> Option<(&'a Row, &'static str)>;
pub fn find_program(row: &Row, path_var: &OsStr, pathext: Option<&OsStr>) -> Option<PathBuf>;
pub fn root_for(row: &Row, file: &Path, folder: &Path) -> PathBuf;
// sample.rs
pub struct SampleOutcome { pub diagnostics: Vec<Diagnostic>, pub definition: Vec<Location>,
    pub output: String }
pub fn check(row: &Row, program: &Path, project: &Path, file: &Path, call: Option<Position>)
    -> Result<SampleOutcome, String>;
```

URIs are `file:` URIs made by `url::Url::from_file_path` from canonical paths; P5-T07 converts
back with `to_file_path`.

## Tests

The Rust tests need `node` on the `PATH` (for the fake server) on the macOS gate, in the Linux
container and on the Windows runner; `node` starts slowly on Windows, so time-based assertions
(`requests_time_out`, `shutdown_then_exit_then_kill`) allow a margin of at least 3 s there. Test
rows are built with `Box::leak` for their strings and one plain function per settings value
(the `Row` fields are `'static`).

Rust, `crates/peroun-lsp/tests/framing.rs`, on byte buffers:

- `reads_one_message`; `reads_split_and_joined_messages`: two messages in one buffer, and one
  message fed a byte at a time through a reader that answers one byte per read.
- `oversized_lengths_are_refused_before_reading`: `Content-Length: 16777217` → `TooLarge`, with a
  reader that panics if more than the header is read.
- `missing_or_repeated_lengths_are_malformed`; `non_digit_lengths_are_malformed` (`+5`, `5` with a
  trailing space, `0x10`, empty).
- `headers_over_the_limit_are_refused`: 8,193 B of headers → `Malformed` without reading the
  body; `non_ascii_headers_are_malformed`.
- `end_of_input`: an empty reader → `Closed`; a cut body → `Malformed`.
- `writes_content_length_frames`: `write_message` output reads back with `read_message`.

Rust, `crates/peroun-lsp/tests/documents.rs`:

- `utf16_positions_map_to_bytes`: in `aé😀b\nc`, character 4 of line 0 is the byte of `b`;
  character 3 is inside the surrogate pair → `None`; a character past the line's end clamps.
- `changes_apply_in_order`: an insert, then a deletion through the inserted text, give the
  expected text; `range: None` replaces it.
- `bad_changes_ask_for_resync_and_change_nothing`: a line past the end, an end before a start, a
  text past 10,485,760 B → `Resync`, the text unchanged.

Rust, `crates/peroun-lsp/tests/types.rs`, on JSON byte strings:

- `completion_is_capped`: 1,500 short items → 1,000 and `incomplete`; a 300-character label → 200;
  no item carries documentation.
- `completion_bytes_are_budgeted`: 1,000 items, each a 200-character ASCII label, a 500-character
  ASCII detail and no `insertText` (so `insert` is the label), no sort or filter text → each
  weighs 200 + 500 + 200 + 64 = 964 B, so the first 543 are kept (523,452 B; a 544th would pass
  524,288 B) and `incomplete` is set.
- `completion_edits_stay_on_one_line`: an edit spanning two lines → its `insertText` instead.
- `hover_markup_becomes_one_string`: a `MarkupContent`, a `MarkedString` with a language and a list
  of both → one Markdown string; 40,000 characters → 32,000; ESC and NUL removed.
- `diagnostics_are_capped`: 1,200 → 1,000; a 5,000-character message → 4,000; severities map;
  a numeric `code` becomes text.
- `locations_from_each_shape`: a `Location`, a list, and `LocationLink`s (their target range).
- `unknown_fields_are_ignored`; `undecodable_input_answers_nothing`.

Rust, `crates/peroun-lsp/tests/decode_peak.rs` (Unix): the peak resident memory of the test
process from `getrusage(RUSAGE_SELF)`'s `ru_maxrss` through the `nix` dev-dependency (its
`resource` feature), as Plan 4's `parquet_bombs.rs` measures it; the input is built first, the
baseline read after it, and nextest's process per test keeps other tests out of the figure.
`ru_maxrss` is in KiB on Linux and in bytes on macOS, which the test converts. On Windows the
crate reads 0 and the bound is skipped (a comment says why); the decoding still runs:

- `bulk_completion_decodes_within_a_bounded_peak`: a 16 MiB completion answer of minimal items
  (`{"label":""},` repeated) decodes with a peak resident memory below 64 MiB above the baseline.
- `bulk_hover_list`: 16 MiB of empty `MarkedString`s, the same peak.
- `bulk_diagnostics`: a 16 MiB `publishDiagnostics` of minimal items, the same peak.

Rust, `crates/peroun-lsp/tests/server.rs`, with the fake server:

- `initialize_declares_only_the_used_capabilities`: the logged `initialize` holds exactly the
  capabilities above, `rootUri`, one workspace folder, the row's `initializationOptions`; then
  `initialized` and `workspace/didChangeConfiguration` with the settings.
- `documents_reach_the_server`: `open`, two `change`s, `save`, `close` arrive in order with their
  versions and ranges.
- `full_sync_servers_get_whole_text`: with `textDocumentSync.change: 1` the logged `didChange`
  holds the whole new text; with `0` none is sent.
- `server_requests_get_fixed_answers`: the scenario's requests (`workspace/configuration` with a
  known and an unknown section, `client/registerCapability`, `window/workDoneProgress/create`,
  `window/showMessageRequest`, `workspace/applyEdit`, `custom/unknown`) are answered as above.
- `events_arrive`: diagnostics, progress (title and percent) and log messages from `onOpen` arrive
  as events; a log message is cut to 500 characters.
- `answers_are_decoded`: scripted hover, definition and completion replies give the capped types.
- `requests_time_out`: a hover delayed 6 s answers `None` after about 5 s.
- `a_newer_request_cancels_the_older`: two completions in a row → the log holds `$/cancelRequest`
  with the first id, and the first answers `None`.
- `oversized_or_malformed_messages_stop_the_server`: each `raw` frame of the probe's scenarios →
  `Exited` with the fixed reason, and the process is gone.
- `shutdown_then_exit_then_kill`: the log holds `shutdown` then `exit`; with `ignoreShutdown` the
  process is killed within 5 s.
- `exit_by_itself_is_reported`: `exitOn: "textDocument/didOpen"` → `Exited`.
- `a_server_that_stops_reading_is_stopped_not_waited_on`: with the new scenario key `noRead: true`
  (the fake server stops reading its input after `initialized`), forty whole-text changes of 1 MiB
  each return at once each, the server gets `Exited` with "The language server stopped reading", and
  no call blocks longer than 1 s.
- `start_answers_starting_before_initialize`: with `delayMs` of 3 s on `initialize` and an
  `init_timeout` of 10 s, `start` returns at once with `state()` `Starting`; a document opened then
  reaches the log after `initialized`; with an `init_timeout` of 1 s instead the event is `Exited`
  with "The language server did not start".
- `configuration_sections_are_dotted`: a `workspace/configuration` request for `python.analysis`
  answers `settings["python"]["analysis"]`, and one for `missing.key` `null`.
- `resolve_works_per_document`: lists for two documents; `resolve(second, 0)` sends the second
  list's first item as it came.
- `sample_check_drives_the_fake_server`: `sample::check` with a test row and a scenario that sends
  diagnostics on open and a definition reply → both in the outcome, and the server shut down.
- `stderr_is_kept_to_the_ring`: `stderr: 1000000` → `output()` holds the last 262,144 B at most.
- `children_follow_the_ruling`: with `child: true`, after `shutdown` (and, in a second run,
  after a kill) the child whose id the scenario's log holds is gone on Unix and on Windows.
- `pulled_diagnostics_become_events`: a scenario with `diagnosticProvider` in `capabilities`, a
  `textDocument/diagnostic` reply of one `full` item and an `onOpen` progress `begin` and `end` →
  a `Diagnostics` event after the open; the log holds a pull after `didOpen` and one after the
  progress ended; a scenario without `diagnosticProvider` → no pull is sent.

Rust, `crates/peroun-lsp/tests/table.rs`, with rows built in the test:

- `rows_find_their_files`: `.PY` and `.py` find the python test row with its language id; an
  unknown extension finds none.
- `programs_are_found_on_the_path_in_order`: two folders on a test `PATH`, the second program
  present in the first folder and the first only in the second → the first program wins; none
  present → `None`; (Windows) `name.cmd` is found through `PATHEXT`.
- `root_is_the_nearest_marker_inside_the_folder`: markers at two levels → the nearer; with
  `topmost_root` the farther; a marker above the folder is ignored; `*.csproj` matches by glob.

## Steps

- [ ] Write the tests above in a sparse worktree; run `cargo nextest run -p peroun-lsp`; they fail.
  Commit `test(P5-T06): …`.
- [ ] Framing, types, documents, the table functions, the server, the sample driver.
- [ ] The tests pass; `cargo xtask check` passes; `cargo xtask windows-check` builds.
- [ ] `feat(P5-T06): …`.
