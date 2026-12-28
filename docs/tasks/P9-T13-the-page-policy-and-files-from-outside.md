---
id: P9-T13
title: "The page policy, declared types and files from outside"
plan: plan-9-release-1-0
status: done
depends_on: [P9-T02]
test_commit: 7a75ae2cb43e2c6565d11a5571411e3d091e212d
feat_commit: 8a559affbcfd6546d077a267ad1728fadbd61cdb
---

# P9-T13: The page policy, declared types and files from outside

Lane E, first. Spec: Goals 5, 6 and 12, Research R5 and R8, Design 5 and 12, Decisions 4, 5, 22 to
25, 38, 42 and 48. Two parts in the app's config: the cause behind the owner's empty-looking files
and unstyled find bar, and the ask that other apps and `open -a Peroun <file>` open files in Peroun
without Peroun ever becoming a type's default.

## Causes

- **Styles refused at run time.** The page holds one inline style element (`app/ui/index.html:7`).
  The app framework then adds a nonce to it and to the policy's `style-src`, and a policy with a
  nonce ignores `'unsafe-inline'`: every style element a library adds later without the nonce is
  refused (the editor's base theme and Peroun's editor theme, the tasks panel's inlined sheet, the
  DOCX view's, the terminal's, and the inline styles of HTML previews and notebook HTML outputs).
  P9-S1 E4 served `style-src 'self' 'unsafe-inline' 'nonce-…'` with today's config, and `style-src
  'self' 'unsafe-inline'` with the setting.
- **No way in.** The bundle declares no document types, the second-launch callback drops its
  arguments (`lib.rs:105`), the first launch's arguments are not read, and macOS's open-file event,
  which can come before `setup` on a cold launch, is not handled.
- **Defaults taken.** The bundler's stock associations make the app the default on Windows (the
  NSIS installer's `APP_ASSOCIATE` writes the extension's default value; the MSI advertises the
  extension) and a Linux `MimeType` line can do the same where a type has no default; only macOS
  honours a rank.

## Files

- Modify: `app/src-tauri/tauri.conf.json` (its `app.security` key only),
  `app/src-tauri/src/outside.rs`, `app/ui/src/workspace/outside.ts`,
  `crates/peroun-winproc/src/open_with.rs` (`split_command_line` only; the rest is P9-T14's)
- Create: `app/src-tauri/tauri.macos.conf.json` (the associations),
  `app/src-tauri/tauri.windows.conf.json` (the hooks: `bundle.windows.nsis.installerHooks`,
  `bundle.windows.wix.fragmentPaths` and `componentRefs`), `app/src-tauri/windows/open-with.nsh`
  and `app/src-tauri/windows/open-with.wxs`, `app/src-tauri/tauri.linux.conf.json` (sets both
  `bundle.linux.deb.desktopTemplate` and `bundle.linux.rpm.desktopTemplate`; the AppImage takes the
  deb's) and `app/src-tauri/linux/peroun.desktop`, always: with no `fileAssociations` the bundler's
  default `Exec` line has no field code, so it takes no files
- Create tests: `app/src-tauri/tests/{page_policy,declared_types,outside_files}.rs`,
  `app/src-tauri/tests/page-policy-control/tauri.conf.json` (the control config, below),
  `app/ui/tests/p9-outside/**`; delete `app/src-tauri/tests/stubs_9_e.rs` and
  `app/ui/tests/interfaces-9/lane-e.test.ts`
- Changelog: `changelog.d/page-styles.fixed.md`, `changelog.d/files-from-outside.added.md`

## Behaviour

### The page policy

`app.security.dangerousDisableAssetCspModification` is `["style-src"]`; the `csp` string is
unchanged. The served policy for `index.html` then holds `style-src 'self' 'unsafe-inline'` with no
nonce, and `script-src` stays as the framework makes it today (`'self'` and its nonces or hashes, no
`'unsafe-inline'`). HTML previews and notebook HTML outputs keep their frames' `FRAME_CSP` and the
empty sandbox; only their inline styles now apply.

The policy test (P9-S1 E4). The framework marks the page with its nonce only when it embeds the
assets, which a plain test build skips (no `custom-protocol` feature, a `devUrl` set): there the
resolver serves no policy at all. So `page_policy.rs` runs only in the gate's own run P9-T02 adds
(`--features tauri/custom-protocol`, `TAURI_CONFIG` naming only `app/ui/index.html` as
`frontendDist`), which starts only once a file of exactly that name exists (until then the gate
prints "page policy: no test yet"; spec, Amendments from P9-T02, 2). It builds two mock apps,
`mock_builder().build(tauri::generate_context!("…", test = true))` (the macro reads the
`tauri.conf.json` of the folder it is given; `test = true` lets two contexts share a binary): the
control folder `tests/page-policy-control/`, whose
`tauri.conf.json` is the app's without `dangerousDisableAssetCspModification` (a test checks it
equals the app's config but for that key, its relative paths aside), and the app's own
`tauri.conf.json`. For each it reads `app.asset_resolver().get("index.html".into())`'s
`csp_header` and writes the app's to `target/served-policy.txt` (P9-T16's headless server sends it).

### Declared types

- macOS (`tauri.macos.conf.json`): `bundle.fileAssociations`, each with role `Viewer` and rank
  `Alternate`, for: `pdf`; `csv`, `tsv`; `xlsx`, `xlsm`, `xls`, `xlsb`, `ods`, `parquet`; `docx`,
  `pptx`; `ipynb`; `md`, `markdown`; `html`, `htm`; `json`, `yaml`, `yml`, `toml`, `txt`, `log`;
  `png`, `jpg`, `jpeg`, `gif`, `webp`, `svg`, each with its MIME type; plus one association with
  content types `public.text` and `public.source-code`, role `Viewer`, rank `Alternate`, written
  with `"ext": []` (the bundler requires the field) and `"name": "Text"` (else the type's name is
  empty). P9-S1 E6 generated the bundler's plist for both forms: `CFBundleTypeExtensions` and,
  for a type the bundler knows (`pdf` → `com.adobe.pdf`), `LSItemContentTypes`;
  `CFBundleTypeName`, `CFBundleTypeRole` `Viewer` and `LSHandlerRank` `Alternate` on every entry.
- Windows (`tauri.windows.conf.json`): no `fileAssociations`. The NSIS hook (`open-with.nsh`, its
  `NSIS_HOOK_POSTINSTALL` and `NSIS_HOOK_PREUNINSTALL` macros) and the WiX fragment
  (`open-with.wxs`) write, for the same extension list, only:
  `Software\Classes\.<ext>\OpenWithProgids` value `Peroun.Document` (empty data);
  `Software\Classes\Applications\<main binary>.exe\SupportedTypes` value `.<ext>` (the NSIS hook
  only; the WiX fragment holds no `SupportedTypes` key, spec Design 12);
  `Software\Classes\Peroun.Document\shell\open\command` default
  `"<install dir>\<main binary>.exe" "%1"` and its `FriendlyTypeName`; all removed on uninstall. The
  NSIS hook writes under `SHCTX`, so it follows the installer's `installMode`, and names the binary
  `${MAINBINARYNAME}.exe` and the folder `$INSTDIR`, as the bundler's `installer.nsi` does, never a
  fixed `Peroun.exe`; the WiX fragment's rows are per machine (`HKLM`), as the MSI installs, and
  name the binary through its file reference. They never write the default value of
  `Software\Classes\.<ext>` and never `UserChoice`. Both NSIS macros end with `!insertmacro
  UPDATEFILEASSOC` (the bundler's `FileAssociation.nsh`, already included), so the shell sees the
  change. The exact lines are P9-S1 E6's (`docs/spikes/s12-release-1-0-probe.md`): `WriteRegStr
  SHCTX "Software\Classes\Peroun.Document\shell\open\command" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\"
  $\"%1$\""`, `WriteRegStr SHCTX "Software\Classes\.<ext>\OpenWithProgids" "Peroun.Document" ""`,
  `WriteRegStr SHCTX "Software\Classes\Applications\${MAINBINARYNAME}.exe\SupportedTypes" ".<ext>"
  ""`, the class's `FriendlyTypeName`, and on uninstall `DeleteRegValue` of the `OpenWithProgids`
  value and `DeleteRegKey` of the application's and the class's keys; the WiX component
  `PerounOpenWith` with the `OpenWithProgids` and class rows under `Root="HKLM"` and no
  `SupportedTypes` key, the command through `[!Path]` (a `[#Path]` reference from outside the
  binary's feature fails validation), named in `componentRefs`. Whether WiX takes an empty
  `Value` is checked by the hosted runner's build; if it is refused, the class name is the data
  (Windows reads only the value's name).
- Linux: the committed template `linux/peroun.desktop` (the bundler's default fields, with its
  `{{exec}}`, `{{icon}}` and `{{name}}` placeholders as P9-S1 E6 reads them) has no `MimeType` line,
  and its `Exec` line ends in `%F`, so "Open with other application" passes the files. P9-S1 E6:
  the bundler's own template is `Exec={{exec}}{{exec_arg}}`, with `exec_arg` a space and `%F` only
  when there are file associations, so the template writes `Exec={{exec}} %F`; its other lines are the
  default's (`Categories={{categories}}`, `Comment={{comment}}` inside `{{#if comment}}`,
  `StartupWMClass={{exec}}`, `Icon={{icon}}`, `Name={{name}}`, `Terminal=false`,
  `Type=Application`).

### Paths from outside

- `paths_from_args(args, cwd)` takes `OsString` arguments (`args_os`, the program left out): each
  argument that does not start with `-`, is at most `OUTSIDE_PATH_MAX` (4,096) bytes and names an
  existing regular file (relative ones against `cwd`) becomes its canonical path, in order, without
  duplicates; a folder is skipped and counted in `Found.folders`; everything else is skipped
  (macOS's process serial argument included; the framework handles none, P9-S1 E6). A non-UTF-8
  argument is taken or skipped whole, never cut. A second launch's arguments come from the
  single-instance plugin as lossy `String`s, the program first on every system, which P9-T02's
  wire leaves out; a name that was not UTF-8 then holds U+FFFD and is skipped as missing.
- `paths_from_urls(urls)`: `file:` URLs only, decoded to paths (`Url::to_file_path`: the system's
  URLs carry `%20` for a space and percent-encoded UTF-8, P9-S1 E6), then as above. One open event
  carries every file of one request from the system.
- `OutsideLog` (managed on the builder before `setup`): `record(found)` adds the paths and the
  folder count; it holds at most `OUTSIDE_PENDING_MAX` (64) paths that are recorded or taken and not
  yet claimed, refusing more with one log line naming the count only, and answers how many it kept.
  `take()` answers the recorded paths and the folder count, drains both, and drops the paths an
  earlier `take()` gave that were never claimed. `claim(path)` answers `true` once for a path the
  last `take()` gave (or that is recorded), removing it, then `false`.
- `open_outside_with(state, log, path)`: refused with `NOT_FROM_OUTSIDE` unless `claim` answers
  `true`; then the file is admitted as its own root through `ViewerState::admit_dropped`, as a
  dropped file is, and its `ViewerFile` answered; a path that has become a folder is refused with
  `FOLDER_FROM_OUTSIDE`.
- `outside_files_take` answers `{ paths, foldersSkipped }` from `take()`; `viewer_open_outside`
  calls `open_outside_with`.

### The UI

`startOutsideOpen({ show, notice })` (loaded when idle after the first paint) calls
`outsideFilesTake` once at start and again on every `outside-files` event; for each batch it opens
the first `OUTSIDE_FILES_MAX` (20) through `viewerOpenOutside` and `show`, in order, and for the
rest gives `notice("N more files were not opened; open them again")`; a refused path gives the
notice with the refusal's text; `foldersSkipped > 0` gives `FOLDER_FROM_OUTSIDE` once.

## Interfaces

```rust
// app/src-tauri/src/outside.rs
pub const OUTSIDE_PENDING_MAX: usize = 64;
pub const OUTSIDE_FILES_MAX: usize = 20;
pub const OUTSIDE_PATH_MAX: usize = 4096;
pub const NOT_FROM_OUTSIDE: &str = "This file was not opened from outside";
pub const FOLDER_FROM_OUTSIDE: &str =
    "Peroun opens files from outside; add a folder from New session";
pub struct Found { pub paths: Vec<PathBuf>, pub folders: usize }
#[derive(Default)] pub struct OutsideLog { /* … */ }
impl OutsideLog {
    pub fn record(&self, found: Found) -> usize;
    pub fn take(&self) -> (Vec<PathBuf>, usize);
    pub fn claim(&self, path: &Path) -> bool;
}
pub fn paths_from_args(args: &[std::ffi::OsString], cwd: &Path) -> Found;
pub fn paths_from_urls(urls: &[url::Url]) -> Found;
pub fn open_outside_with(state: &ViewerState, log: &OutsideLog, path: &str)
    -> Result<ViewerFile, String>;
