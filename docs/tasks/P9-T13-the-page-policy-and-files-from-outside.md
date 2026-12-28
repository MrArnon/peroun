---
id: P9-T13
title: "The page policy and files from outside"
plan: plan-9-release-1-0
status: todo
depends_on: [P9-T02]
test_commit: null
feat_commit: null
---

# P9-T13: The page policy and files from outside

Lane E, first. Spec: Goals 5, 6 and 12, Research R5 and R8, Design 5 and 12, Decisions 4, 5 and 22
to 25. Two parts in one config file: the cause behind the owner's empty-looking files and unstyled
find bar, and the ask that other apps and `open -a Peroun <file>` open files in Peroun.

## Causes

- **Styles refused at run time.** The page holds one inline style element (`app/ui/index.html:7`).
  The app framework then adds a nonce to it and to the policy's `style-src`, and a policy with a
  nonce ignores `'unsafe-inline'`: every style element a library adds later without the nonce is
  refused (the editor's base theme and Peroun's editor theme, the tasks panel's inlined sheet, the
  DOCX view's, the terminal's). P9-S1 E4 shows the policy served before and after.
- **No way in.** The bundle declares no document types, the second-launch callback drops its
  arguments (`lib.rs:105`), the first launch's arguments are not read, and macOS's open-file event
  is not handled.

## Files

- Modify: `app/src-tauri/tauri.conf.json`, `app/src-tauri/src/outside.rs`,
  `app/ui/src/workspace/outside.ts`
- Create tests: `app/src-tauri/tests/{page_policy,outside_files}.rs`, `app/ui/tests/p9-outside/**`;
  delete `app/src-tauri/tests/stubs_9_e.rs` and `app/ui/tests/interfaces-9/lane-e.test.ts`
- Changelog: `changelog.d/page-styles.fixed.md`, `changelog.d/files-from-outside.added.md`

## Behaviour

### The page policy

`app.security.dangerousDisableAssetCspModification` is `["style-src"]`; the `csp` string is
unchanged. The served policy for `index.html` then holds `style-src 'self' 'unsafe-inline'` with no
nonce, and `script-src` stays as the framework makes it today (`'self'` and its nonces or hashes, no
`'unsafe-inline'`).

### Declared types

`bundle.fileAssociations`, each with role `Viewer` and rank `Alternate`, names: `pdf`; `csv`, `tsv`;
`xlsx`, `xlsm`, `xls`, `xlsb`, `ods`, `parquet`; `docx`, `pptx`; `ipynb`; `md`, `markdown`; `html`,
`htm`; `json`, `yaml`, `yml`, `toml`, `txt`, `log`; `png`, `jpg`, `jpeg`, `gif`, `webp`, `svg`, each
with its MIME type. The Linux desktop file's `Exec` line takes files (`%F`; a desktop template if
P9-S1 E6 finds the default lacks it).

### Paths from outside

- `paths_from_args(args, cwd)`: each argument that does not start with `-`, is at most
  `OUTSIDE_PATH_MAX` (4,096) bytes and names an existing regular file (relative ones against `cwd`)
  becomes its canonical path, in order, without duplicates; everything else is skipped (macOS's
  process serial argument included).
- `paths_from_urls(urls)`: `file:` URLs only, decoded to paths, then as above.
- `OutsideLog::record(paths)` keeps them until taken, at most `OUTSIDE_PENDING_MAX` (64) in all;
  more are dropped with one log line naming the count, never the paths. It answers how many it
  kept. `take()` drains and answers them; a taken path stays claimable once. `claim(path)` answers
  `true` once for a path that was recorded, then `false`.
- `open_outside_with(state, log, path)`: refused with "This file was not opened from outside" unless
  `claim` answers `true`; then the file is admitted as its own root through
  `ViewerState::admit_dropped`, as a dropped file is, and its `ViewerFile` answered. A folder (which
  `paths_from_*` never records, but a path can turn into one) is refused with the folder notice.
