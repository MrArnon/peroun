---
id: P4-T03
title: "File access, kinds and reads"
plan: plan-4-viewers
status: done
depends_on: [P4-T02]
test_commit: b375d44f969bdc04157f1fdd279413ae64721cb1
feat_commit: b89d056f4c7cfc340a414910f49e2cbcfbaf5d3e
---

# P4-T03: File access, kinds and reads

Lane A, first. The core decides which files a viewer may read, hands out opaque ids, tells each
file's kind from its bytes and name, and reads text and raw bytes within the spec's limits. An ADR
records the access rule beside ADR 0010 (file links).

## Files

- Modify: `app/src-tauri/src/viewer/{access,kind,read}.rs` (the stubs)
- Create: `docs/adr/0013-viewer-file-access.md`; modify `docs/adr/README.md` (its line)
- Tests: `app/src-tauri/tests/{viewer_access,viewer_kinds,viewer_read}.rs`; synthetic files made
  by the tests in temporary folders, plus `fixtures/viewers/**` (read-only)
- Changelog: none (P4-T10 describes the viewers)

## Behaviour

### Access (`access.rs`)

- `admit(state, path, links, known)`: `path` is canonicalised (`..` and symlinks resolved). It is
  admitted when the result is a regular file (not a directory, FIFO, socket or device; not a name
  `names_a_stream` refuses) and one of: `links.check_with_root(path)` passes (root: the root it
  answers, the session folder the link was resolved in); it lies inside one of `known`
  (`check_known` on its parent; root: that known folder, canonical); or its canonical path is in
  the state's grants (root: the grant's root). Refusal: `"Peroun cannot open this file here"`.
- `admit_picked(state, path)`: the file the core's own dialog returned; it is granted with its
  parent folder as root.
- `admit_relative(state, id, rel)`: `rel` must be relative, without a NUL or a drive or root, and
  is joined to the folder of the id's file; the canonical result must be a regular file inside the
  id's root, else `"Peroun cannot open this file here"`. The result is granted with the same root,
  so a later `viewer_open` of that path is admitted.
- Ids are 128 bits from `std::hash::RandomState` hashes of a counter and the time (as
  `peroun-secrets` makes its nonces; no new dependency), as 32 lower-case hex characters, and map
  to `Granted { path, root }`. At most 256 open ids, the least recently used dropped first
  (`granted_in` counts as a use), and 4,096 grants (the oldest first). `close(id)` forgets the id,
  not the grant.
- `granted_in(state, id)` answers the id's `Granted` after checking again that the canonical form
  of its path is unchanged, is a regular file, and lies inside its root; a file replaced by an
  atomic save (a new file renamed over the old one) still passes. Else `"The file was moved or
  deleted"`. `granted(app, id)` is the same through the managed state, for the other lanes.
- Paths in answers are canonical without the Windows verbatim prefix (`\\?\C:\…` becomes
  `C:\…`, `\\?\UNC\…` becomes `\\…`), as `links.rs` compares them.

### Kinds (`kind.rs`)

- `detect(path, head)` gets the first 8 KiB and may open `path` itself: for ZIP files it reads the
  central directory with the `zip` crate (at most 10,000 entries, else `other`). Tests therefore
  write real files. In this order: PDF magic; image magic (PNG, JPEG, GIF, WebP, BMP, ICO, AVIF and
  HEIC `ftyp` brands, TIFF); ZIP (`PK\x03\x04`) holding `word/document.xml` → `docx`,
  `ppt/presentation.xml` → `pptx`, `xl/workbook.xml` or `xl/workbook.bin` → `table`, or a first
  entry `mimetype` whose stored content (read from the head) is
  `application/vnd.oasis.opendocument.spreadsheet` → `table`; `PAR1` → `table`; the OLE header
  (legacy `.xls`, `.doc`, `.ppt`) → `other`; then text checks (UTF-8 or UTF-16 with a BOM, no NUL):
  `.ipynb` starting with `{` (after whitespace) → `notebook`, its format checked later by
  `notebook_read`; `.svg` whose first element is `svg` → `image`; `.csv`, `.tsv`, `.tab` → `table`;
  Markdown and HTML names → `markdown`, `html`; any other text → `code`; else `other`.
- `media_type` for images (`image/png` …, `image/svg+xml`), `application/pdf` for PDF, else `None`.
- `language` is a hint, not a grammar: `dockerfile`, `makefile` or `gitignore` for those names,
  else the lower-case extension without the dot, else `None`.
- Limits by kind (`limit_for`), in bytes, from the constants under Interfaces: text kinds
  `TEXT_LIMIT`, `image` `IMAGE_LIMIT`, `pdf` `PDF_LIMIT`, `docx` `DOCX_LIMIT`, `notebook`
  `NOTEBOOK_LIMIT`, `pptx` `PPTX_LIMIT`, `table` none. Over it, `too_large` is `true` and reads
  answer `"Too large to show here"`.

### Reads and commands (`read.rs`)