// crates/peroun-winproc/src/open_with.rs (lane E; used by this task's Windows test)
#[cfg(windows)] pub fn split_command_line(line: &str) -> Vec<std::ffi::OsString>;
```

```ts
// app/ui/src/workspace/outside.ts
export function startOutsideOpen(deps: { show: (file: ViewerFile) => void;
  notice: (text: string) => void }): () => void;
// app/ui/src/api.ts (P9-T02)
type OutsideFiles = { paths: string[]; foldersSkipped: number };
```

## Tests

- `page_policy_keeps_inline_styles` (the run and the two contexts above): the control's
  `style-src` holds a `'nonce-` (the context was built in production form), the app's holds
  `'unsafe-inline'` and no `'nonce-`, and the app's header is written to
  `target/served-policy.txt`.
- `page_policy_control_matches_the_config`: the control config equals the app's
  `tauri.conf.json` but for `app.security.dangerousDisableAssetCspModification` and its relative
  paths.
- `script_policy_is_unchanged`: the app's `script-src` is the control's (`'self'`, and any
  `'sha256-` hash the framework adds), with no `'unsafe-inline'` or `'unsafe-eval'`.
- `mac_types_are_viewer_alternate`: every listed extension is declared once in the macOS config,
  role `Viewer`, rank `Alternate`, with a MIME type; the text and source-code content types are
  declared with rank `Alternate`; the base and the other platforms' configs declare none.