- `outside_files_take` answers `take()`; `viewer_open_outside` calls `open_outside_with`.

### The UI

`startOutsideOpen({ show, notice })` (loaded when idle after the first paint) calls
`outsideFilesTake` once at start and again on every `outside-files` event; for each batch it opens
the first `OUTSIDE_FILES_MAX` (20) through `viewerOpenOutside` and `show`, in order, and for the
rest gives `notice("N more files were not opened; open them again")`; a refused path gives the
notice with the refusal's text; a folder gives "Peroun opens files from outside; add a folder from
New session".

## Interfaces

```rust
// app/src-tauri/src/outside.rs
pub const OUTSIDE_PENDING_MAX: usize = 64;
pub const OUTSIDE_FILES_MAX: usize = 20;
pub const OUTSIDE_PATH_MAX: usize = 4096;
pub const NOT_FROM_OUTSIDE: &str = "This file was not opened from outside";
pub const FOLDER_FROM_OUTSIDE: &str =
    "Peroun opens files from outside; add a folder from New session";
#[derive(Default)] pub struct OutsideLog;
impl OutsideLog {
    pub fn record(&self, paths: Vec<PathBuf>) -> usize;
    pub fn take(&self) -> Vec<PathBuf>;
    pub fn claim(&self, path: &Path) -> bool;
}
pub fn paths_from_args(args: &[String], cwd: &Path) -> Vec<PathBuf>;
pub fn paths_from_urls(urls: &[url::Url]) -> Vec<PathBuf>;
pub fn open_outside_with(state: &ViewerState, log: &OutsideLog, path: &str)
    -> Result<ViewerFile, String>;
```

```ts
// app/ui/src/workspace/outside.ts
export function startOutsideOpen(deps: { show: (file: ViewerFile) => void;
  notice: (text: string) => void }): () => void;
```

## Tests

- `page_policy_keeps_inline_styles` (as P9-S1 E4 rules it: the framework's asset resolver in a
  mock-runtime test, or the config with the built page): `style-src` holds `'unsafe-inline'` and no
  `'nonce-`.
- `script_policy_is_unchanged`: `script-src` has no `'unsafe-inline'` and today's sources.
- `file_types_are_declared_as_viewer_alternate`: every listed extension is declared once, role
  `Viewer`, rank `Alternate`, with a MIME type; the desktop `Exec` line takes files.
- `args_keep_existing_files_only`: options, missing paths, folders and a 4,097-byte path are
  skipped; a 4,096-byte path that exists is kept; duplicates once.
- `relative_args_use_the_launch_folder`.
- `urls_keep_file_urls_only`: `file:` URLs with spaces and non-ASCII names decode; `https:` and
  `peroun:` URLs are skipped.
- `outside_log_is_capped`: 64 kept, the 65th dropped; the log line has the count and no path.
- `unrecorded_paths_are_refused`: `open_outside_with` of a path never recorded answers
  `NOT_FROM_OUTSIDE`.
- `a_path_is_claimed_once`: the second open of the same recorded path is refused.
- `outside_files_are_their_own_root`: a file beside the opened one is not readable through its id.
- `folders_from_outside_get_the_notice`: the UI's notice for a folder answer.
- `batches_open_twenty_and_name_the_rest` (UI): 21 paths open 20 and give "1 more file…".
- `take_drains_the_log`: a second `take()` answers nothing.
- `windows_args_with_drive_and_unc_paths` (`#[cfg(windows)]`, hosted runner): `C:\…` and
  `\\server\share\…` arguments, quoted with spaces as the installer's "Open with" passes them, give
  plain paths (no `\\?\`).

## Steps

- [ ] Test author: the tests above; commit `test(P9-T13)`.
- [ ] Implementer until green; `cargo xtask check` and `cargo xtask windows-check`; `feat(P9-T13)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate, the Windows run.