- `viewer_open(path)`: `admit` with the app's `ResolvedPaths` and `known_folders`, then the file's
  facts: `name`, `bytes`, `modified_ms` (milliseconds since the epoch, 0 when unknown), `kind`,
  `media_type`, `language`, `too_large`, `quick_look` (`true` on macOS only), `relative` (the
  file's path from its root with `/`), and `repo` when the root passes `check_known` and a `.git`
  file or folder exists in the root or one of its ancestors (`cwd`: the root; `path`: `relative`),
  so a picked file outside every known folder gets none. `path` in the answer is the canonical
  path without a verbatim prefix; the UI keys tabs by it.
- `viewer_pick()`: the core's file dialog (one file, "Open File" title, starting in the focused
  session's folder when the UI passed none; it passes none), then `admit_picked`; `None` when
  cancelled.
- `viewer_open_relative(id, rel)`: `admit_relative`, then the same facts.
- `viewer_text(id)`: reads at most the limit; decodes a UTF-8 BOM (`utf-8-bom`), UTF-16 LE or BE
  with a BOM, valid UTF-8 (`utf-8`), else lossy UTF-8 with U+FFFD (`lossy`). `crlf` is `true` when
  any line ends with `\r\n`; the answer's text has every `\r\n` turned into `\n` (a lone `\r`
  stays).
- `viewer_bytes(id)`: the file's bytes as a raw `tauri::ipc::Response`, at most the limit.
- `viewer_stat(id)` (async, on the blocking pool like every read): `Some(FileStamp)` from the
  file's metadata; `None` when `granted_in` refuses.
- `viewer_close(id)`: forgets the id; an unknown id is not an error.
- `viewer_open_default(id)` and `viewer_reveal(id)`: the existing link rule (`open_action` with
  `entry_facts`): documents open with the default app, executables and aliases are only shown in
  their folder; reveal shows the file in its folder.
- All reads run on the blocking pool. Errors are fixed phrases: `"Peroun cannot open this file
  here"`, `"The file could not be read"`, `"The file was moved or deleted"`, `"Too large to show
  here"`.

### ADR 0013

`docs/adr/0013-viewer-file-access.md`: context (viewers read files the agent wrote or read; the
webview is not trusted with paths), decision (the three sources, opaque ids with roots, relative
resources inside the root, re-checks on every read, no listing), consequences (a file outside
every known folder needs Open File…; ignored files open when asked by name).

## Interfaces

Testable without the app framework; the commands wrap them.

```rust
// access.rs
impl ViewerState {
    pub fn admit(&self, path: &str, links: &crate::ResolvedPaths, known: &[PathBuf])
        -> Result<(String, Granted), String>;
    pub fn admit_picked(&self, path: &Path) -> Result<(String, Granted), String>;
    pub fn admit_relative(&self, id: &str, rel: &str) -> Result<(String, Granted), String>;
    pub fn granted_in(&self, id: &str) -> Result<Granted, String>;
    pub fn close(&self, id: &str);
}
pub const MAX_OPEN_IDS: usize = 256;
pub const MAX_GRANTS: usize = 4096;
pub const MAX_ZIP_ENTRIES: usize = 10_000;
// kind.rs, limits in bytes
pub const TEXT_LIMIT: u64 = 10 * 1024 * 1024;
pub const IMAGE_LIMIT: u64 = 64 * 1024 * 1024;
pub const PDF_LIMIT: u64 = 200 * 1024 * 1024;
pub const DOCX_LIMIT: u64 = 50 * 1024 * 1024;
pub const NOTEBOOK_LIMIT: u64 = 64 * 1024 * 1024;
pub const PPTX_LIMIT: u64 = 200 * 1024 * 1024;
// kind.rs
pub fn detect(path: &Path, head: &[u8]) -> ViewKind;
pub fn media_type(kind: ViewKind, head: &[u8]) -> Option<&'static str>;
pub fn language_hint(path: &Path) -> Option<String>;
pub fn limit_for(kind: ViewKind) -> Option<u64>;
// read.rs
pub fn file_facts(id: String, granted: &Granted, known: &[PathBuf]) -> Result<ViewerFile, String>;
pub fn display_path(canonical: &Path) -> String;   // drops the Windows verbatim prefix
pub fn decode_text(bytes: &[u8]) -> TextContent;
pub fn read_text(granted: &Granted) -> Result<TextContent, String>;
pub fn read_bytes(granted: &Granted) -> Result<Vec<u8>, String>;
pub fn stamp(granted: &Granted) -> Option<FileStamp>;
pub fn default_action(path: &Path) -> crate::OpenAction;
```

## Tests

Rust, `app/src-tauri/tests/viewer_access.rs`, on temporary folders (canonicalised first):

- `link_paths_are_admitted`: a path a `ResolvedPaths` remembered with root `R` is admitted with
  root `R`.
- `known_folder_files_are_admitted`: a file inside a known folder is admitted with that folder as
  root; a file in a subfolder too.
- `picked_files_are_admitted`: `admit_picked` grants the file with its parent as root; a later
  `admit` of the same path succeeds with no link and no known folder.
- `paths_outside_every_root_are_refused`: a file outside all three answers `"Peroun cannot open
  this file here"`.
