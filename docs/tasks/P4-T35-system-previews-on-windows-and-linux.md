---
id: P4-T35
title: "System previews on Windows and Linux"
plan: plan-4b-viewers-follow-up
status: done
depends_on: [P4-T23]
test_commit: b6ec7d59e8a6bb2355c4fa29f50f60913d286369
feat_commit: 98e0b7e244524fc34ef55f14a9c120f60b42eec5
---

# P4-T35: System previews on Windows and Linux

Lane K, branched from lane A's reviewed P4-T23 commit (the pool and its `one_shot` are P4-T23's). Plan:
`docs/plans/plan-4b-viewers-follow-up.md`; spec Section 10. On Windows a still preview from the
shell, drawn in the reader process; on Linux the desktop's file previewer behind the header's
"Quick preview".

## Files

- Modify: `crates/peroun-reader/src/thumbnail.rs`, `crates/peroun-winproc/src/thumbnail.rs`
  (`#[cfg(windows)]`, its `unsafe` blocks each with a `// SAFETY:` line, as the crate's lints ask;
  the file is in `AGENTS.md`'s unsafe-code table and ADR 0017 from P4-T21, and its dependencies,
  the `windows` crate 0.62 and `png` 0.18, are in the manifest from P4-T21),
  `app/src-tauri/src/viewer/preview.rs`, `app/ui/src/viewer/system/**` (not
  `SystemPreviewSlot.tsx`): `SystemPreview.tsx` (the placeholder), `system.css`
- Tests: new `crates/peroun-reader/tests/thumbnail.rs`, `crates/peroun-winproc/tests/thumbnail.rs`
  (`#[cfg(windows)]`), `app/src-tauri/tests/viewer_preview.rs`, `app/ui/tests/system-preview/**`.
  The test author deletes `app/src-tauri/tests/stubs_4b_k.rs` in the `test(P4-T35)` commit
- Changelog: `changelog.d/viewers-system-previews.added.md` ("Windows shows a still preview of
  files Peroun cannot show itself; on Linux the desktop's previewer opens from the viewer.")

## Behaviour

- **Windows, in the reader.** `peroun_winproc::thumbnail::shell_image(path, side)`: first
  `GetFileAttributesW`; a file whose attributes hold `FILE_ATTRIBUTE_OFFLINE`,
  `FILE_ATTRIBUTE_RECALL_ON_OPEN` or `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS` answers
  `io::ErrorKind::Unsupported` before the shell is asked (`is_cloud_placeholder(attributes: u32)
  -> bool` is the pure check). A shell link or shortcut (`.lnk`, `.url`, `.library-ms`,
  `.searchConnector-ms`) answers `Unsupported` by its name before the shell is asked. Then COM
  initialised for the thread (apartment), through the `windows` crate: `SHCreateItemFromParsingName`
  for the path, an item whose attributes hold `SFGAO_LINK` answering `Unsupported`,
  `IShellItemImageFactory::GetImage` with `side × side` and `SIIGBF_RESIZETOFIT |
  SIIGBF_THUMBNAILONLY` (a type with no thumbnail handler answers `Unsupported`, never its icon;
  the spec's final-review amendment 5), the bitmap read with `GetDIBits` as 32-bit BGRA and
  encoded as PNG with the `png` crate, every handle released on every path. A failure answers
  `io::ErrorKind::Unsupported`. `thumbnail::answer(path, root, side, max_bytes)` applies the
  reader's grant rules (`open::check`, P4-T22), caps `side` at `PREVIEW_SIDE`, calls it, and
  refuses a PNG over `max_bytes` (`limits.preview_bytes`, `PREVIEW_MAX_BYTES` unless a test sets
  less); elsewhere than Windows it answers the no-preview line.
- **Windows, the host.** `system_preview_with(state, pool, id)` checks the id (any kind but a
  folder), then `pool.one_shot(Op::Thumbnail { path, root, side: PREVIEW_SIDE }, PREVIEW_TIMEOUT)`;
  the reader's `ok` is base64 PNG, decoded and answered as raw bytes; a timeout or crash answers
  "The system has no preview for this file".
- **Linux.** `linux_previewer(login_path, run)`: once per run (cached by P4-T21's
  `quicklook::linux_gdbus`), finds `gdbus` with `peroun_paths::find_program` on `login_path` and,
  through `run(gdbus, args)`, lists the session bus's names, activatable then owned (P4-S2 E8:
  it never introspects or calls the previewer, which would open it); `Some` the `gdbus` path when
  either answer holds `'org.gnome.NautilusPreviewer'`. P4-T21's `start_linux_check` runs it only
  when `DBUS_SESSION_BUS_ADDRESS` is set.

  ```text
  gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus
    --method org.freedesktop.DBus.ListActivatableNames
  gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus
    --method org.freedesktop.DBus.ListNames
  ```

  The host sets `ViewerFile.quickLook` on Linux from it.
  `linux_command(gdbus, path)` answers `Some((gdbus, args))`: the spec's `ShowFile` argument list
  with the URI `url::Url::from_file_path` makes from the canonical path (percent-encoded, `/`
  kept); `None` for a path that is not absolute. `ShowFile`'s `()` answer does not say whether the
  file opened, so nothing reads it. P4-T21's `preview_command` returns it on Linux, so Plan 4's
  `quick_look_with` starts it through `QuickLookState`, one at a time (a running one is replaced as
  on macOS). A start that fails answers Plan 4's line; the previewer's own failure to open the
  file shows in its window.
- **UI.** `SystemPreview` (lazy, through `SystemPreviewSlot`): on Windows only, "Show a preview from
  the system" in the `other` view and in the image view's undecodable state; pressed, it calls
  `viewerSystemPreview(id)` with a busy state, shows the PNG through a `blob:` URL (revoked on
  unmount or reload) fitted to the view, and the line "A still preview drawn by the system"; an
  error shows its line. Elsewhere the slot renders nothing. On Linux the header's Plan 4 "Quick
  preview" button appears when `quickLook` is true (Plan 4's header code already keys on it; the
  menu has no Quick Preview item and gains none; no ⌘Y equivalent on Linux). The host sets
  `quickLook` through P4-T21's `quicklook::available()`, which calls this task's
  `linux_previewer` once.

