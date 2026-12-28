---
id: P9-S1
title: "Release 1.0 probe"
plan: plan-9-release-1-0
status: todo
depends_on: [P4-T36, P8-T26]
test_commit: null
feat_commit: null
---

# P9-S1: Release 1.0 probe

Lane 0, first. Plan: `docs/plans/plan-9-release-1-0.md`; spec
`docs/specs/2027-01-04-release-1-0.md`. Plan 9 leans on facts that decide the interfaces the blind
tests use: when the agent answers its first requests, how it names plugin commands, which task
frames it sends, which page policy the app framework serves, how the system hands files to Peroun,
and how much room the first chunk has. The design measured some of them once (the spec's Research);
this probe measures them again in its own scratch folders, checks the rest in isolation, makes the
synthetic fixtures the lanes share and applies its rulings.

**Files:** `docs/spikes/s12-release-1-0-probe.md` (S12, the next free spike number);
`fixtures/release-1-0/**`, each file described in `fixtures/release-1-0/README.md` with the
script that made it: `commands.json` (the agent's `supportedCommands` answer for a synthetic plugin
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
   documentation and the built bundle's files.
3. Nothing installed globally; scripts and their outputs stay under `/tmp/peroun-p9/` or
   `spike/p9/`.

## Checklist

### M1: room in the first chunk

Build the UI on `lane/p4b-int` and measure the first chunk by the gate's measure (gzip -9, the
initial references of `dist/index.html`); then, in a scratch copy, replace `theme.ts`'s and
`notify.ts`'s window calls by `invoke("plugin:window|set_theme" …)`, `is_focused` and
`set_badge_count` with the main window's label, build and measure again. Record both, the freed
bytes, and whether the lanes' allowances (plan: 2,100 B in all) plus 256 B fit; if not, measure the
Markdown syntax extensions loaded after the first paint and name the move.

### M2: lazy chunks

Every chunk the plan budgets (the plan's Global Constraints list), its size today and its budget;
confirm or amend each new budget.

### E1: the agent's answers before the first turn

The installed agent through the agent library, an input stream that never yields, the fake model
service: `supportedModels`, `supportedCommands`, `getSettings`, then `setPermissionMode("plan")`,
`setModel(<a listed value>)` and `applyFlagSettings({ effortLevel: "low" })` before any prompt, with
the time of each answer, for: no hooks; a session-start hook that sleeps 6 s; one that sleeps 40 s
(past the host's 30 s limit); a tool server that never answers. Record whether the init frame comes
before the first prompt (the design saw it does not) and whether the three settings calls take
effect on the first turn (the init frame's mode and model, the applied effort). Rule
`SETTINGS_LATE_MS` and the order in which P9-T03 applies pending options.

### E2: command names

With a synthetic plugin installed under the case's config folder (a marketplace made by
`scripts/make-marketplace.mjs`, as Plan 3's probe did), record `supportedCommands` and the init
frame's `slash_commands`: the plugin command's and skill's names (the design expects
`demo-tools:draft-notes`), built-ins, and any other form. Write `commands.json`.

### E3: task frames

With the fake model service scripting the tool calls: a background shell (`Bash` with
`run_in_background`), a subagent (the agent's subagent tool), a monitor and a workflow where the
installed agent offers those tools; record each `task_started`, `task_progress`, `task_updated` and
`task_notification` frame with its `task_type`, `workflow_name`, `ambient`, `parent_task_id` and
`is_backgrounded`. Types the installed agent does not offer are written from the library's
documented fields (`sdk.d.ts`), marked so in the README. Write `task-frames.json`.

### E4: the served page policy

A test under `spike/p9/` with the framework's `test` feature and the app's real context: read the
policy the asset resolver serves for `index.html` (`AssetResolver::get(…).csp_header`) with today's
config and with `"dangerousDisableAssetCspModification": ["style-src"]`; record both and whether
`style-src` holds a nonce. Rule whether P9-T13's `page_policy_keeps_inline_styles` reads the asset
resolver (preferred) or the config and the built page.

### E5: notifications on macOS

From `mac-notification-sys` 0.6.16's source as locked: the delegate's methods, whether any answers
"present while frontmost", and what `set_application` does on a second call. Record the Windows and
Linux behaviour for an app in front from the libraries' documentation. Rows for the owner in
P2-T16.

### E6: files handed to the app

From the framework's and the single-instance plugin's source as locked: the form of
`RunEvent::Opened` URLs (spaces, non-ASCII, several files), the argument list a second launch
passes (program first or not, on each system), and whether the first launch's arguments include
macOS's process serial number. From the bundler's templates: the macOS `CFBundleDocumentTypes` and
`LSHandlerRank` that `fileAssociations` with role `Viewer` and rank `Alternate` writes, the Windows
installer's "Open with" registry entries, and the Linux desktop file's `Exec` line (whether it
carries `%F`; if not, rule a desktop template in `bundle.linux.deb.desktopTemplate`). Check by
building the bundle's metadata only (`tauri bundle` config output or the generated `Info.plist`),
never running the app.

### E7: window and dialog capabilities

Whether `core:default` grants `is_focused`, and which permissions `ui/windowCalls.ts`'s three calls
and the macOS applications picker need; rule the capability file's lines for P9-T02.

### E8: drags in the webview

From the framework's documentation and source: what the window's native drop handler
(`dragDropEnabled`, on by default) does to the webview's own drag events on macOS, Windows and
Linux. Rule the pointer-driven tree drag (the spec's choice) or amend it.

### E9: rows for a real desktop

Every check that needs a real window or the owner's machine, as rows of P2-T16's "Release 1.0" list:
the pills on a slow start, the find bar, files from outside through the file manager and
`open -a`, "Open with…", notifications in front and behind, dividers, tree drags.

## Steps

- [ ] M1, M2.
- [ ] E1 to E3 with the agent in temporary homes; the fixtures.
- [ ] E4 to E8 from tests, source and documentation.
- [ ] The spike document; the rulings into the spec, the plan and the task files; P2-T16 rows.
- [ ] `cargo xtask tasks`, `cargo xtask check --fast`; commit `docs(P9-S1): …` and
  `test(P9-S1): fixtures …`.
