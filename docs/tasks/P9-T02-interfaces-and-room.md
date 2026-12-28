---
id: P9-T02
title: "Interfaces and room"
plan: plan-9-release-1-0
status: todo
depends_on: [P9-S1]
test_commit: null
feat_commit: null
---

# P9-T02: Interfaces and room

Lane 0, after P9-S1. Plan: `docs/plans/plan-9-release-1-0.md`; spec
`docs/specs/2027-01-04-release-1-0.md` (Interfaces, Limits). Every entry point another lane calls
exists after this task, as a type, a constant, a registered command with a stub, a wired call or a
slot, so the lanes start at once and the blind test authors have what they test against. It also
makes the first chunk's room and moves the CSS each lane owns out of `App.css`. Behaviour does not
change: every stub answers what the app does today.

## Files

- Create: `app/ui/src/ui/windowCalls.ts`, `app/ui/src/releaseLimits.ts`,
  `sidecar/src/claude/limits.ts`, `app/ui/src/chat/{slashMatch,modelCache,treeDrop}.ts`,
  `app/ui/src/chat/tool-card.css`, `app/ui/src/workspace/panes.css`,
  `app/ui/src/workspace/panes/PaneDividers.tsx`, `app/ui/src/workspace/outside.ts`,
  `app/ui/src/ui/openWith.ts`, `app/ui/src/ui/controls.css` (empty but for a comment-free first rule
  `:where(button){}` the lane replaces), `app/ui/src/workspace/toast/NoticeSlot.tsx`,
  `app/src-tauri/src/{outside,open_with}.rs`, `crates/peroun-winproc/src/open_with.rs`,
  `app/ui/lazy-chunks.d/{treeDrag,NoticeSlot,openWith,outside}.json`; tests below
- Modify: `app/ui/src/{theme,notify}.ts` (the window calls), `app/ui/src/App.css` (rules moved out),
  `app/ui/src/chat/{Composer.tsx,composer-extras.css,ToolCard.tsx}`,
  `app/ui/src/workspace/{Workspace.tsx,store.ts}`, `app/ui/src/explorer/ExplorerPanel.tsx`,
  `app/ui/src/viewer/{openFile.ts,ViewerView.tsx}`, `app/ui/src/viewer/header/Header.tsx` (takes the
  file), `app/ui/src/{api,agent-types}.ts`, `app/ui/src/main.tsx` (imports `ui/controls.css`),
  `sidecar/src/{protocol,server,backend}.ts`, `sidecar/src/claude/tasks.ts` (new fields' defaults
  only), `app/src-tauri/src/{lib,state}.rs`, `app/src-tauri/src/editor/{mod,tree}.rs` (the `repo`
  field, `false`), `crates/peroun-winproc/src/lib.rs` (the module),
  `app/src-tauri/capabilities/default.json` (per P9-S1 E7),
  `app/ui/lazy-chunks.d/{notify,ExplorerPanel,SettingsView}.json` (raised)

## Behaviour

### Room in the first chunk

`ui/windowCalls.ts` calls the window commands directly through `invoke` from `@tauri-apps/api/core`
with the main window's label: `windowIsFocused()` (`plugin:window|is_focused`),
`windowSetBadge(count)` (`plugin:window|set_badge_count`), `windowSetTheme(theme)`
(`plugin:window|set_theme`), each with the arguments the window module sends today. `theme.ts` and
`notify.ts` use them, and nothing in `app/ui/src` imports `@tauri-apps/api/window` any more (demo
excepted). P9-S1 M1's measure after the change is recorded in this task file as the lanes' base.

### CSS moved, byte for byte

Out of `App.css`, in their order, each block's rules unchanged: the composer toolbar, `.mode-menu`,
`.mode-pill*`, `.composer-send*` and `.composer-stop` rules, and the mode-tinted pill rules,
appended to `chat/composer-extras.css`; every `.tool-card`, `.tool-row`, `.tool-toggle`,
`.tool-summary`, `.tool-status`, `.tool-detail`, `.tool-label`, `.tool-group*` rule into
`chat/tool-card.css`, imported by `ToolCard.tsx`; the `.panes`, `.pane`, `.pane-focused` and
`.panes[data-count]` rules into `workspace/panes.css`, imported by `Workspace.tsx`. The rules'
cascade does not change: a moved rule that an `App.css` rule of equal specificity overrides moves
with it, or stays (the test below compares computed styles).