- `windows_hooks_never_write_a_default`: the NSIS hook writes only `OpenWithProgids`,
  `SupportedTypes` and the document class for every listed extension, and the WiX fragment only
  `OpenWithProgids` and the document class, with no `SupportedTypes` key; both remove them on
  uninstall; no line writes the default value of `Software\Classes\.<ext>` or a
  `UserChoice` key.
- `linux_desktop_file_has_no_mime_types`: the committed `linux/peroun.desktop` has no `MimeType`
  line and an `Exec` line with `%F`, and the Linux config names it as both the deb's and the rpm's
  `desktopTemplate`.
- `windows_config_has_no_file_associations`: the base config merged with `tauri.windows.conf.json`
  (as the bundler merges a platform file) has no `bundle.fileAssociations`, so the bundler's
  `installer.nsi` emits no `APP_ASSOCIATE` (the macro is only inside its file-associations loop) and
  the MSI advertises no extension; the merged config names the hook and the fragment. The release
  workflow's Windows build step checks the generated script itself (P9-T16).
- `args_keep_existing_files_only`: options, missing paths and a 4,097-byte path are skipped; a
  4,096-byte path that exists is kept; a folder is skipped and counted; duplicates once.
- `relative_args_use_the_launch_folder`.
- `non_utf8_args_are_kept_or_skipped_whole` (Unix): a file whose name is not UTF-8 is kept as its
  `OsString`.
