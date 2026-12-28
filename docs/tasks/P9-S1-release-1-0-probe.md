---
id: P9-S1
title: "Release 1.0 probe"
plan: plan-9-release-1-0
status: done
depends_on: [P4-T36, P8-T26]
test_commit: a5d21f675f9fc5d824382d17be1c09931f5b2d25
feat_commit: 526c99e79a87766c28629fc1fcc8cdff23aab798
---

# P9-S1: Release 1.0 probe

Lane 0, first, on `main` at `26bf67d5`. Plan: `docs/plans/plan-9-release-1-0.md`; spec
`docs/specs/2027-01-04-release-1-0.md`. Plan 9 leans on facts that decide the interfaces the blind
tests use: when the agent answers its first requests and how a message sent meanwhile is ordered,
how it names plugin commands, which task frames it sends, which page policy the app framework
serves, how the system hands files to Peroun and in what order, what the installers write, and how
much room the first chunk has. The design measured some of them once (the spec's Research); this
probe measures them again in its own scratch folders, checks the rest in isolation, makes the
synthetic fixtures the lanes share and applies its rulings.

**Files:** `docs/spikes/s12-release-1-0-probe.md` (S12, the next free spike number);
`fixtures/release-1-0/**`, each file described in `fixtures/release-1-0/README.md` with the script
that made it: `commands.json` (the agent's `supportedCommands` answer for a synthetic plugin
`demo-tools` with a command `draft-notes` and a skill `tidy`, beside the built-ins, descriptions
made synthetic), `task-frames.json` (task frames of every type, every text made synthetic),
`start-timings.json` (E1's table); scratch under `spike/p9/` (ignored) or `/tmp/peroun-p9/`; with
the rulings, the spec's "Amendments from P9-S1", the plan and the task files they touch; the rows
that need a real desktop in `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`.

## Rules

1. Plan 8's P8-S1 Rules 1 to 6 hold unchanged: synthetic content only, measurements first, the
   owner's configuration never read or written (every process with `HOME`, `CLAUDE_CONFIG_DIR`,
   the `XDG_*` folders, `APPDATA`, `LOCALAPPDATA` and `USERPROFILE` under `/tmp/peroun-p9/<case>`,
   deleted after; the names-only evidence check before and after), no model or account reached
   (the fake model service on `127.0.0.1`, a made-up key, the agent's traffic switches off), the
   installed agent only, the versions recorded.
2. Nothing is shown on the owner's desktop: no notification is sent, no dialog opened, no
   application started (`open` is never run), no app window, no visible browser, no built app
   binary run. E4 runs as a test of the framework's mock runtime; E5 to E8 are read from source,
   documentation and the bundler's generated files.
3. Nothing installed globally; scripts and their outputs stay under `/tmp/peroun-p9/` or
   `spike/p9/`.
4. The installers' scripts are generated with the bundler's own commands into `target/` and read as
   text; no installer runs.

## Checklist

### M1: room in the first chunk

Build the UI on `main` and measure the first chunk and the `webview` chunk by the gate's measure
(the design measured 173,447 B and 1,186 B). Then, in a scratch copy, (a) replace `theme.ts`'s and
`notify.ts`'s window calls by direct `invoke` calls with the main window's label and measure (the
design: 170,119 B and 3,545 B), and (b) add P9-T02's stubs and wires as its task file describes them
(the `api.ts` wrappers, the Composer and Workspace wires, `slashMatch`, `modelCache`, `treeDrop`,
`paneColumns`, `signal.ts`, the lazy slots) and measure again. Record all four, P9-T02's own cost
and the room left under the cap (173,447 B) for the lanes' allowances (1,700 B in all); if they do
not fit, measure the Markdown syntax extensions loaded after the first paint and name the move.

### M2: lazy chunks

On build (b): every chunk the spec's Budgets table names, its size and its budget, `TasksPanel`,
`EditorView` and `editorLibrary` included; and every shared chunk the planned imports make (the
`ContextMenu` the link menu shares with `ExplorerPanel`, and any other). Confirm or amend each
budget, and name a budget for each shared chunk (measure + 512 B, rounded up to a KiB).

### E1: the agent's answers before the first turn

The installed agent through the agent library, an input stream the test controls, the fake model
service: `supportedModels`, `supportedCommands`, `getSettings`, then `setPermissionMode("plan")`,
`setModel(<a listed value>)` and `applyFlagSettings({ effortLevel: "low" })` before any prompt,
with the time of each answer, for: no hooks; a session-start hook that sleeps 6 s; one that sleeps
40 s (past the host's 30 s limit); a tool server that never answers. Then, during the 6 s hook,
`setPermissionMode("plan")` and a prompt pushed after it, recording the mode the first init frame
reports; and the same with the prompt pushed only after `setPermissionMode` resolved. Record whether
the init frame comes before the first prompt (the design saw it does not) and whether the three
settings calls take effect on the first turn. Rule `SETTINGS_LATE_MS` and the order in which P9-T03
applies pending options.

### E2: command names

With a synthetic plugin installed under the case's config folder (a marketplace made by
`scripts/make-marketplace.mjs`, as Plan 3's probe did), record `supportedCommands` and the init
frame's `slash_commands`: the plugin command's and skill's names (the design expects
`demo-tools:draft-notes`), built-ins, and any other form. Write `commands.json`.

### E3: task frames

With the fake model service scripting the tool calls: a background shell (`Bash` with
`run_in_background`), a background subagent and a foreground subagent (the agent's subagent tool,
with and without its background flag), a monitor and a workflow where the installed agent offers
those tools; record each `task_started`, `task_progress`, `task_updated` and `task_notification`
frame with its `task_type`, `workflow_name`, `ambient`, `parent_task_id` and `is_backgrounded`.
Types the installed agent does not offer are written from the library's documented fields
(`sdk.d.ts`), marked so in the README. Rule whether foreground subagents send frames (spec Decision
50). Write `task-frames.json`.

### E4: the served page policy

A test under `spike/p9/` with the framework's `test` feature and the app's real context: read the
policy the asset resolver serves for `index.html` (`AssetResolver::get(…).csp_header`) with today's
config and with `"dangerousDisableAssetCspModification": ["style-src"]`; record both and whether
`style-src` holds a nonce. Rule how P9-T13's `page_policy_keeps_inline_styles` reads it (the asset
resolver, preferred), and that P9-T16's headless checks serve that same string.

### E5: notifications on macOS

From `mac-notification-sys` 0.6.16's source and the notification plugin's, as locked: the delegate's
methods, whether any answers "present while frontmost", what `set_application` does on a second
call (the plugin calls it on every build), and how the send waits for delivery. Record the Windows
and Linux behaviour for an app in front from the libraries' documentation. If anything here explains
notifications lost while Peroun is behind, write it as a ruling that amends P9-T15's Cause and
Behaviour before lane F starts (spec Decision 51). Rows for the owner in P2-T16.

### E6: files handed to the app, and what the installers write

From the framework's and the single-instance plugin's source as locked: the form of
`RunEvent::Opened` URLs (spaces, non-ASCII, several files), whether it can arrive before `setup` on
a cold launch (the design assumes it can: `OutsideLog` is managed on the builder), the argument
list a second launch passes (program first or not, on each system), and whether the first launch's
arguments include macOS's process serial number. From the bundler (2.11.1) and its templates: the
macOS `CFBundleDocumentTypes`, `LSItemContentTypes` and `LSHandlerRank` that `fileAssociations`
with role `Viewer`, rank `Alternate` and content types `public.text` and `public.source-code`
writes; the Windows installer's stock association lines (`APP_ASSOCIATE`, the MSI's advertised
extension) and the hooks the NSIS installer and the WiX build accept (`installerHooks`,
`fragmentPaths`, `componentRefs`); the exact registry lines for `OpenWithProgids`,
`Applications\Peroun.exe\SupportedTypes` and a document class's `shell\open\command`; and the Linux
desktop file's `Exec` line (whether it carries `%F`; if not, rule a desktop template). Generate the
bundle's metadata and scripts into `target/` only, never run an installer or the app.

