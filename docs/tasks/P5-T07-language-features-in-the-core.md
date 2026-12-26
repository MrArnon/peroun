---
id: P5-T07
title: "Language features in the core"
plan: plan-5-editor
status: done
depends_on: [P5-T06]
test_commit: c4ed7b5e1eb2e6c2b832c1559e4d598a357531aa
feat_commit: a905ccad4ef6bbba7b21a17d5833f204c5f0e416
---

# P5-T07: Language features in the core

Lane D, second. The app starts servers only in folders the owner turned language features on for,
one per language group and project root, names documents by opaque ids, forwards edits, answers
hover, definition and completion in the spec's types, grants the files a server names for reading
only, and sends diagnostics and status as events. An ADR records why servers need consent.

## Files

- Modify: `app/src-tauri/src/editor/lsp.rs` (the stubs)
- Fill: `docs/adr/0015-language-servers.md` (P5-T02's placeholder)
- Tests: `app/src-tauri/tests/editor_lsp.rs`, through `LspHub` with test rows that start the fake
  server (`fixtures/editor/fake-lsp.mjs`, read-only) by `node`
- Changelog: none (P5-T09 describes the features)

## Behaviour

- **The hub.** `LspHub` holds the rows (`peroun_lsp::languages::rows()` in the app, test rows in
  tests), the settings file, the servers by `(group, root)`, the documents by id, and an event
  sink; `LspState` (managed) wraps one hub, built on first use with the login-shell `PATH` and
  environment from `peroun-paths`, the app config folder's `editor.json`, and a sink that emits
  `lsp://diagnostics` and `lsp://status` to the main window.
- **Opening.** `open(id, version, text)`: the id must be granted (Plan 4's access rule) with any
  origin but `Server` (a chat link or a relative open inside a known folder counts) and its folder
  must pass `check_known` (`folder` is the innermost known folder holding the file, canonical);
  anything else → state `none`. No row for the file → `none`. The folder not turned
  on → `consent` (nothing starts). No program found (and none chosen) → `notFound`, with the
  row's programs. Else the server for `(group, root)` (`root_for`) is started if it is not
  running (`Server::start` returns at once: state `starting`, then `indexing` while progress runs,
  then `ready`), and the document opened in it with the row's language id (queued until the server
  is initialised). The document's URI and the server's `rootUri` and workspace folder are built
  from canonical paths (`fs::canonicalize`), never from the path as the grant spelt it: a server
  that loaded its project from `/private/tmp/alpha` does not know `/tmp/alpha/beta.cs` (P5-S1's
  E7). The hub holds no lock across a server call: it looks the server up under its
  lock and calls it after releasing it. The answer carries a new opaque `docId` (128 bits, as
  viewer ids) and the status. Opening the same id again answers a new document after closing the
  old one.
- **Edits.** `change(doc_id, version, changes)` forwards to the server's document; `Resync`
  answers `{ resync: true }`, after which the next `change` with `range: None` sets the whole
  text. A version not above the last one is ignored. `save` and `close` forward; `close` forgets
  the id; a server left with no documents stops after 5 minutes (an idle check each 30 s).
- **Answers.** `hover` and `completion` convert the crate's types to the spec's;
  `completion` numbers its items (`index`) for `resolve`. `definition` converts each `file:` URI
  to a path (`to_file_path`), canonicalises it and keeps it when it is a regular file of at most
  10,485,760 B whose first 8 KiB the viewer's kind rule calls text (`code`, `markdown`, `html`);
  a kept path inside a known folder answers `known: true`, any other is granted with
  `ViewerState::grant_read` and answers `known: false`; at most 100.
- **Diagnostics.** A server's diagnostics for a URI go to every open document of that server with
  that path, as `DiagnosticsEvent { docId, version, items }`, at most one event per document every
  200 ms (a newer set replaces a waiting one); for no open document they are dropped.
- **Status.** A server's state change emits `ServerStatus` for its group and root (`program` the
  path it runs, `message` the stop reason); progress gives `indexing` with a percentage when the
  server sends one, and an event goes out only when the state or the whole percentage changes.
- **Completion answers** carry no documentation (it comes through `resolve`) and keep the crate's
  budget (`MAX_COMPLETION_BYTES` by its measure, P5-T06).