- `dot_dot_and_symlinks_cannot_leave_a_root`: `R/sub/../../outside.txt` and a symlink in `R`
  pointing out of it are refused (Unix; on Windows a junction where the test can make one).
- `special_files_are_refused`: a directory, a FIFO (Unix) and a name with an alternate stream
  (Windows, `names_a_stream`) are refused.
- `relative_resources_stay_in_the_root`: from `R/docs/a.md`, `img/b.png` is admitted;
  `../../secret.txt`, `/etc/hosts` (or `C:\x` on Windows), a NUL and a symlink out of `R` are
  refused.
- `relative_opens_are_granted_by_path`: after `admit_relative`, `admit` of the resolved path
  succeeds without a link or a known folder.
- `ids_are_opaque_and_closed`: ids are 32 lower-case hex characters, differ per admit, and
  `granted_in` refuses an id after `close`.
- `reads_check_the_root_again`: after admit, the file is replaced by a symlink out of the root →
  `granted_in` answers `"The file was moved or deleted"`.
- `atomic_saves_keep_the_id`: after admit, a new file written beside it and renamed over it →
  `granted_in` still answers the same path.
- `grants_are_bounded`: after 4,097 picks the first is no longer granted; after 257 admits the
  least recently used id is gone, and an id used by `granted_in` in between is kept.
- `paths_have_no_verbatim_prefix` (Windows): `display_path` of `\\?\C:\r\a.txt` is
  `C:\r\a.txt` and of `\\?\UNC\h\s\a.txt` is `\\h\s\a.txt`; `file_facts` answers that form.
- `relative_is_from_the_root`: a file `R/src/beta.ts` admitted with root `R` has `relative`
  `src/beta.ts`, also when `R` was given through a symlink (macOS `/tmp` → `/private/tmp`).
- `repo_needs_a_known_root`: a picked file in a git work tree outside every known folder has no
  `repo`; inside a known one it has `{ cwd: R, path: relative }`.

Rust, `app/src-tauri/tests/viewer_kinds.rs`, with `fixtures/viewers/**` and bytes made inline:

- `kinds_come_from_bytes`: one case per row of the spec's kind table.
- `misleading_names`: PNG bytes named `alpha.txt` → `image`; text named `beta.png` → `code`; HTML
  named `gamma.svg` → `code`; PDF bytes named `delta.docx` → `pdf`; an OLE header named
  `epsilon.xls` → `other`.
- `svg_needs_an_svg_root`: `.svg` with `<?xml …?><svg …>` → `image`; with `<html>` → `code`.
- `zip_kinds_by_part`: ZIP files written by the test with `word/document.xml`,
  `ppt/presentation.xml`, `xl/workbook.xml`, `xl/workbook.bin`, a stored `mimetype` of the ODS
  type, and none of them → `docx`, `pptx`, `table`, `table`, `table`, `other`; a ZIP with 10,001
  entries → `other`.
- `text_versus_binary`: UTF-8, UTF-16 LE with a BOM → `code`; a NUL in the first 8 KiB → `other`.
- `notebooks_by_name_and_brace`: a 100 KB `.ipynb` whose `"nbformat": 4` comes last →
  `notebook`; a `.ipynb` that does not start with `{` → `code`.
- `language_hints`: `Dockerfile` → `dockerfile`, `src/beta.TS` → `ts`, `.gitignore` →
  `gitignore`, `README` → `None`.
- `limits_per_kind`: `limit_for` answers the constants; a text file of `TEXT_LIMIT + 1` bytes is
  `too_large`, one of `TEXT_LIMIT` bytes is not.

Rust, `app/src-tauri/tests/viewer_read.rs`:

- `utf8_and_bom`, `utf16_with_bom`: each decodes and reports its encoding.
- `other_bytes_are_lossy`: Windows-1252 bytes → `lossy` with U+FFFD.
- `crlf_is_normalised_and_reported`: `a\r\nb\r\n` → `"a\nb\n"`, `crlf: true`; `a\rb` keeps `\r`.
- `text_over_the_limit_is_too_large`: `read_text` answers `"Too large to show here"`.
- `bytes_are_raw`: `read_bytes` answers the file's exact bytes.
- `stamps_change_with_the_file`: a write that changes the size gives a different stamp.
- `gone_file_has_no_stamp`: after deletion `stamp` answers `None`.
- `default_app_rule_is_the_link_rule`: `default_action` answers `Open` for `alpha.pdf`, `Reveal`
  for an executable script and for a directory, as `open_action` does.

## Steps

- [ ] Write the tests above in a sparse worktree without implementation sources (fixtures from
  P4-S1 are read-only); run `cargo nextest run -p peroun --test viewer_access --test viewer_kinds
  --test viewer_read`; they fail. Commit `test(P4-T03): …`.
- [ ] Access state and rules; kinds; reads and the commands; the dialog.
- [ ] ADR 0013 and its line in `docs/adr/README.md`.
- [ ] The tests pass; `cargo xtask check` passes.
- [ ] `feat(P4-T03): …`.
