---
id: P4-T35
title: "System previews on Windows and Linux"
plan: plan-4b-viewers-follow-up
status: todo
depends_on: [P4-T22]
test_commit: null
feat_commit: null
---

# P4-T35: System previews on Windows and Linux

Lane K, branched from lane A's reviewed P4-T22 commit. Plan:
`docs/plans/plan-4b-viewers-follow-up.md`; spec Section 10. On Windows a still preview from the
shell, drawn in the reader process; on Linux the desktop's file previewer behind the header's
"Quick preview".

## Files

- Modify: `crates/peroun-reader/src/thumbnail.rs`, `crates/peroun-winproc/src/thumbnail.rs`
  (`#[cfg(windows)]`, its `unsafe` blocks each with a `// SAFETY:` line, as the crate's lints ask),
  `app/src-tauri/src/viewer/preview.rs`, `app/ui/src/viewer/system/**` (not
  `SystemPreviewSlot.tsx`): `SystemPreview.tsx` (the placeholder), `system.css`
- Tests: new `crates/peroun-reader/tests/thumbnail.rs`, `crates/peroun-winproc/tests/thumbnail.rs`
  (`#[cfg(windows)]`), `app/src-tauri/tests/viewer_preview.rs`, `app/ui/tests/system-preview/**`.
  The test author deletes `app/src-tauri/tests/stubs_4b_k.rs` in the `test(P4-T35)` commit
- Changelog: `changelog.d/viewers-system-previews.added.md` ("Windows shows a still preview of
  files Peroun cannot show itself; on Linux the desktop's previewer opens from the viewer.")

## Behaviour

- **Windows, in the reader.** `peroun_winproc::thumbnail::shell_image(path, side)`: COM initialised
  for the thread (apartment), `SHCreateItemFromParsingName` for the path,
  `IShellItemImageFactory::GetImage` with `side × side` and `SIIGBF_RESIZETOFIT`, the bitmap read
  with `GetDIBits` as 32-bit BGRA and encoded as PNG (the `png` encoder P4-S2 names from the lock,
  or a minimal stored-deflate PNG writer of Peroun's own), every handle released on every path. A
  failure answers `io::ErrorKind::Unsupported`. `thumbnail::answer(path, root, side)` applies the
  reader's grant rules (`open::check`, P4-T22), caps `side` at `PREVIEW_SIDE`, calls it, and
  refuses a PNG over `PREVIEW_MAX_BYTES`; elsewhere than Windows it answers the no-preview line.
- **Windows, the host.** `system_preview_with(state, pool, id)` checks the id (any kind but a
  folder), then `pool.one_shot(Op::Thumbnail { path, root, side: PREVIEW_SIDE }, PREVIEW_TIMEOUT)`;
  the reader's `ok` is base64 PNG, decoded and answered as raw bytes; a timeout or crash answers
  "The system has no preview for this file".
- **Linux.** `linux_previewer(run)`: once per run (cached by the caller), finds `gdbus` on the
  login PATH and asks the session bus whether the previewer's name is owned or activatable
  (P4-S2 E8's form, `NameHasOwner` and `ListActivatableNames` on the bus itself); `Some` the
  `gdbus` path when either says yes:

  ```text
  gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus
    --method org.freedesktop.DBus.ListActivatableNames
  ```

  The host sets `ViewerFile.quickLook` on Linux from it.
  `quick_look_linux(gdbus, path, run)` starts the spec's argument list with `file://` and the path
  percent-encoded (`/` kept), one at a time (a running one is replaced as on macOS), not waited
  for beyond 5 s; a failure answers "The previewer could not open this file".
- **UI.** `SystemPreview` (lazy, through `SystemPreviewSlot`): on Windows only, "Show a preview from
  the system" in the `other` view and in the image view's undecodable state; pressed, it calls
  `viewerSystemPreview(id)` with a busy state, shows the PNG through a `blob:` URL (revoked on
  unmount or reload) fitted to the view, and the line "A still preview drawn by the system"; an
  error shows its line. Elsewhere the slot renders nothing. On Linux the header's Plan 4 "Quick
  preview" button and File → Quick Preview appear when `quickLook` is true (Plan 4's header code
  already keys on it; no ⌘Y equivalent on Linux).

## Interfaces

Copied verbatim from P4-T21:

```rust
pub mod thumbnail { pub fn answer(path: &Path, root: &Path, side: u32) -> Result<Vec<u8>, String>; }
pub mod open { pub fn check(path: &Path, root: &Path) -> Result<File, String>; }   // peroun-reader
pub mod thumbnail { pub fn shell_image(path: &Path, side: u32) -> io::Result<Vec<u8>>; } // PNG
pub fn system_preview_with(state: &ViewerState, pool: &ReaderPool, id: &str)
    -> Result<Vec<u8>, String>;
pub fn linux_previewer(run: &dyn Fn(&[&str]) -> Option<Output>) -> Option<PathBuf>;
pub fn quick_look_linux(gdbus: &Path, path: &Path,
    run: &dyn Fn(&Path, &[OsString]) -> io::Result<()>) -> Result<(), String>;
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
- `preview_bounds_hold`: `side` over `PREVIEW_SIDE` is capped; a PNG over `PREVIEW_MAX_BYTES` (a
  test-only limit through `PEROUN_READER_LIMITS`) is refused.
- `no_handler_says_so`: off Windows, and for a file the shell cannot draw, the fixed line.
- `system_preview_asks_a_one_shot_reader`: with the fake reader in `echo` mode, one `thumbnail`
  request with the granted path and root; a `hang` answers the line after `PREVIEW_TIMEOUT`
  (injected 2 s).
- `linux_previewer_arguments` (`#[cfg(target_os = "linux")]`): `quick_look_linux` with a fake `run`
  gets the spec's arguments and a URI with spaces and `#` percent-encoded.
- `linux_previewer_is_checked_once`, `no_previewer_no_button` (`quickLook` false when `run`
  answers no), `one_preview_at_a_time`.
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