- **Limits.** At most 8 servers; starting a ninth stops the least recently used one without open
  documents, else answers `stopped` with "Too many language servers are running". A server that
  ends by itself is started again for its open documents (reopened with their text) at most 3
  times in 5 minutes; then it stays `stopped` until `restart`.
- **Settings.** `editor.json` in the app's config folder: `{ "lspFolders": [...], "lspPrograms":
  { "<group>": "<path>" } }`, written atomically (a temporary file renamed over it), at
  most 1,000 folders (the oldest dropped), unknown keys kept.
  The file is read only up to 1,048,576 B; a larger one, or one that does not parse, is treated
  as empty and rewritten only on the next change. `set_folder(folder, on)` canonicalises `folder`
  and refuses one `check_known` does not admit; `set_folder(folder, false)` stops that folder's
  servers. `pick_program(group)` opens the core's
  file dialog and keeps the picked path if it is an executable file; `clear_program` removes it.
  The webview never passes a program path.
- **Languages.** `languages()` answers one `LanguageInfo` per row: `programs`, `found` (the path
  `find_program` gives), `chosen`, the row's `hint`.
- **Quit.** On exit `shutdown_all` calls `begin_shutdown` on every server, then `finish_shutdown`
  on each, so they all stop in parallel within 3 s, stuck ones included.

**Security:** no server starts before consent; a program is only a table row's (on the `PATH`) or
one the core's dialog picked; arguments are the row's only; documents are named by ids the core
made from ids the access rule granted; files a server names are checked and granted read-only;
the webview receives only the spec's types.

### ADR 0015

`docs/adr/0015-language-servers.md`: servers are the owner's programs, never shipped; why they
need consent per folder (build scripts, interpreters and plugins they may run); the bounded
client in the core and the caps; read-only grants for the files they name; what the client
refuses (`workspace/applyEdit`, commands); that consent comes through the webview, like every
other action, and adds nothing the terminal tab does not already give it; its status becomes
"Accepted".

## Interfaces

```rust
pub struct HubConfig { pub rows: Vec<peroun_lsp::table::Row>, pub path_var: std::ffi::OsString,
    pub env: Vec<(String, String)>, pub settings_file: PathBuf }
