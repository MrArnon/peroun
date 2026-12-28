---
id: P9-T14
title: "Open with"
plan: plan-9-release-1-0
status: done
depends_on: [P9-T13]
test_commit: cfaeaced652f324b1a67a71cdad3162fd396582c
feat_commit: 290b5f53fab95fa5bfeb152d721326f9305c43b8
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
  asked. On macOS and Linux no extension list applies. Then `chooser.pick_and_open(file)` with the
  canonical path.
- **Windows programs.** `entry_facts` marks nothing executable off Unix and knows no Windows
  shortcut, so on Windows a file is refused with `PROGRAMS_REFUSED` when
  `is_windows_program(file, pathext)` answers `true`: its extension, compared without case, is one
  of `PATHEXT`'s (the process's variable, read when asked; the system's default list
  `.COM;.EXE;.BAT;.CMD;.VBS;.VBE;.JS;.JSE;.WSF;.WSH;.MSC` when it is unset or empty) or one of
  `lnk`, `url`, `appref-ms`, `msi`, `msc`, `scr`, `cpl`, `hta`, `ps1`, `vbs`, `wsf`
  (`WINDOWS_PROGRAM_EXTENSIONS`). A file with no extension passes. The function is plain code on
  every system; only the Windows build calls it.
- The command `open_with_pick(id)` builds the system's chooser in the core; no IPC argument carries
  an application, and no capability is added for it (P9-S1 E7: the dialog plugin's capabilities
  gate its IPC commands only; its Rust picker reaches the system directly).
- macOS chooser: the dialog plugin's file picker (its Rust side), starting in `/Applications`, for
  application bundles (`app` packages), titled "Open with", with the main window as its parent:
  `blocking_pick_file()` with `set_directory("/Applications")` and `add_filter("Applications",
  &["app"])` (P9-S1 E7: `rfd` 0.18.0 keeps packages closed, so an `.app` is one pickable file, and
  the blocking call must not run on the main thread). It blocks, so the async command runs it
  through `spawn_blocking`, off the main thread, as
  `attachment_pick` runs `pick_files`; a cancel answers `Cancelled`; a pick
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
  `id()` (a viewer id the caller opened for this pick, `viewerOpen(path)`'s id; it rejects when the
  open fails), calls `openWithPick`, then closes the id with `viewerClose` whatever the pick
  answered, and gives a notice for an error; a cancel says nothing. An `id()` that rejects gives
  its notice and no close (spec, Amendments from P9-T02, 1).
- Every caller (the tree, the link menu, the viewer header) passes a fresh id for the pick,
  `() => viewerOpen(path).then((f) => f.id)`, never a tab's id such as the header's `file.id`: the
  close would end the open viewer's access to its file.
- A right-click on a chat file link, or the context-menu key or Shift+F10 on it, opens
  `explorer/ContextMenu` with: "Open in Peroun", "Open in the default app", the choices of
  `openWithChoices`, "Show in folder", "Copy path". "Open in the default app" and "Open with…" reach
  the file through a viewer id, as the tree does. The menu is labelled "File" and takes the arrows,
  Escape and Tab as the tree's menu does. The link's click and ⌘/Ctrl-click are unchanged.
- The viewer header gains "Open with…" beside "Open in default app" when `canOpenWith`; it opens
  a fresh viewer id for its file's path, and the tab's `file.id` stays open.
- The tree's menu gets "Open with…" through the wire P9-T02 made.
- The link menu's code loads in the `openWith` chunk on the first right-click; `ExplorerPanel`
  imports `ui/openWith.ts` too, so `explorer/ContextMenu` joins that chunk and no shared chunk
  appears (P9-S1 M2: 729 B with the stub and the menu's shape, budget 2 KiB).

## Interfaces

```rust
// app/src-tauri/src/open_with.rs
pub const PROGRAMS_REFUSED: &str = "Peroun does not open programs; use Show in folder";
pub const WINDOWS_PROGRAM_EXTENSIONS: &[&str] =
    &["lnk", "url", "appref-ms", "msi", "msc", "scr", "cpl", "hta", "ps1", "vbs", "wsf"];
pub fn is_windows_program(file: &Path, pathext: Option<&std::ffi::OsStr>) -> bool;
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
- `open_with_refuses_programs_and_aliases`: on Unix an executable file, a script with the
  executable bit, and an alias or link file (per `entry_facts`) are refused with
  `PROGRAMS_REFUSED`; on the hosted Windows runner (`#[cfg(windows)]`) granted `.exe`, `.bat` and
  `.lnk` files are, and an `.EXE` too; the chooser is never asked.
- `windows_program_extensions` (every system, `is_windows_program` with an explicit `pathext`): each
  `PATHEXT` entry and each of `WINDOWS_PROGRAM_EXTENSIONS` in any case is a program, the default
  list applies when `pathext` is `None` or empty, and `.pdf`, `.json` and a name with no extension
  are not.
- `open_with_refuses_folders`.
- `mac_open_args_are_separate_and_absolute`: the arguments are exactly `-a`, the app, the file;
  the file argument is absolute, for paths with spaces, quotes and a name starting with `-`.
- `open_with_closes_its_viewer_id`: after `openWithPick` answers opened, cancelled, unsupported
  or an error, `viewerClose` is called once with the id `id()` gave, after the pick; an `id()` that
  rejects calls neither `openWithPick` nor `viewerClose`.
- `cancelled_pick_opens_nothing`: a fake chooser's `Cancelled` is answered, and the UI shows no
  notice.
- `linux_answers_unsupported` (Linux only): the chooser answers `Unsupported`.
- `link_menu_offers_the_choices`: a right-click on a resolved link opens the menu with the five
  choices in order on macOS, four on Linux; "Open with…" asks the viewer id first, then
  `openWithPick` with it.
- `link_menu_keys`: Shift+F10 opens it; arrows move; Escape closes and returns focus to the link.
- `tree_and_header_offer_open_with`: the tree's menu and the viewer header show "Open with…" where
  `canOpenWith`.
- `header_open_with_keeps_the_tab_id`: the header's "Open with…" calls `viewerOpen` with the
  file's path and `openWithPick` and `viewerClose` with that new id; `viewerClose` is never called
  with the tab's `file.id`.
- `open_with_hidden_where_unsupported`: on Linux neither shows it.
- `open_with_dialog_gets_the_parent_and_plain_path` (`#[cfg(windows)]`, hosted runner):
  `open_with_info(0x1234, \\?\C:\…)` answers the parent, the plain path and the two flags; the
  dialog itself is not shown.

## Steps

- [x] Test author: the tests above; commit `test(P9-T14)`.
- [x] Implementer until green; `cargo xtask check` and `cargo xtask windows-check`; `feat(P9-T14)`.
- [x] Reviewer: spec compliance, the test diff empty, the gate, the Windows run, the `openWith`
  budget.
