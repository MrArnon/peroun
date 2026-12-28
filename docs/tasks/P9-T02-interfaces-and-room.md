---
id: P9-T02
title: "Interfaces and room"
plan: plan-9-release-1-0
status: done
depends_on: [P9-S1]
test_commit: 561277067ed60010f1b8aaee694778f9f7ba4467
feat_commit: b9e7e174a1e2c3a61b7122978e8c3cd52f408d50
---

# P9-T02: Interfaces and room

Lane 0, after P9-S1, on `lane/p9-int` made from `main`. Plan: `docs/plans/plan-9-release-1-0.md`;
spec `docs/specs/2027-01-04-release-1-0.md` (Interfaces, Limits, Budgets). Every entry point another
lane calls exists after this task, as a type, a constant, a registered command with a stub, a wired
call or a slot, so the lanes start at once and the blind test authors have what they test against.
It also makes the first chunk's room and moves the CSS each lane owns out of `App.css`. Behaviour
does not change: every stub answers what the app does today.

## Files

- Create: `app/ui/src/ui/windowCalls.ts`, `app/ui/src/workspace/toast/signal.ts`,
  `app/ui/src/releaseLimits.ts`, `sidecar/src/claude/limits.ts`,
  `app/ui/src/chat/{slashMatch,modelCache,treeDrop}.ts`, `app/ui/src/chat/tool-card.css`,
  `app/ui/src/workspace/panes.css`, `app/ui/src/workspace/panes/{paneColumns.ts,PaneDividers.tsx}`,
  `app/ui/src/workspace/outside.ts`, `app/ui/src/ui/openWith.ts`, `app/ui/src/ui/controls.css`
  (empty), `app/ui/src/workspace/toast/NoticeSlot.tsx`, `app/src-tauri/src/{outside,open_with}.rs`,
  `app/src-tauri/src/attachments/tree.rs`, `crates/peroun-winproc/src/open_with.rs`, and the budget
  files of the spec's Budgets table that do not exist yet (`PaneDividers`, `treeDrag`,
  `NoticeSlot`, `openWith`, `outside`; P9-S1 M2 found no shared chunk); tests below