pub enum HubEvent { Diagnostics(DiagnosticsEvent), Status(ServerStatus) }
pub struct LspHub { /* rows, settings, servers, documents */ }
impl LspHub {
    pub fn new(config: HubConfig, sink: Box<dyn Fn(HubEvent) + Send + Sync>) -> LspHub;
    pub fn open(&self, viewer: &ViewerState, known: &[PathBuf], id: &str, version: i32,
        text: &str) -> Result<LspDoc, String>;
    pub fn change(&self, doc_id: &str, version: i32, changes: &[TextChange]) -> ChangeAnswer;
    pub fn save(&self, doc_id: &str);
    pub fn close(&self, doc_id: &str);
    pub fn hover(&self, doc_id: &str, at: Position) -> Option<Hover>;
    pub fn definition(&self, viewer: &ViewerState, known: &[PathBuf], doc_id: &str,
        at: Position) -> Vec<Target>;
    pub fn complete(&self, doc_id: &str, at: Position, trigger: Option<&str>) -> CompletionList;
    pub fn resolve(&self, doc_id: &str, index: u32) -> Option<CompletionItem>;
    pub fn restart(&self, doc_id: &str) -> Result<LspDoc, String>;
    pub fn output(&self, doc_id: &str) -> String;
    pub fn folders(&self) -> Vec<String>;
    pub fn set_folder(&self, folder: &str, on: bool) -> Result<(), String>;
    pub fn set_program(&self, group: &str, program: Option<PathBuf>) -> Result<(), String>;
    pub fn languages(&self) -> Vec<LanguageInfo>;
    pub fn tick(&self, now: std::time::Instant);    // idle stops and restart windows
    pub fn shutdown_all(&self);
}
pub const MAX_SERVERS: usize = 8;
pub const IDLE_STOP: std::time::Duration = std::time::Duration::from_secs(300);
pub const MAX_RESTARTS: usize = 3;
pub const RESTART_WINDOW: std::time::Duration = std::time::Duration::from_secs(300);
pub const MAX_FOLDERS: usize = 1_000;
```

The `lsp_*` commands of P5-T02 call these on `LspState`'s hub on a blocking thread;
`lsp_pick_program` runs the dialog, then `set_program`.

## Tests

Rust, `app/src-tauri/tests/editor_lsp.rs`, with `LspHub`, Plan 4's `ViewerState`, temporary known
folders, a test row whose program is `node` and whose arguments are the fake server and a
scenario, and a sink that collects events:

- `no_server_starts_without_consent`: a file in a known folder not turned on → `consent`, and the
  scenario's log file is never created; after `set_folder(folder, true)` the next open starts it.
- `consent_is_kept_per_folder`: `set_folder` writes `editor.json`; a new hub on the same file
  answers the folder in `folders()`; 1,001 folders keep the newest 1,000; an unparsable file is
  treated as empty; unknown keys survive a write.
- `only_known_folder_files_start_servers`: a picked file outside every known folder, a chat-link
  file outside them and a `grant_read` file → `none`; a chat-link file and a relative-open file
  inside a known folder start a server.
- `nested_known_folders_use_the_innermost`: a repository inside another known folder → `folder` is
  the inner one; `set_folder` on an unknown folder is refused.
- `missing_programs_say_not_found`: a row whose programs are on no `PATH` → `notFound` with them.
- `uris_use_canonical_paths`: a file opened through a symbolic link to its folder → the
  scenario's log holds `didOpen` and `rootUri` with the canonical path (on macOS a folder under
  `/tmp` appears as `/private/tmp`).
- `one_server_per_group_and_root`: two files under one root share a server (one `initialize` in
  the log); a file under another marker folder starts a second.
- `servers_are_capped_at_eight`: a ninth root stops the least recently used idle server; with
  every server holding documents it answers `stopped` with the fixed message.
- `idle_servers_stop`: `tick` 5 minutes after the last `close` shuts the server down (`shutdown`
  and `exit` in its log).
- `restarts_are_limited`: a scenario that exits after `didOpen` is restarted 3 times, then stays
  `stopped`; `restart` starts it again.
- `doc_ids_are_opaque_and_closed`: ids are 32 hex digits, differ per open, and a closed id answers
  nothing.
- `changes_reach_the_server_and_resync`: a change reaches the log with its range; a bad range
  answers `resync: true`, and a following whole-text change is sent whole; an old version is
  ignored.
- `diagnostics_events_name_the_doc`: `onOpen` diagnostics arrive as one `DiagnosticsEvent` with
  the doc id and version; diagnostics for a URI with no open document produce no event.
- `definition_targets_are_checked_and_granted`: scripted targets in the known folder (`known:
  true`), outside it (`known: false`, and `viewer_open`'s `admit` then accepts the path with
  origin `Server`), a PNG file, a missing file and an `https:` URI (dropped).
- `completion_items_are_numbered_and_resolved`: three items get indexes 0–2; `resolve(1)` sends
  `completionItem/resolve` with the second item and answers its documentation.
- `diagnostics_are_coalesced`: a scenario that sends 50 diagnostics sets for one document within
  100 ms → at most two events, the last holding the last set.
- `completion_lists_carry_no_documentation`: a scripted completion with documentation on every
  item → the list's items have `documentation: null`; `resolve` gives it.
- `shutdown_all_takes_at_most_3_s_with_eight_stuck_servers`: eight servers with `ignoreShutdown`
  → `shutdown_all` returns within 3.5 s and all eight processes are gone.
- `an_unanswering_server_does_not_freeze_the_hub`: with one server stuck on `noRead`, `open`,
  `hover` and `languages()` for another folder answer within 1 s.
- `status_events_follow_the_server`: `starting`, `indexing` with 40, then `ready`; a crash gives
  `stopped` with the reason.
- `turning_a_folder_off_stops_its_servers`.
- `chosen_programs_replace_the_table`: `set_program` with an executable test script makes
  `languages()` show it as `chosen` and the next start use it; a non-executable path is refused;
  `set_program(group, None)` clears it.
- `lsp_dto_shapes`: the JSON of `LspDoc`, `ServerStatus`, `DiagnosticsEvent`, `Target` and
  `CompletionList` matches the spec.

## Steps

- [ ] Write the tests above in a sparse worktree; run `cargo nextest run -p peroun --test
  editor_lsp`; they fail. Commit `test(P5-T07): …`.
- [ ] The hub, the settings file, the commands, the events, the quit shutdown; ADR 0015.
- [ ] The tests pass; `cargo xtask check` passes.
- [ ] `feat(P5-T07): …`.