### Types and constants

As the spec's Interfaces section gives them: `TaskKind`, `TaskInfo`'s new fields (`typeWord`,
`workflowName`, `ambient`, `parentTaskId`) with defaults `null`, `null`, `false`, `null` in
`tasks.ts`'s blank task; the `optionsQueued` event in both protocol files; `FolderEntry.repo`
(`false` from `files_list_with` until lane D); `OpenWithOutcome`; `Pane.size` (1 for every pane the
store makes) and `Layout`'s optional `size`, read back or 1; `OpenFileOptions.pane`. The limits of
the spec's table as named constants in `releaseLimits.ts`, `sidecar/src/claude/limits.ts` and the
Rust modules.

### Commands and events

`outside_files_take`, `viewer_open_outside` and `open_with_pick` registered in `lib.rs`, each
answering `NOT_AVAILABLE` through its module's stub (`outside::open_outside_with`,
`open_with::open_with_pick_with`). `AppState` holds an `OutsideLog`. `lib.rs` records paths:
`setup` passes `std::env::args()` (less the program) and the current folder to
`outside::paths_from_args`, the single-instance callback passes its arguments (as P9-S1 E6 rules
them) and folder, and on macOS the app's run loop passes `RunEvent::Opened` URLs to
`paths_from_urls`; each result goes to `OutsideLog::record`, and a non-empty record emits
`outside-files`. The builder ends in `.build(…)?.run(…)` for the run event. The single-instance
callback still shows and focuses the window. `api.ts` gains `outsideFilesTake`,
`viewerOpenOutside`, `openWithPick` and `onOutsideFiles`.