### E7: window and dialog capabilities

Whether `core:default` grants `is_focused`, and which permissions `ui/windowCalls.ts`'s three calls
need; rule the capability file's lines for P9-T02. The applications picker for "Open with…" runs in
the core through the dialog plugin's Rust side: confirm that it needs no capability and that no IPC
argument names an application.

### E8: drags in the webview

From the framework's documentation and source: what the window's native drop handler
(`dragDropEnabled`, on by default) does to the webview's own drag events on macOS, Windows and
Linux, and whether pointer events reach the page over a sandboxed frame. Rule the pointer-driven
tree drag (the spec's choice) or amend it.

### E9: rows for a real desktop

Every check that needs a real window or the owner's machine, as rows of P2-T16's "Release 1.0" list:
the pills on a slow start and a message sent right after a mode pick; the find bar; files from
outside through the file manager, `open -a` on a cold and a warm app, and a second launch; a
`.json` file's default app unchanged after installing on Windows and Linux; "Open with…" on macOS
and Windows (the Windows dialog in front and modal); notifications in front and behind; dividers;
tree drags; nested repositories' marks.

## Steps

- [x] M1, M2.
- [x] E1 to E3 with the agent in temporary homes; the fixtures.
- [x] E4 to E8 from tests, source, documentation and generated files.
- [x] The spike document; the rulings into the spec, the plan and the task files; P2-T16 rows.
- [x] `cargo xtask tasks`, `cargo xtask check --fast`; commit `docs(P9-S1): …` and
  `test(P9-S1): fixtures …`.
