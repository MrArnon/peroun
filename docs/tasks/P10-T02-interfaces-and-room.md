---
id: P10-T02
title: "Interfaces and room"
plan: plan-10-release-1-1
status: done
depends_on: [P10-S1]
test_commit: c7366a83
feat_commit: 25ac74be
---

# P10-T02: Interfaces and room

Lane 0, after P10-S1, on `lane/p10-int` made from `lane/p10-design`
after P10-S1. Plan: `docs/plans/plan-10-release-1-1.md`;
spec `docs/specs/2027-01-05-release-1-1.md` (Interfaces, Limits, Budgets). Every entry point another
lane calls exists after this task, as a type, a constant, a registered command with a stub, a wired
call or a registry, so the lanes start at once and the blind test authors have what they test
against. It also moves the diff rules out of `App.css`, makes the shared consent module and the
manifests' changes, and switches the real Trash tests on where they may run. Behaviour does not
change: every stub answers what the app does today. It spends at most 200 B of the first chunk.

## Files

- Create: `crates/peroun-git/src/{stage,step,commit,branch,sync,state}.rs` (types, constants and
  stubs of the plain functions of the spec's Amendments from the design review, 8),
  `crates/peroun-edit/src/files.rs` (types, constants and stubs), `app/src-tauri/src/editor/{scm,
  files,consent}.rs` (`consent.rs` real), `app/src-tauri/src/agents/signin.rs` (stubs),
  `sidecar/src/acp/account.ts` (stubs), `app/ui/src/{terminalTargets.ts,workspace/repoSignal.ts,
  workspace/mcpWatch.ts,agents/authSeen.ts,ui/diff.css}`, the budget files of the spec's Budgets
  table that do not exist (`SourceControl` 8, `FileActions` 4, `mcpRecheck` 2), and the tests below
- Modify: `crates/peroun-git/src/{lib,changes}.rs` (modules; `Hunk.id`), `crates/peroun-edit/src/
  lib.rs`, `crates/peroun-git/Cargo.toml` (`process-wrap` 11.1.0 as `peroun-lsp` has it),
  `crates/peroun-edit/Cargo.toml` (`trash` as P10-S1 E1 ruled; `libc`, `windows-sys` from the lock),
  `Cargo.lock`, `THIRD_PARTY_NOTICES.md` and the licence lists if the gate asks, `app/src-tauri/src/
  {lib,state,menu,pty}.rs` (registrations, the menu item, `PtyInfo.quoting` = `"posix"`),
  `app/src-tauri/src/editor/mod.rs`, `app/src-tauri/src/agents/mod.rs`, `app/src-tauri/src/agent/
  host.rs` (`agent_request` `pub(crate)` with an `extra` parameter; `args` and `env` removed from
  `authRequired` events on their way to the page, kept in the record; spec, Amendments from the
  design review, A27, A31), `app/src-tauri/src/agents/settings.rs` (the same removal from
  `agents_describe` answers), `sidecar/src/{protocol,server}.ts`
  (fields, routes), `sidecar/src/acp/decode-common.ts` (the new fields' defaults only),
  `app/ui/src/{api,agent-types,releaseLimits,keyboard,main}.ts(x)`, `app/ui/src/editor/{editorApi,
  dirty}.ts`, `app/ui/src/agents/agentsApi.ts`, `app/ui/src/App.css` (the diff rules out),
  `app/ui/src/App.tsx` (imports `ui/diff.css`),
  `app/ui/src/workspace/{Workspace.tsx,store.ts}`, `app/ui/src/editor/types.ts`,
  `app/ui/src/viewer/ViewerView.tsx` (`onRetargetTab`), `app/ui/src/chat/{ChatView,MessageList}.tsx`
  (the sign-in card's terminal call), new `app/ui/src/workspace/terminalOpener.ts`,
  `app/ui/src/TerminalTab.tsx` (`releaseTerminal`
  stub), `app/ui/src/explorer/{ExplorerPanel.tsx,ExplorerSlot.tsx,useFolders.ts}`,
  `app/ui/src/workspace/treeDrag/treeDrag.ts` (the terminal kind), `app/ui/src/changes/
  {ChangesSlot,types}.ts(x)` (`onOpenTerminal`), `xtask/src/docker.rs` and
  `.github/workflows/ci.yml` (`PEROUN_SYSTEM_TRASH_TESTS=1`), `xtask/src/check.rs` (the agent
  tests' check), `crates/peroun-test-tools/src/lib.rs`, new stubs `app/src-tauri/src/
  session_folders.rs`, `crates/peroun-test-tools/src/agent_env.rs` and `xtask/src/agent_tests.rs`,
  `crates/peroun-paths/src/lib.rs` and `sidecar/src/claude/env.ts` (`PEROUN_TERMINAL_TAB`),
  `sidecar/src/acp/limits.ts` (`PEROUN_SESSION`), lane M's and lane N's entry points (below),
  and the raised budget files
  (`ExplorerPanel` 8, `AgentSettings` 6, `SignInCard` 3, `terminalAttach` 3)

## Behaviour

### Room

Record the first chunk by the gate's measure after the wires, here, beside P10-S1 M1's scratch
measure; the lanes' allowances (spec, Budgets) count from it. More than 200 B is reported before
the lanes start.

### The diff rules, byte for byte

The `.diff`, `.diff-path`, `.diff-line`, `.diff-plain .diff-line`, `.diff-gutter`, `.diff-add`,
`.diff-del` and `.diff-line mark*` rules move out of `App.css`, in order and unchanged, into
`app/ui/src/ui/diff.css`, which `App.tsx` imports right after `App.css`, so equal specificity keeps
its order. The test below compares computed styles.

### Types, constants, commands

As the spec's Interfaces section gives them: every IPC command registered in `lib.rs`, each
answering `NOT_AVAILABLE` through its module's stub; every wrapper in `api.ts`,
`editor/editorApi.ts` and `agents/agentsApi.ts`; every constant of the Limits table in its named
home with its value; `Hunk.id` computed for real in `changes.rs` (the first 16 hex of SHA-256 over
the file header without its `index` line and the hunk's raw lines,
"\ No newline at end of file" included, as the spec's Amendments from the design review, 2, say) and
answered by `git_file_diff` and
`git_file_diff_side`. One function, `side_diff_raw(git, top, path, side)` in `status.rs`, gives
both answers and lane A's steps their diff: it runs in the repository's top folder with `-c
diff.noprefix=false -c diff.mnemonicPrefix=false --src-prefix=a/ --dst-prefix=b/ --no-relative`
and keeps git's raw bytes, from which the id is computed; the text shown is decoded from them as
today (spec, Amendments from the design review, A54); `AuthMethod.args` (`[]`) and `.env` (`{}`), `AgentDescription.authStatus`
and `.logout` (`false`) decoded as defaults; `PtyInfo.quoting` `"posix"` and a stub
`quoting_for(program, os, runs)` in `pty.rs` answering `posix`, `PtyHub::open_session` and
`open_command` taking `runs: Runs` (`Shell` or `Agent`: a resumed session, a sign-in terminal);
the sidecar's
`agent/authStatus` (answers `{ state: "notDeclared", account: null }`), `agent/signIn` (an error
"not available") and `agent/logout` (`{ supported: false }`) routed to `acp/account.ts`.

### Where the new wrappers and constants go

The git wrappers go in `app/ui/src/changes/scmApi.ts`, the folder-state one in
`app/ui/src/workspace/sessionFoldersApi.ts`, the sign-in and notify-hook ones in
`app/ui/src/agents/agentsApi.ts`; `api.ts` gains types only (spec, Budgets, "Room first"). Constants
go beside the lazy code that reads them; only those the first chunk reads go to `releaseLimits.ts`.
`GitStep.failed` carries `code` (spec, Amendments from the design review, 4). Each new crate in a
manifest is named by its stub (`use trash as _;` and the like, as `peroun-git/src/lib.rs` does for
`serde_json`), so `cargo machete` passes.

### The context menu's items

`explorer/ContextMenu.tsx`'s `MenuChoice` gains `hint?: string` (shown at the item's end) and
`disabled?: string` (the reason, as `aria-disabled` with that description); its props freeze after
this task, so lane B imports them while lane D owns the file.

### Real pieces, frozen after this task

- `editor/consent.rs`: the `EditConsent` trait, `NativeConsent` (the core's `rfd` dialogs as
  `config/consent.rs` makes them, "Cancel" first, on the main thread), `FakeConsent`
  (`answering(yes)`, `asked()`), and the texts: `delete_text` and `discard_text` with the spec's
  wording (Sections 5.1 and 7.1), names marked as `config/confirm.rs` marks them, at most
  `MAX_SHOWN_NAMES` then "and N more", `None` past `confirm_fits`; `confirm_run` shows the title
  and text it is given (lane F builds them).
- `workspace/store.ts`: `retargetViewer { from, to, tab? }`: a viewer tab whose path is `from`, or
  under `from` as a folder, takes the path with `from` replaced by `to` and the matching tab id,
  in every pane, keeping its mode, line and order; with `tab`, only that tab; a clean tab already
  on the new path closes. `editor/dirty.ts`: `move(from, to)`, called **before** the retarget,
  moves the dirty mark, the handle and any parked state, and records a pending move (2 s) so an
  editor that unmounts afterwards parks under the new path, marked moved, with a handle that
  refuses to save until the new editor takes it (spec, Amendments from the design review, A15).
  `EditorProps` gains `onRetargetTab(from, to)`, passed through `viewer/ViewerView.tsx` from
  `Workspace.tsx` (`dirty.move`, then `retargetViewer { tab }`). The explorer slot's `onRetarget`
  runs the same order.
- `workspace/repoSignal.ts`: `repoChanged(root)` calls every listener of that root and of any root
  inside it or holding it; `onRepoChanged(root, cb)` answers a remover. `useFolders.ts` refreshes
  its root's status on it.
- `terminalTargets.ts`: `registerTerminalTarget(el, onInsert)` (answers a remover) and
  `terminalTargetsNow()`; `ExplorerPanel.tsx`'s `dropTargets` appends them as
  `{ kind: "terminal", el, onInsert }`, and `treeDrag.ts` shows "Insert path" over one and calls
  `onInsert(path)` on drop.
- `workspace/mcpWatch.ts`: the marker's map moved out of `Workspace.tsx` with today's behaviour,
  behind the API lane J grows (P10-T16's Interfaces): `setFromReady(key, cwd, rows)` and
  `setFromStatus(key, cwd, rows)` (both overwrite, as today), `dropSession(key)`, `problemCount()`,
  `problems()` (names and statuses only until lane J), `subscribe`. `Workspace.tsx` calls
  `setFromReady` on a `ready` event, `dropSession` on `closed`, `setFromStatus` from the
  extensions slot's `onLiveStatus`, and reads `problemCount()` for the marker.
- `keyboard.ts` and `menu.rs`: `saveAs` (⇧⌘S on macOS, Ctrl+Shift+S elsewhere; File → Save As…),
  dispatched to the focused editor's `EditorHandle.saveAs?.()`, which `dirty.ts`'s type gains.

### Stubs and wires

| Module | Stub until its lane | Wired by this task |
| --- | --- | --- |
| `peroun-git` `stage`, `step`, `commit`, `branch`; `editor/scm.rs` | every function answers `GitError::Failed("not available")`, every command `NOT_AVAILABLE` | `lib.rs` |
| `peroun-edit` `files.rs`; `editor/files.rs`; `editor_save_as` in `editor/save.rs` | `NOT_AVAILABLE`; `SystemTrash` answers `NoTrash` | `lib.rs` |
| `agents/signin.rs`; `sidecar/src/acp/account.ts` | `NOT_AVAILABLE`; the answers above | `lib.rs`, `server.ts` |
| `agents/authSeen.ts` | `noteAuth` keeps nothing; `seenState` answers `"notChecked"` | `Workspace.tsx` calls `noteAuth(agentId, event)` for every agent event of a session with an agent id |
| `TerminalTab.tsx` `releaseTerminal(ptyId)` | does nothing | `Workspace.tsx` calls it when a terminal tab closes |
| the explorer slot's `onRetarget(from, to)` | — (real) | `Workspace.tsx`: `dirty.move`, then `retargetViewer` |
| the Changes slot's `onOpenTerminal(cwd)` | — (real) | `Workspace.tsx`: its `openShell(cwd)` |
| `workspace/terminalOpener.ts` (`TerminalOpener` context) | — (real) | `Workspace.tsx` provides `{ open(ptyId, title) }` (its `openCommandTerminal`, focused) |
| the sign-in card's terminal call | — (real) | moved into the card (P1): `ChatView.tsx` passes its session key as `session`, `MessageList.tsx` passes it to `SignInSlot`; the card calls `onSignInTerminal(methodId)` when given, else `agentSignInTerminal(session, methodId)`, and opens the tab through `TerminalOpener` |

### Lane L's entry points and the Linux volume's cap

- `session_folders_state()` (no arguments; the core reads its index) registered in `lib.rs` over a
  stub
  `app/src-tauri/src/session_folders.rs` that answers `"known"` for every folder (so the list groups
  as today), beside a stub `session_folders_state_with(cwds, known, temp_roots, exists)` (P10-T18's
  seam, answering the same), with the wrapper `sessionFoldersState` in `workspace/sessionFoldersApi.ts`;
  `SESSION_FOLDERS_MAX` 2,000 and
  `HIDDEN_SESSIONS_MAX` 5,000.
- `crates/peroun-test-tools/src/lib.rs` declares `agent_env` (stubs `isolated_agent_env(root)` and
  `isolated_agent_env_in(root, real_home, real_agent_dir)` answering an empty list), and
  `xtask/src/check.rs` runs `agent_tests::check()` (a stub that
  passes) after the references check, so lane L fills both without touching a frozen file.
- `xtask/src/docker.rs` sets `PEROUN_LINUX_GATE=1` in the container (the cross-device test's
  switch, spec A17), and before a Linux gate run, when the `peroun-linux-target` volume holds more
  than `LINUX_TARGET_VOLUME_MAX` (40 GB, read with `docker system df -v`), the gate removes the
  volume and says "The Linux build volume passed 40 GB; starting a cold build". Tested with the
  command runner faked.

### Lane M's entry points

- A new crate `crates/peroun-notify` (binary `peroun-notify` and a library with the line format and
  the limits), its stub binary exiting 0; the bundle's helper list and the dev lookup beside
  `peroun-key` (`profiles.rs`' rule) name it.
- `PtyHub::open` (`app/src-tauri/src/pty.rs`) sets `PEROUN_TERMINAL_TAB` to the id it just made
  in every pty's environment: shell, resumed session and command terminal (real). The name joins
  `peroun_paths::NESTED_SESSION_VARS` and its mirror in `sidecar/src/claude/env.ts`, so an
  inherited value never reaches the core's other children. Tests: `every_pty_gets_its_tab_id`
  (all three kinds, each its own id) and `children_of_the_core_never_inherit_the_tab_id`.
- `agentEnv` (`sidecar/src/acp/limits.ts`, which both backends call) ends by setting
  `PEROUN_SESSION=1`, so every agent the sidecar starts carries it, and its hooks with it;
  `PtyHub::open` removes an inherited `PEROUN_SESSION` from each pty (real). Tests:
  `agents_from_the_sidecar_carry_the_session_marker` (sidecar, both backends) and
  `ptys_never_carry_the_session_marker`.
- Stubs: `app/src-tauri/src/notify_channel.rs` (`start` does nothing),
  `app/src-tauri/src/config/notify_hooks.rs` (`notify_hooks_preview`, `notify_hooks_apply`,
  `notify_hooks_state` and `notify_others_set(on)` registered, answering `NOT_AVAILABLE`),
  `app/ui/src/workspace/terminalNotify.ts` (lazy; `start`
  returns a no-op) and `app/ui/src/workspace/TerminalNotifySettings.tsx` (lazy; renders nothing).
- Core wire (real; `lib.rs` and `state.rs` freeze after this task): `AppState` holds
  `notify_others: Arc<AtomicBool>`, loaded from `notify.json` in the config folder (`{ "others":
  bool }`, absent or unreadable is off; lane M's `notify_others_set` writes it); `setup` spawns a
  thread, as `start_viewer_threads` does, that calls `notify_channel::start(data_dir, known_tab,
  others, emit)` with `known_tab` asking `PtyHub` for the id and `emit` sending
  `terminal-attention { tab, kind }` to the window. Tests: `the_others_flag_is_read_at_start`
  (absent, unreadable, on), `the_channel_starts_off_the_start_up_path`.
- Wires: `Workspace.tsx` loads `terminalNotify.ts` after the first paint and handles the store's
  `terminalAttention { tab, kind }` action (real: the tab's marker, the status bar's counts, cleared
  when the tab is shown); `SettingsView.tsx` renders `TerminalNotifySettings` in its Notifications
  group; the `terminalNotify` budget file (2 KiB).

### Lane N's entry points

Spec, Amendments from the design review, "The default agent's sign-in (item 20)", A59 to A71.

- Commands: the six `account_*` of the spec's IPC table registered over stubs in a new
  `app/src-tauri/src/agents/account.rs` (`account_auth_status` answers `notChecked`,
  `account_sign_in_choices` an empty list, the others `NOT_AVAILABLE`); the `account-sign-in`
  event's name; the types in `agent-types.ts`; the wrappers in a new lazy
  `app/ui/src/profiles/accountApi.ts`.
- `ProfileKind::Account { sign_in: AccountSignIn }` (`Subscription` or `Organization`) in
  `profiles.rs`, decoded and listed, with `ProfileStore::save` refusing it until lane N ("This
  kind of connection is not available yet"); `ProfileStore::config_dir_for(id) -> Option<PathBuf>`
  answering `None` for every kind.
- Wires (real, `None` today): both `settings_for_start` callers in `ipc.rs` (a session's start and
  its resume) pass `config_dir_for(id)` on, the start as the sidecar's new `configDir` session
  parameter (`protocol.ts`; the claude backend sets `CLAUDE_CONFIG_DIR` from it through
  `childEnv`'s `extra`), the resume into `resume_spec`'s environment.
- The session index and its watcher take a list of roots (`AppState::new(db_path, roots)`), each
  session recorded with the connection whose root holds it (`"inherit"` for the owner's own);
  `lib.rs` builds the list from the owner's `projects` folder and `ProfileStore::account_roots()`
  (stub: empty), and saving a connection calls `AppState::add_root` with its answer again.
- The claude backend asks `accountSignal(event, connection)` in a new
  `sidecar/src/claude/accountSignal.ts` (stub: `null`) on each SDK error and, on an answer,
  emits `authRequired { methods: [], account }`; `authRequired` gains `account?: string` in
  `protocol.ts` and `agent-types.ts`.
- `profiles_default_get` (stub: `"inherit"`) and `profiles_default_set` (stub: `NOT_AVAILABLE`)
  registered; the card's `account` branch gets `onSignedIn` from `ChatView.tsx` (real): the
  session starts again and the prompts it returned unsent are sent, in order (A69).
- Slots: a new lazy `app/ui/src/profiles/AccountSignIn.tsx` (stub: renders nothing), rendered by
  `SignInCard.tsx` when the event carries `account` (in place of its method list; lane G keeps the
  branch) and by `ProfilesPanel.tsx` on the "Use my settings" row and each account row; the
  budget files `AccountSignIn` (4 KiB) and `ProfileForm` (4 KiB, from 3).
- Tests: `account_kind_is_refused_until_its_lane`, `config_dir_reaches_start_and_resume` (a
  `ProfileStore` fake answering a folder: the sidecar's start parameters and the resume
  environment carry it), `the_index_reads_every_root` (two roots, each session's connection),
  `account_events_reach_the_card` (an `authRequired` with `account` renders the slot, not the
  method list).

### The real Trash tests' switch

`xtask/src/docker.rs` sets `PEROUN_SYSTEM_TRASH_TESTS=1` for the Linux gate's container, and
`.github/workflows/ci.yml` for the quality gate step on every hosted runner; `cargo xtask check` on
a desk never sets it.

## Interfaces

The spec's Interfaces section, which this file matches. Copied for the stub tests:

```ts
export function registerTerminalTarget(el: HTMLElement, onInsert: (text: string) => void): () => void;
export function terminalTargetsNow(): { el: HTMLElement; onInsert: (text: string) => void }[];
export function repoChanged(root: string): void;
export function onRepoChanged(root: string, cb: () => void): () => void;
export function noteAuth(agentId: string, event: AgentEvent): void;
export function seenState(agentId: string): "signedIn" | "notSignedIn" | "signedOut" | "notChecked";
export function releaseTerminal(ptyId: string): void;
export function move(from: string, to: string): void;                    // editor/dirty.ts
```

## Tests

- `release_limits_match_the_spec` (Rust in `app/src-tauri/tests/release_1_1_interfaces.rs`, Vitest
  in `app/ui/tests/interfaces-10/limits.test.ts` and `sidecar/tests/limits-10.test.ts`).
- `new_commands_are_registered`, `new_wrappers_invoke_their_commands` (each with its arguments).
- `hunks_carry_an_id`: two equal hunks have equal ids, one changed line changes it; both diff
  answers carry it.
- `retarget_moves_tabs_by_file_and_folder`, `dirty_move_keeps_text_and_parked_state`,
  `a_mounted_editor_keeps_unsaved_text_across_a_retarget` (a fake editor that parks on unmount and
  unparks on mount, driven through the explorer slot's `onRetarget` as `Workspace.tsx` wires it:
  the text is under the new path, nothing under the old, and the parked handle refuses to save),
  `save_as_retargets_one_tab_through_the_props`.
- `repo_signal_reaches_its_listeners` (nested and holding roots too),
  `terminal_targets_register_and_leave`, `tree_drag_offers_insert_path_over_a_terminal`.
- `consent_texts_mark_hidden_characters`, `discard_text_names_ten_then_more` (10 and 11 names),
  `delete_text_counts_to_the_cap` (9,999, 10,000 and capped).
- `mcp_rows_moved_unchanged`: the marker's count over the same events as on `main`.
- `auth_fields_default`, `save_as_reaches_the_focused_editor`,
  `system_trash_switch_is_set_where_it_runs`
  (xtask: the container's and the hosted gate's environments hold it; the desk gate does not).
- `linux_volume_is_capped` (xtask: 40 GB keeps the volume, one byte more removes it, with a faked
  `docker` runner).
- `moved_diff_css_keeps_its_order`: in the demo's `chat` and `changes` scenes the computed styles
  of a diff and its lines equal those before the move.
- `new_slots_are_lazy`: the initial code imports none of `SourceControl`, `FileActions`,
  `mcpRecheck` statically.
- Per-lane stub tests, deleted by their lanes: `app/ui/tests/interfaces-10/lane-{b,d,e,g,n}.test.ts`,
  `app/src-tauri/tests/stubs_10_{a,c,f,n}.rs`, `sidecar/tests/stubs-10.test.ts`.

## Record

- **Room.** By the gate's measure (`xtask::budget`'s encoder): the first chunk at the base
  (`e9dc299d`) is 172,851 B; with only the Markdown syntax moved after the first paint, 166,677 B
  (the move frees 6,174 B); with this task's wires, 167,494 B, so the wires cost 817 B of their
  900 B (the sign-in card's terminal call moved into the card, P1; the clean start-again after a
  first sign-in and the listener's unmount guard, 23 B). The cap of 173,610 B leaves 6,116 B;
  after the lanes' allowances (770 B), 5,346 B of reserve. The initial CSS is 10,386 B with the
  moved diff rules. The `markdownGfm` chunk is 6.8 KiB of 8.

## Steps

- [ ] Types, constants, commands, stubs, registries, wires, consent, the CSS move, manifests,
  budgets, the switch; measure the first chunk; record it here.
- [ ] `cargo xtask check`; commit `test(P10-T02)` then `feat(P10-T02)`.

## From P10-S1

P10-S1's rulings (spec, Amendments from P10-S1) hold over the passages above.

- **Room (P1).** The first chunk at `9310764b` is 172,851 B by the gate's measure. This task loads
  `markdownGfm.ts` after the first paint (replies shown before it parse again when it lands, through
  a store the `MarkdownText` component subscribes to), spends at most 800 B on its wires, and records
  its measure (P10-S1's prototype: 167,338 B with the move).
- **Budget files (P2).** New: `ContextMenu` 2, `agentsApi` 1, `markdownGfm` 8, `targetLink` 3,
  `turnFold` 2, `otherFolders` 3 (KiB); `dirty` from 1 to 2.
- **`peroun-edit`'s manifest (P3).** `trash = "5.4.2"` with its default features; seven crates join
  the lock, all on the allowlist (`cargo deny check licenses` passed in P10-S1's scratch crate).
