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

Lane E, after P9-T13. Spec: Goal 10, Research R8, Design 10, Decisions 20, 21 and 39 to 41. The
owner: files open in Peroun by default, with a right-click (or similar) to open them elsewhere, the
system's default app or a chosen native app; only what Peroun cannot show opens natively on its own.

## What exists

A click on a chat link opens Peroun's viewer, ⌘ or Ctrl held opens the system's app
(`FileLink.tsx`); kind `other` opens natively on its own (`Workspace.tsx:419`); the tree's menu and
the viewer header have "Open in default app" and "Show in folder", which reach the file through a
viewer id (`throughViewer`, `viewer_open_default(id)`). `open_path` admits only the paths the link
resolver answered and reveals programs and aliases instead of opening them (`links.rs`,
`entry_facts`). Missing: a right-click on links, and a chosen app.

## Files

- Modify: `app/src-tauri/src/open_with.rs`, `crates/peroun-winproc/src/open_with.rs`,
  `app/ui/src/ui/openWith.ts`, `app/ui/src/chat/FileLink.tsx`, `app/ui/src/viewer/header/**`
- Create tests: `app/src-tauri/tests/open_with.rs`, `crates/peroun-winproc/tests/open_with.rs`,
  `app/ui/tests/p9-open-with/**`
- Changelog: `changelog.d/open-with.added.md`

## Behaviour

### The core

- `open_with_pick_with(chooser, viewer, id)`: the file is `viewer.granted_in(id)`'s (an unknown or
  expired id is refused as `viewer_open_default` refuses it); a folder, and a file `entry_facts`
  marks executable or an alias (a shortcut, a link file, a bundle), is refused with
  `PROGRAMS_REFUSED` ("Peroun does not open programs; use Show in folder") before the chooser is
  asked. No extension list applies. Then `chooser.pick_and_open(file)` with the canonical path.
- The command `open_with_pick(id)` builds the system's chooser in the core; no IPC argument carries
  an application, and no capability is added for it.
- macOS chooser: the dialog plugin's file picker (its Rust side), starting in `/Applications`, for
  application bundles (`app` packages), titled "Open with"; a cancel answers `Cancelled`; a pick
  runs `/usr/bin/open` with `mac_open_args(app, file)` = `["-a", <app>, <file>]` as separate
  arguments (the file absolute and canonical, so it cannot read as an option), no shell, and
  answers `Opened` when it exits 0, else the error "Could not open the file with that app".
- Windows chooser: `peroun_winproc::open_with_dialog(parent, file)` with the main window's handle
  as `parent`, on a thread of its own that calls `CoInitializeEx(COINIT_APARTMENTTHREADED)` first;
  it calls the shell's "Open with" dialog (`SHOpenWithDialog`, flags
  `OAIF_EXEC | OAIF_ALLOW_REGISTRATION`) with the file's plain path (no `\\?\`); `Ok(true)` →
  `Opened`, the dialog's cancel → `Cancelled`. `open_with_info(parent, file)` answers the parent,
  the path and the flags it would pass, for the runner test.
- Linux: `Unsupported`.

### The UI

- `canOpenWith()` is true on macOS and Windows (by `navigator.platform`, as `keyboard.ts` decides).
- `openWithChoices(id)` answers the "Open with…" menu choice (when `canOpenWith`); running it awaits
  `id()` (the caller's way to the viewer id, `throughViewer` for a path), calls `openWithPick`, and
  gives a notice for an error; a cancel says nothing.
- A right-click on a chat file link, or the context-menu key or Shift+F10 on it, opens
  `explorer/ContextMenu` with: "Open in Peroun", "Open in the default app", the choices of
  `openWithChoices`, "Show in folder", "Copy path". "Open in the default app" and "Open with…" reach
  the file through a viewer id, as the tree does. The menu is labelled "File" and takes the arrows,
  Escape and Tab as the tree's menu does. The link's click and ⌘/Ctrl-click are unchanged.
- The viewer header gains "Open with…" beside "Open in default app" when `canOpenWith`, with its
  own viewer id.
- The tree's menu gets "Open with…" through the wire P9-T02 made.
- The link menu's code loads in the `openWith` chunk on the first right-click.

## Interfaces

```rust
// app/src-tauri/src/open_with.rs
pub const PROGRAMS_REFUSED: &str = "Peroun does not open programs; use Show in folder";
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
pub enum OpenWithOutcome { Opened, Cancelled, Unsupported }
pub trait Chooser { fn pick_and_open(&self, file: &Path) -> Result<OpenWithOutcome, String>; }
pub fn open_with_pick_with(chooser: &dyn Chooser, viewer: &ViewerState, id: &str)
    -> Result<OpenWithOutcome, String>;
pub fn mac_open_args(app: &Path, file: &Path) -> Vec<std::ffi::OsString>;
// crates/peroun-winproc/src/open_with.rs
#[cfg(windows)] pub fn open_with_dialog(parent: isize, file: &Path) -> std::io::Result<bool>;
#[cfg(windows)] pub fn open_with_info(parent: isize, file: &Path) -> (isize, Vec<u16>, u32);
```

```ts
// app/ui/src/ui/openWith.ts
export function canOpenWith(): boolean;
export function openWithChoices(id: () => Promise<string>): MenuChoice[];
// app/ui/src/api.ts (P9-T02)
export const openWithPick: (id: string) => Promise<OpenWithOutcome>;
```

Tests use a fake `Chooser` and a viewer state with granted temporary files, and never show a dialog
or start an application.

## Tests

- `open_with_goes_by_viewer_id`: a granted id reaches the chooser with its canonical file; an
  unknown id is refused before it.
- `open_with_refuses_programs_and_aliases`: an executable file, a script with the executable bit,
  and an alias or link file (per `entry_facts` on each system) are refused with `PROGRAMS_REFUSED`;
  the chooser is never asked.
- `open_with_refuses_folders`.
- `mac_open_args_are_separate_and_absolute`: the arguments are exactly `-a`, the app, the file;
  the file argument is absolute, for paths with spaces, quotes and a name starting with `-`.
- `cancelled_pick_opens_nothing`: a fake chooser's `Cancelled` is answered, and the UI shows no
  notice.
- `linux_answers_unsupported` (Linux only): the chooser answers `Unsupported`.
- `link_menu_offers_the_choices`: a right-click on a resolved link opens the menu with the five
  choices in order on macOS, four on Linux; "Open with…" asks the viewer id first, then
  `openWithPick` with it.
- `link_menu_keys`: Shift+F10 opens it; arrows move; Escape closes and returns focus to the link.
- `tree_and_header_offer_open_with`: the tree's menu and the viewer header show "Open with…" where
  `canOpenWith`.
- `open_with_hidden_where_unsupported`: on Linux neither shows it.
- `open_with_dialog_gets_the_parent_and_plain_path` (`#[cfg(windows)]`, hosted runner):
  `open_with_info(0x1234, \\?\C:\…)` answers the parent, the plain path and the two flags; the
  dialog itself is not shown.

## Steps

- [ ] Test author: the tests above; commit `test(P9-T14)`.
- [ ] Implementer until green; `cargo xtask check` and `cargo xtask windows-check`; `feat(P9-T14)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate, the Windows run, the `openWith`
  budget.