The sidecar's `Session` interface lets `setMode`, `setModel` and `setEffort` answer
`{ queued: boolean } | void`; `server.ts` answers `{ queued: true }` when the backend says so and
`{ queued: false }` otherwise (the default agent's backend answers nothing until lane A).

### Stubs and wires

| Module | Stub until its lane | Wired by this task |
| --- | --- | --- |
| `chat/slashMatch.ts` | today's prefix filter, `more: 0` | `Composer.tsx` lists `slashMatches(…).shown` |
| `chat/modelCache.ts` | keeps nothing, `lastModels` answers `null` | `ChatView.tsx` passes `lastModels(key)` when the session has no list, and calls `rememberModels` on each `models` event; key `<agent id or "default">:<profile id or "inherit">` |
| `chat/treeDrop.ts` | `useTreeDrop` does nothing | `Composer.tsx` calls it with `onAttach(paths)` = the attach path of a dropped system file and `onInsert(text)` = insert at the caret and move the caret after it |
| `workspace/panes/PaneDividers.tsx` | `paneColumns` answers today's equal columns, `PaneDividers` renders nothing | `Workspace.tsx` sets the grid's columns from `paneColumns(sizes)` and renders `PaneDividers` after the panes with `onResize` dispatching the store's `resizePanes` |
| `workspace/outside.ts` | `startOutsideOpen` does nothing and returns a no-op | `Workspace.tsx` starts it once with `show(file)` (opens a `ViewerFile` in the focused pane as `showFile` does) and `notice(text)` (the focused pane's notice) |
| `ui/openWith.ts` | `openWithChoices` answers `[]`, `canOpenWith` `false` | `ExplorerPanel.tsx` appends `openWithChoices(path)` after "Open in default app" |
| `workspace/toast/NoticeSlot.tsx` | renders nothing | `Workspace.tsx` renders it lazily with `onShow(sessionKey)` focusing the session's chat tab |
| `viewer/header/Header.tsx` | — | `ViewerView.tsx` passes the open file, so lane E adds its button inside the header |
| `outside.rs` | `record` keeps nothing, `take` and `paths_from_*` answer empty, `open_outside_with` `NOT_AVAILABLE` | `lib.rs` as above |
| `open_with.rs`, `peroun-winproc` `open_with` | `NOT_AVAILABLE`; the Windows function answers `Ok(false)` | the command |

`Workspace.tsx`'s `openFile` honours `pane`: the file opens in that pane (focused first); an
unknown pane id opens in the focused pane.

### Budgets

New budget files: `treeDrag` 3, `NoticeSlot` 2, `openWith` 2, `outside` 1 (KiB); raised: `notify`
1 → 2, `ExplorerPanel` 6 → 7, `SettingsView` 4 → 5. Every slot above that is lazy loads its chunk
only when used: `NoticeSlot` on its first notice, `outside` when idle after the first paint,
`treeDrag` on a press in the tree, `openWith` on a menu's first open.

## Interfaces

The spec's Interfaces section, verbatim, plus:

```ts
// app/ui/src/ui/windowCalls.ts
export function windowIsFocused(): Promise<boolean>;            // false on any error
export function windowSetBadge(count: number | undefined): Promise<void>;
export function windowSetTheme(theme: "light" | "dark" | null): Promise<void>;
// app/ui/src/api.ts
export const outsideFilesTake: () => Promise<string[]>;
export const viewerOpenOutside: (path: string) => Promise<ViewerFile>;
export const openWithPick: (path: string) => Promise<OpenWithOutcome>;
export function onOutsideFiles(cb: () => void): () => void;
// app/ui/src/workspace/store.ts
type WorkspaceAction = /* as today */ | { type: "resizePanes"; sizes: number[] };
```

```rust
// app/src-tauri/src/state.rs
impl AppState { pub fn outside(&self) -> &crate::outside::OutsideLog; }
```

## Tests

- `release_limits_match_the_spec` (Rust in `app/src-tauri/tests/release_interfaces.rs`, Vitest in
  `app/ui/tests/interfaces-9/limits.test.ts` and `sidecar/tests/limits-9.test.ts`): every constant
  of the spec's Limits table has its value.
- `window_calls_invoke_the_window_commands`: each call invokes its command with the main label and
  today's arguments (mocked `invoke`); `windowIsFocused` answers `false` when the call throws.
- `window_calls_leave_the_first_chunk`: no file under `app/ui/src` but `demo/` imports
  `@tauri-apps/api/window`.
- `new_commands_are_registered`, `new_wrappers_invoke_their_commands`: the three commands answer
  through `lib.rs`'s handler; each `api.ts` wrapper invokes its command with its arguments.
- `new_slots_are_lazy`: the initial code imports none of `treeDrag`, `NoticeSlot`, `openWith`,
  `outside`'s chunks statically (the module graph of `main.tsx`).
- `folder_entries_carry_repo`: `files_list_with` answers `repo: false` on every entry.
- `layout_reads_sizes_or_equal_weights`: a saved layout with sizes reads them back; one without
  reads 1 for each pane; `resizePanes` with the wrong count or a non-positive size changes nothing.
- `open_file_takes_a_pane`: `openFile(path, { pane })` dispatches the open into that pane.
- `set_option_answers_pass_through`: `session/setMode` answers `{ queued: true }` when the backend
  returns it and `{ queued: false }` for `void`.
- `task_info_defaults`: a task built from a `task_started` frame carries the four new fields'
  defaults.
- `moved_css_keeps_its_order`: in the demo's `chat` and `empty` scenes the computed styles of the
  composer, a tool card and the panes equal those before the move (a snapshot taken from the commit
  before this task).
- Per-lane stub tests, deleted by their lanes:
  `app/ui/tests/interfaces-9/lane-{a,b,c,d,e,f}.test.ts` (each stub answers as the table says),
  `app/src-tauri/tests/stubs_9_e.rs` (`outside` and `open_with` stubs).

## Steps

- [ ] Window calls; measure the first chunk; record it here.
- [ ] CSS moves; the style comparison.
- [ ] Types, constants, commands, stubs, wires, budgets; stub tests.
- [ ] `cargo xtask check`; commit `test(P9-T02)` then `feat(P9-T02)`.