- `urls_keep_file_urls_only`: `file:` URLs with spaces and non-ASCII names decode; `https:` and
  `peroun:` URLs are skipped.
- `outside_log_is_capped`: 64 kept, the 65th refused; the log line has the count and no path.
- `unclaimed_taken_paths_count_toward_the_cap`: 64 recorded and taken, none claimed: the next record
  is refused until a later `take()` drops them.
- `a_claimed_path_frees_its_place`: record 64, take, claim one, record one more: kept.
- `unrecorded_paths_are_refused`: `open_outside_with` of a path never recorded answers
  `NOT_FROM_OUTSIDE`.
- `a_path_is_claimed_once`: the second open of the same recorded path is refused.
- `outside_files_are_their_own_root`: a file beside the opened one is not readable through its id.
- `a_folder_argument_gives_the_notice`: a folder argument gives `foldersSkipped: 1` and the UI shows
  `FOLDER_FROM_OUTSIDE` once.
- `batches_open_twenty_and_name_the_rest` (UI): 21 paths open 20 and give "1 more file…".
- `take_drains_the_log`: a second `take()` answers nothing.
- `log_exists_before_setup`: a URL recorded through the managed log before the app's `setup` ran is
  in the first `take()` (mock runtime).
- `windows_args_with_drive_and_unc_paths` (`#[cfg(windows)]`, hosted runner): a temporary file
  named by `C:\…` and by `\\localhost\C$\…`, and by its `\\?\` form, gives the plain path; the
  installer's command line `"<exe>" "%1"` with a path holding spaces, split by `split_command_line`,
  gives one path argument.

## Steps

- [x] Test author: the tests above; commit `test(P9-T13)`.
- [x] Implementer until green; `cargo xtask check` and `cargo xtask windows-check`; `feat(P9-T13)`.
- [x] Reviewer: spec compliance, the test diff empty, the gate, the Windows run.