- Modify: `app/ui/src/{theme,notify}.ts` (the window calls), `app/ui/src/App.css` (rules moved
  out), `app/ui/src/App.tsx` (imports `workspace/panes.css` ahead of `App.css`, so the focus ring
  keeps winning; spec, Amendments from P9-T02, 3),
  `app/ui/src/chat/{Composer.tsx,ChatView.tsx,composer-extras.css,ToolCard.tsx}`,
  `app/ui/src/workspace/{Workspace.tsx,store.ts}`, `app/ui/src/explorer/ExplorerPanel.tsx`,
  `app/ui/src/viewer/{openFile.ts,ViewerView.tsx}`, `app/ui/src/viewer/header/Header.tsx` (takes
  the file), `app/ui/src/{api,agent-types}.ts`, `app/ui/src/main.tsx` (imports `ui/controls.css`),
  `sidecar/src/{protocol,server,backend}.ts`, `sidecar/src/claude/tasks.ts` (the new fields'
  defaults only), `app/src-tauri/src/{lib,state}.rs`, `app/src-tauri/src/attachments/mod.rs`
  (declares `tree`; `add_blocking` visible to it), `app/src-tauri/src/editor/{mod,tree}.rs` (the
  `repo` field, `false`), `crates/peroun-winproc/src/lib.rs` (the module),
  `xtask/src/check.rs` (the page policy's gate run, below; P9-S1 E4), and the budget files the
  spec raises (`app/src-tauri/capabilities/default.json` stays as it is: `core:default` grants
  `is_focused` and the badge and theme calls are granted already, P9-S1 E7):
  `webview` 4, `editorLibrary` 119, `notify` 2, `ExplorerPanel` 7, `SettingsView` 5 (KiB)

## Behaviour

### Room in the first chunk

`ui/windowCalls.ts` calls the window commands directly through `invoke` from `@tauri-apps/api/core`
with the main window's label: `windowIsFocused()` (`plugin:window|is_focused`),
`windowSetBadge(count)` (`plugin:window|set_badge_count`), `windowSetTheme(theme)`
(`plugin:window|set_theme`), each with the arguments the window module sends today. `theme.ts` and
`notify.ts` use them, and nothing in `app/ui/src` imports `@tauri-apps/api/window` any more (demo
excepted; the `webview` chunk keeps its own import, which is why its budget rises). This task
records its own measure of the first chunk after its wires; the lanes' allowances count from it.

### The notice signal

`workspace/toast/signal.ts` keeps one listener: `onNoticeAsked(cb)` sets it (and answers a remover),
`raiseNotice(n)` calls it, or keeps up to `NOTICES_MAX` asks until one is set (the oldest dropped
first). It imports only types and `NOTICES_MAX` from `releaseLimits.ts`, which is in the first chunk
already.

### CSS moved, byte for byte

Out of `App.css`, in their order, each block's rules unchanged: the composer toolbar, `.mode-menu`,
`.mode-pill*`, `.mode-list`, `.composer-send*` and `.composer-stop` rules, and the mode-tinted pill
rules, appended to `chat/composer-extras.css`; every `.tool-card`, `.tool-row`, `.tool-toggle`,
`.tool-summary`, `.tool-status`, `.tool-detail`, `.tool-label`, `.tool-group*` rule into
`chat/tool-card.css`, imported by `ToolCard.tsx`; the `.panes`, `.pane`, `.pane-focused` and
`.panes[data-count]` rules into `workspace/panes.css`, imported by `Workspace.tsx`. A moved rule
that an `App.css` rule of equal specificity overrides moves with it, or stays; the test below
compares computed styles.

### Types and constants

As the spec's Interfaces section gives them: `TaskKind`, `TaskInfo`'s new fields (`typeWord`,
`workflowName`, `ambient`, `parentTaskId`) with defaults `null`, `null`, `false`, `null` in
`tasks.ts`'s blank task; the `optionsQueued` and `promptsReturned` events in both protocol files;
`FolderEntry.repo` (`false` from `files_list_with` in `editor/tree.rs` until lane D);
`OpenWithOutcome`; `OutsideFiles`; `Pane.size` (1 for every pane the store makes) and `Layout`'s
optional `size`, read back or 1; `OpenFileOptions.pane`; the store's `resizePanes` action (it sets
the weights when their count matches the panes and each is positive, else changes nothing). The
limits of the spec's table as named constants in `releaseLimits.ts`, `sidecar/src/claude/limits.ts`
and the Rust modules.

### Commands and events

`attachment_add_tree_paths`, `outside_files_take`, `viewer_open_outside` and `open_with_pick`
(taking a viewer id) registered in `lib.rs`, each answering `NOT_AVAILABLE` through its module's
stub. `lib.rs` manages `OutsideLog::default()` on the builder before `.setup(…)`, apart from
`AppState`. It records paths: `setup` passes `std::env::args_os().skip(1)` and the current folder to
`outside::paths_from_args`, the single-instance callback passes its arguments and folder (it gets
`Vec<String>` made lossy from the second launch's `args_os`, the program first on every system, so
it passes `args.iter().skip(1).map(OsString::from)` and the folder as a path; P9-S1 E6), and on
macOS the run loop passes `RunEvent::Opened` URLs to `paths_from_urls`, whenever they come (on a
cold launch before `setup`, when only the builder's managed state exists, so the handler touches
the log alone); each result goes to `OutsideLog::record`, and once the main
window exists a non-empty record emits `outside-files`. The builder ends in `.build(…)?.run(…)` for
the run event. The single-instance callback still shows and focuses the window. `api.ts` gains
`attachmentAddTreePaths`, `outsideFilesTake`, `viewerOpenOutside`, `openWithPick` and
`onOutsideFiles`.

The sidecar's `Session` interface (`sidecar/src/backend.ts`) lets `setMode`, `setModel` and
`setEffort` answer `{ queued: boolean } | void`; `server.ts` answers `{ queued: true }` when the
backend says so and `{ queued: false }` otherwise (the default agent's backend answers nothing until
lane A).

### Stubs and wires