## Interfaces

Copied verbatim from P4-T21:

```rust
pub mod thumbnail { pub fn answer(path: &Path, root: &Path, side: u32, max_bytes: usize)
    -> Result<Vec<u8>, String>; }                                                   // peroun-reader
pub mod open { pub fn check(path: &Path, root: &Path) -> Result<File, String>; }   // peroun-reader
pub mod thumbnail { pub fn shell_image(path: &Path, side: u32) -> io::Result<Vec<u8>>;   // PNG
    pub fn is_cloud_placeholder(attributes: u32) -> bool; }   // peroun_winproc, Windows
pub fn system_preview_with(state: &ViewerState, pool: &ReaderPool, id: &str)
    -> Result<Vec<u8>, String>;
pub fn linux_previewer(login_path: &OsStr, run: &dyn Fn(&Path, &[&str]) -> Option<Output>)
    -> Option<PathBuf>;                                    // the `gdbus` path
pub fn linux_command(gdbus: &Path, path: &Path) -> Option<(PathBuf, Vec<OsString>)>;
impl QuickLookState { pub fn start_with(&self, program: &Path, args: &[OsString], dir: &Path)
    -> Result<(), String>; }                               // Plan 4, unchanged
impl ReaderPool {
    pub fn one_shot(&self, op: Op, timeout: Duration) -> Result<serde_json::Value, String>;
}
```

```ts
export const viewerSystemPreview = (id: string) =>
  invoke<ArrayBuffer>("viewer_system_preview", { id });
type SystemPreviewSlotProps = { file: ViewerFile; reason: "other" | "undecodable" };
```

## Tests

- `windows_preview_runs_in_the_reader` (`#[cfg(windows)]`, hosted runner): the reader's `thumbnail`
  on a synthetic `.png` answers a PNG at most 1,024 px on its longer side; on a synthetic `.txt`
  it answers a PNG or the no-preview line (both accepted, the result recorded).
- `cloud_files_get_no_preview`: `is_cloud_placeholder` is true for each of the three attributes
  alone and combined with others, false for `FILE_ATTRIBUTE_NORMAL` and `ARCHIVE`
  (`#[cfg(windows)]` unit test in `crates/peroun-winproc/tests/thumbnail.rs`); where the hosted
  runner lets the test set `FILE_ATTRIBUTE_OFFLINE` on a synthetic file, the reader's `thumbnail`
  answers the no-preview line for it.
- `preview_bounds_hold`: `side` over `PREVIEW_SIDE` is capped; a PNG over `max_bytes` (a smaller
  `previewBytes` through `PEROUN_READER_LIMITS`) is refused.
- `no_handler_says_so`: off Windows, and for a file the shell cannot draw, the fixed line.
- `system_preview_asks_a_one_shot_reader`: `system_preview_with` through a pool on the real reader
  (`PEROUN_READER`): off Windows a granted file answers "The system has no preview for this file"
  and `pool.live()` is 0 after; a folder id is refused before any reader starts; a pool without a
  program answers `READER_MISSING`. (The one-shot timeout is P4-T23's `one_shot_serves_one_request`.)
- `linux_previewer_arguments`: `linux_command` gives the spec's arguments and a URI with spaces
  and `#` percent-encoded; a relative path answers `None`.
- `linux_previewer_uses_the_login_path`: with a temporary folder holding a fake `gdbus` as the
  only `login_path` entry, `run` is called with that program; with an empty `login_path`,
  `None` and `run` is never called; `run` answering lists without the name (P4-S2 E8's answer)
  gives `None`; the name in `ListActivatableNames` or in `ListNames` gives the path; no `run`
  call names the previewer's own object or `Introspect`.
- `no_previewer_no_button`: `linux_previewer` answers `None` when `run` answers no for both
  calls; the header (UI) shows no "Quick preview" with `quickLook` false.
- `linux_quick_look_runs_the_command` (`#[cfg(target_os = "linux")]`): `linux_command`'s answer
  for a fake `gdbus` script in a temporary folder, which writes its arguments to a file named for
  its own process id there and then sleeps 30 s, started through `QuickLookState::start_with`; the
  file holds the arguments within 10 s; a second start for another file replaces the first: within
  10 s the first `pid()` no longer runs and both argument files exist.
- `preview_button_on_windows_other_files`, `preview_shows_as_an_image` (a `blob:` URL revoked on
  unmount), `undecodable_images_offer_the_preview`, `linux_quick_preview_in_the_header` (UI, with
  the platform mocked).

## Steps

- [ ] Test author (blind): the tests above, deleting `app/src-tauri/tests/stubs_4b_k.rs`, in the
  `test(P4-T35)` commit.
- [ ] Implementer: green without editing tests; `cargo xtask check`, `cargo xtask linux`; the
  Windows tests on the hosted runner (results in the commit message).
- [ ] Reviewer: spec compliance, the `unsafe` blocks and their `SAFETY` lines, the test diff empty,
  the gate.
