---
id: P9-T14
title: "Open with"
plan: plan-9-release-1-0
status: todo
depends_on: [P9-T13]
test_commit: null
feat_commit: null
---

# P9-T14: Open with

Lane E, after P9-T13. Spec: Goal 10, Research R8, Design 10, Decisions 20 and 21. The owner: files
open in Peroun by default, with a right-click (or similar) to open them elsewhere, the system's
default app or a chosen native app; only what Peroun cannot show opens natively on its own.

## What exists

A click on a chat link opens Peroun's viewer, ⌘ or Ctrl held opens the system's app
(`FileLink.tsx`); kind `other` opens natively on its own (`Workspace.tsx:419`); the tree's menu and
the viewer header have "Open in default app" and "Show in folder". Missing: a right-click on links,
and a chosen app.

## Files

- Modify: `app/src-tauri/src/open_with.rs`, `crates/peroun-winproc/src/open_with.rs`,
  `app/ui/src/ui/openWith.ts`, `app/ui/src/chat/FileLink.tsx`, `app/ui/src/viewer/header/**`
- Create tests: `app/src-tauri/tests/open_with.rs`, `crates/peroun-winproc/tests/open_with.rs`,
  `app/ui/tests/p9-open-with/**`
- Changelog: `changelog.d/open-with.added.md`

## Behaviour

### The core

- `open_with_pick_with(chooser, viewer, known, path)`: the path must name a file that the viewer
  has granted or that lies inside a known folder (the rule `open_path` uses), else the refusal
  `open_path` gives; a folder is refused. Then `chooser.pick_and_open(file)`.
- macOS chooser: the dialog plugin's file picker, starting in `/Applications`, for application
  bundles (`app` packages), titled "Open with"; a cancel answers `Cancelled`; a pick runs
  `/usr/bin/open` with `mac_open_args(app, file)` = `["-a", <app>, "--", <file>]` as separate
  arguments, no shell, and answers `Opened` when it exits 0, else the error "Could not open the file
  with that app".
- Windows chooser: `peroun_winproc::open_with_dialog(file)` calls the shell's "Open with" dialog
  (`SHOpenWithDialog`, flags `OAIF_EXEC | OAIF_ALLOW_REGISTRATION`) with the file's plain path (no
  `\\?\`); `Ok(true)` → `Opened`, the dialog's cancel → `Cancelled`.
- Linux: `Unsupported`.

### The UI

- `canOpenWith()` is true on macOS and Windows (by `navigator.platform`, as `keyboard.ts` decides).
- `openWithChoices(path)` answers the "Open with…" menu choice (when `canOpenWith`), which calls
  `openWithPick` and gives a notice for an error; a cancel says nothing.
- A right-click on a chat file link, or the context-menu key or Shift+F10 on it, opens
  `explorer/ContextMenu` with: "Open in Peroun", "Open in the default app", the choices of
  `openWithChoices`, "Show in folder", "Copy path". The menu is labelled "File" and takes the
  arrows, Escape and Tab as the tree's menu does. The link's click and ⌘/Ctrl-click are unchanged.
- The viewer header gains "Open with…" beside "Open in default app" when `canOpenWith`.
- The tree's menu gets "Open with…" through the wire P9-T02 made.
- The menu code loads in the `openWith` chunk on the first right-click.

## Interfaces

```rust
// app/src-tauri/src/open_with.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
pub enum OpenWithOutcome { Opened, Cancelled, Unsupported }
pub trait Chooser { fn pick_and_open(&self, file: &Path) -> Result<OpenWithOutcome, String>; }
pub fn open_with_pick_with(chooser: &dyn Chooser, viewer: &ViewerState, known: &[PathBuf],
    path: &str) -> Result<OpenWithOutcome, String>;
pub fn mac_open_args(app: &Path, file: &Path) -> Vec<std::ffi::OsString>;
// crates/peroun-winproc/src/open_with.rs
#[cfg(windows)] pub fn open_with_dialog(file: &Path) -> std::io::Result<bool>;
#[cfg(windows)] pub fn open_with_info(file: &Path) -> (Vec<u16>, u32);   // the path and flags passed
```

```ts
// app/ui/src/ui/openWith.ts
export function canOpenWith(): boolean;
export function openWithChoices(path: string): MenuChoice[];
```

Tests use a fake `Chooser` and never show a dialog or start an application.

## Tests

- `open_with_refuses_paths_outside_the_grants`: a path neither granted nor in a known folder is
  refused before the chooser is asked; a folder is refused.
- `mac_open_args_have_no_shell`: the arguments are exactly `-a`, the app, `--`, the file, for paths
  with spaces, quotes and a leading `-`.
- `cancelled_pick_opens_nothing`: a fake chooser's `Cancelled` is answered, and the UI shows no
  notice.
- `linux_answers_unsupported` (Linux only): the chooser answers `Unsupported`.
- `link_menu_offers_the_choices`: a right-click on a resolved link opens the menu with the five
  choices in order on macOS, four on Linux; each calls its action.
- `link_menu_keys`: Shift+F10 opens it; arrows move; Escape closes and returns focus to the link.
- `tree_and_header_offer_open_with`: the tree's menu and the viewer header show "Open with…" where
  `canOpenWith`.
- `open_with_hidden_where_unsupported`: on Linux neither shows it.
- `open_with_dialog_gets_the_plain_path` (`#[cfg(windows)]`, hosted runner): `open_with_info` for a
  `\\?\C:\…` path passes the plain path and the two flags; the dialog itself is not shown.

## Steps

- [ ] Test author: the tests above; commit `test(P9-T14)`.
- [ ] Implementer until green; `cargo xtask check` and `cargo xtask windows-check`; `feat(P9-T14)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate, the Windows run, the `openWith`
  budget.