| Module | Stub until its lane | Wired by this task |
| --- | --- | --- |
| `chat/slashMatch.ts` | today's prefix filter, `more: 0` | `Composer.tsx` lists `slashMatches(…).shown` |
| `chat/modelCache.ts` | keeps nothing, `lastModels` answers `null` | `ChatView.tsx` passes `lastModels(key)` when the session has no list, and calls `rememberModels` on each `models` event; key `<agent id or "default">:<profile id or "inherit">` |
| `chat/treeDrop.ts` | `useTreeDrop` does nothing | `Composer.tsx` calls it with `onAttach(paths)` = the composer's attach path over `attachmentAddTreePaths(sessionKey, paths)` (chips and errors as for a dropped file) and `onInsert(text)` = insert at the caret and move the caret after it |
| `workspace/panes/paneColumns.ts` | today's equal columns | `Workspace.tsx` sets the grid's columns from `paneColumns(sizes)` |
| `workspace/panes/PaneDividers.tsx` (lazy) | renders nothing | `Workspace.tsx` renders it with two panes or more, `onResize` dispatching `resizePanes` |
| `workspace/outside.ts` (lazy) | `startOutsideOpen` does nothing and returns a no-op | `Workspace.tsx` loads and starts it when idle after the first paint with `show(file)` (opens a `ViewerFile` in the focused pane as `showFile` does) and `notice(text)` (the focused pane's notice) |
| `ui/openWith.ts` | `openWithChoices` answers `[]`, `canOpenWith` `false` | `ExplorerPanel.tsx` appends `openWithChoices(() => viewerOpen(<the row's path>).then((f) => f.id))` after "Open in default app": a fresh id, never a tab's, that `ui/openWith.ts` closes after the pick (spec, Amendments from P9-T02, 1) |
| `workspace/toast/NoticeSlot.tsx` (lazy) | renders nothing | `Workspace.tsx` sets `onNoticeAsked` and keeps the last `NOTICES_MAX` asks, each as a `ShownAsk` with a rising `seq` it gives; on the first ask it loads `NoticeSlot` and renders it with those asks and `onShow(sessionKey)` focusing the session's chat tab |
| `notify.ts` | — | the workspace's call passes the session's key: `notifyAttention(title, mark, visible, key)` |
| `viewer/header/Header.tsx` | — | `ViewerView.tsx` passes the open file, so lane E adds its button inside the header |
| `attachments/tree.rs` | `admit_tree_paths` and the command answer `NOT_AVAILABLE` | the command, through `add_blocking` |
| `outside.rs` | `record` keeps nothing, `take` and `paths_from_*` answer empty, `open_outside_with` `NOT_AVAILABLE` | `lib.rs` as above |
| `open_with.rs`, `peroun-winproc` `open_with` | `NOT_AVAILABLE`; the Windows functions answer `Ok(false)` and empty | the command |

`Workspace.tsx`'s `openFile` honours `pane`: the file opens in that pane (focused first); an
unknown pane id opens in the focused pane.

### Budgets

The spec's Budgets table: new files for `PaneDividers` 2, `treeDrag` 3, `NoticeSlot` 2, `openWith`
2, `outside` 1 (KiB) (P9-S1 M2: no shared chunk; `ContextMenu` joins `openWith` once lane E's link
menu imports it); raised `webview` 2 → 4,
`editorLibrary` 118 → 119, `notify` 1 → 2, `ExplorerPanel` 6 → 7, `SettingsView` 4 → 5. Every
slot above that is lazy loads its chunk only when used.

### The page policy's gate run

`xtask/src/check.rs` gains a third test run after the two nextest invocations (P9-S1 E4): `cargo
nextest run -p peroun --features tauri/custom-protocol -E 'binary(page_policy)' --locked
--no-tests=pass`, with `TAURI_CONFIG` set to `{"build":{"frontendDist":["<root>/app/ui/index.html"]}}`
(the page alone, so the framework embeds and marks it without a UI build) and the test home, not
part of the coverage runs. nextest exits 94 on a filter that names no test target, even with
`--no-tests=pass`, so until lane E adds `app/src-tauri/tests/page_policy.rs` the gate prints "page
policy: no test yet" and passes; the run switches on by that exact file name (spec, Amendments from
P9-T02, 2). A plain test build would serve no policy at all.

### Room

P9-S1 M1 measured this task's scratch equivalent at 170,883 B by the gate's measure (the window
calls alone: 170,406 B); the cap is 173,610 B. This task records its own measure here, and the
lanes' allowances count from it.

Measured after the wires: the first chunk is 170,972 B by the gate's measure (173,610 B before),
170,777 B by `gzip -9` (173,416 B before), which leaves 2,638 B under the cap for the lanes'
1,700 B. The lazy chunks this task makes: `PaneDividers` 92 B, `NoticeSlot` 90 B, `outside` 97 B
(`gzip -9`); `openWith` builds inside `ExplorerPanel` until a second importer, and `treeDrag` is
not built yet.

## Interfaces

The spec's Interfaces section, which this file matches; nothing beyond it but:

```rust
// app/src-tauri/src/lib.rs: the log exists before setup
tauri::Builder::default().manage(outside::OutsideLog::default()) /* … */ .setup(|app| { /* … */ })
```

## Tests

- `release_limits_match_the_spec` (Rust in `app/src-tauri/tests/release_interfaces.rs`, Vitest in
  `app/ui/tests/interfaces-9/limits.test.ts` and `sidecar/tests/limits-9.test.ts`): every constant
  of the spec's Limits table has its value.
- `window_calls_invoke_the_window_commands`: each call invokes its command with the main label and
  today's arguments (mocked `invoke`); `windowIsFocused` answers `false` when the call throws.
- `window_calls_leave_the_first_chunk`: no file under `app/ui/src` but `demo/` imports
  `@tauri-apps/api/window`.
- `notice_signal_reaches_its_listener`: an ask raised before a listener is set is delivered when it
  is, at most `NOTICES_MAX` kept; the workspace hands the slot its last `NOTICES_MAX` asks with
  rising `seq`.
- `new_commands_are_registered`, `new_wrappers_invoke_their_commands`: the four commands answer
  through `lib.rs`'s handler; each `api.ts` wrapper invokes its command with its arguments
  (`openWithPick` with `id`).
- `new_slots_are_lazy`: the initial code imports none of `PaneDividers`, `treeDrag`, `NoticeSlot`,
  `openWith`, `outside` statically (the module graph of `main.tsx`).
- `folder_entries_carry_repo`: `files_list_with` answers `repo: false` on every entry.
- `layout_reads_sizes_or_equal_weights`: a saved layout with sizes reads them back; one without
  reads 1 for each pane; `resizePanes` with the wrong count or a non-positive size changes nothing.
- `open_file_takes_a_pane`: `openFile(path, { pane })` dispatches the open into that pane.
- `notify_gets_the_session_key`: the workspace's attention path calls `notifyAttention` with the
  session's key.
- `set_option_answers_pass_through`: `session/setMode` answers `{ queued: true }` when the backend
  returns it and `{ queued: false }` for `void`.
- `task_info_defaults`: a task built from a `task_started` frame carries the four new fields'
  defaults.
- `page_policy_run_is_in_the_gate` (xtask): the gate's runs include the page policy run with
  `--features tauri/custom-protocol`, the `binary(page_policy)` filter, `--no-tests=pass` and the
  `TAURI_CONFIG` naming only `app/ui/index.html`, and the coverage runs do not.
- `outside_log_is_managed_before_setup`: the app's builder (mock runtime) has an `OutsideLog` in its
  state before `setup` runs.
- `moved_css_keeps_its_order`: in the demo's `chat` and `empty` scenes the computed styles of the
  composer, a tool card and the panes equal those before the move (a snapshot taken from the commit
  before this task).
- Per-lane stub tests, deleted by their lanes:
  `app/ui/tests/interfaces-9/lane-{a,b,c,d,e,f}.test.ts` (each stub answers as the table says),
  `app/src-tauri/tests/stubs_9_d.rs` (`attachments/tree.rs`), `app/src-tauri/tests/stubs_9_e.rs`
  (`outside` and `open_with`).

## Steps

- [x] Window calls and the signal; measure the first chunk; record it here.
- [x] CSS moves; the style comparison.
- [x] Types, constants, commands, stubs, wires, budgets; stub tests.
- [x] `cargo xtask check`; commit `test(P9-T02)` then `feat(P9-T02)`.
