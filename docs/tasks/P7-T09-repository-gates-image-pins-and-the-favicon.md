---
id: P7-T09
title: "Repository gates, image pins and the favicon"
plan: plan-7-packaging-and-release
status: done
depends_on: [P7-T05]
test_commit: 8d265bb862fba4e5fa079938ea36b633dadf2220
feat_commit: ba50dc5c1575635dd183e8314ed9d58d595c3d6e
---

# P7-T09: Repository gates, image pins and the favicon

Lane D. Plan: `docs/plans/plan-7-packaging-and-release.md`; spec Sections 4 and 5 and Decisions
13, 14, 21 and 24. Four gate steps that keep the repository clean, and the fixes that make the
repository pass them: container bases by digest, checked downloads and the brand favicon.

## Files

- Modify: `xtask/src/{references,pins,unsafe_code,brand}.rs` (bodies; P7-T05's items keep their
  signatures), `xtask/docker/linux.Dockerfile`, `xtask/docker/windows.Dockerfile`,
  `.github/dependabot.yml`, `app/ui/index.html`, `app/ui/demo.html`, `CONTRIBUTING.md` (a short
  "Container images" section: how to read a digest and a checksum, and that the dependency bot
  proposes new digests)
- Create: `app/ui/public/favicon.svg` (a copy of `brand/mark.svg`); delete `app/ui/public/vite.svg`
  and `app/ui/public/tauri.svg`
- Tests: new `xtask/tests/{references,pins,unsafe_code,brand}.rs`
- Changelog: `changelog.d/favicon.fixed.md`: "- The app's page icon is Peroun's mark."

## Behaviour

The spec's Section 4, rule by rule, with its rule texts; and Section 5:

- `linux.Dockerfile` names `node:24-bookworm-slim` and `rust:1-bookworm`, and
  `windows.Dockerfile` names `rust:1-bookworm`, each by tag and the digest of the multi-platform
  index (`docker buildx imagetools inspect <image>:<tag>`, the `Digest:` line).
  The second stage of `linux.Dockerfile` keeps `COPY --from=node`.
- `cargo-binstall` v1.31.0 comes from its release archive
  `cargo-binstall-<arch>-unknown-linux-musl.tgz` for `x86_64` or `aarch64` (by
  `dpkg --print-architecture`), checked with `sha256sum -c` against a pinned SHA-256 per
  architecture held in the Dockerfile, unpacked into `/usr/local/cargo/bin`; the install script is
  no longer piped into a shell. The tool versions it installs stay as they are.
- The `actionlint` 1.7.12 archive is checked the same way, with the SHA-256 per architecture taken
  from that release's checksum file.
- `.github/dependabot.yml` gains `package-ecosystem: docker`, `directory: /xtask/docker`, weekly,
  commit prefix `build`, and `ignore: [{dependency-name: node, update-types:
  ["version-update:semver-major"]}]`, so it never proposes a `node` line without long-term support.
- `cargo xtask linux` and `cargo xtask windows-check` still pass on the new images (run in the
  background with progress lines; they take minutes).
- The `references` step on this repository with no private list finds nothing; nor do the other
  three steps.

## Interfaces

From the spec's [Interfaces](../specs/2026-12-29-packaging.md#interfaces):

```rust
// xtask::references
pub const SKIPPED: &[&str];          // "Cargo.lock", "package-lock.json", "THIRD_PARTY_NOTICES.md"
pub const ALLOWED_EMAILS: &[&str];   // the owner's, the trailer's, and the link test's two samples
pub const FILE_EXTENSIONS: &[&str];  // txt md png svg jpg json csv pdf rs ts tsx js
pub const SYNTHETIC_USERS: &[&str];  // "", a, demo, fake-user, me, runner, someone
pub const PRIVATE_WORDS_VAR: &str;   // "PEROUN_PRIVATE_WORDS"
pub struct Finding { pub path: String, pub line: usize, pub rule: String }
pub fn scan_text(path: &str, text: &str, words: &[String]) -> Vec<Finding>;
pub fn read_words(file: &Path) -> Result<Vec<String>, String>;
pub fn scan(root: &Path, words: &[String]) -> Result<Vec<Finding>, String>;
pub fn step(root: &Path, words_file: Option<&Path>) -> Result<Vec<String>, String>;
// xtask::pins
pub fn dockerfile_findings(path: &str, text: &str) -> Vec<Finding>;
pub fn workflow_findings(path: &str, text: &str) -> Vec<Finding>;
pub fn scan(root: &Path) -> Result<Vec<Finding>, String>;
// xtask::unsafe_code
pub struct Exception { pub krate: String, pub files: Vec<String>, pub reason: String }
pub fn exceptions(agents_md: &str) -> Result<Vec<Exception>, String>;
pub fn manifest_findings(path: &str, manifest: &str, workspace_manifest: &str, excepted: bool)
    -> Vec<Finding>;
pub fn unsafe_findings(path: &str, text: &str, files: &[String]) -> Vec<Finding>;
pub fn members(root: &Path) -> Result<Vec<String>, String>;
pub fn scan(root: &Path) -> Result<Vec<Finding>, String>;
// xtask::brand
pub const TEMPLATE_FILES: &[&str];   // vite.svg, tauri.svg, react.svg
pub const FAVICON_LINK: &str;        // <link rel="icon" type="image/svg+xml" href="/favicon.svg" />
pub fn scan(root: &Path) -> Result<Vec<Finding>, String>;
```

`line` is 1-based; a manifest finding without a line uses 1. `scan_text` applies the address
rule only when the path's file name is not in `SKIPPED`, and masks as the spec says; `scan` adds
the path findings. `step` answers "private words: not set" for `None`, the `read_words` error for
an unreadable file, and "private words: <n>" for a list, then one `<path>:<line>: <rule>` line per
finding of `scan`. `members` answers folders relative to the root, with `/` separators, sorted.
The rules are `regex` expressions (`xtask` depends on `regex` 1). A `scan(root)` over a temporary
folder needs that folder to be a git repository with the files added (`git init`, `git add`), as
the scans read `git ls-files`. The repository's own root is `Path::new(env!("CARGO_MANIFEST_DIR"))`
's parent.

## Tests

Strings the `references` step would flag are built at run time (for example
`format!("{}@{}", "someone", "elsewhere.org")`, `format!("/Users/{}", "jdoe")`), never written
literally. The `unsafe code` samples may be plain string literals: the step reads only excepted
crates, and `xtask` is not one. Below, "a private address" means such a built string.

`xtask/tests/references.rs`:

- `reserved_and_allowed_addresses_pass`: `scan_text` of lines holding `p@h.invalid`,
  `x@y.test`, `a@b.example`, `q@host.localhost`, `test@example.com`, `n@example.org`, each of
  `ALLOWED_EMAILS` in upper case, `tool@1.53.0` and `pw@127.0.0.1` finds nothing.
- `other_addresses_are_found`: a private address on line 3 gives one finding, line 3, rule
  `address <the address in lower case>`; two on one line give two.
- `file_names_are_not_addresses`: `see @a.txt`, `icons/128x128@2x.png` and `x@notes.md` find
  nothing.
- `synthetic_home_folders_pass`: `/Users/me/x`, `/Users/a b`, `/home/demo/s.mjs`, `/home/`,
  `/home/runner/work`, `C:\Users\me`, `C:/Users/someone` and `D:\\Users\\fake-user` find nothing.
- `other_home_folders_are_found`: `/Users/` + `jdoe`, `/home/` + `jdoe` and `C:\Users\` + `jdoe`
  (built) each give a finding whose rule starts with `home folder`.
- `private_words_are_found_without_showing_them`: with words `["Zorblat"]`, a line holding
  `the zorblat team` gives one finding whose rule is `a private word` and whose fields hold no
  `zorblat` in any case.
- `words_in_matches_are_not_shown`: with words `["Zorblat"]`, two separate lines: one holding
  only a private address whose domain holds `zorblat` gives exactly one finding, rule `address
  holding a private word`; one holding only a home folder whose user name is `zorblat` gives
  exactly one finding, rule `home folder holding a private word` (the masked finding replaces the
  line's `a private word` finding); no field of any finding holds `zorblat` in any case.
- `private_words_file_is_read`: `read_words` of a file with `Zorblat`, a blank line, `# note` and
  `Quux` with two spaces on each side answers `["Zorblat", "Quux"]`; of a missing file, an error
  naming its path.
- `scan_reads_tracked_text_files`: in a temporary git repository, a private address in
  `Cargo.lock`, `package-lock.json`, `THIRD_PARTY_NOTICES.md` and in a file whose first bytes hold
  a NUL gives no finding from `scan`; the same address in `notes.md` gives one, with path
  `notes.md`; a home folder (built) in `Cargo.lock` gives one; an untracked file is not read; a
  tracked file deleted from the working tree is skipped and `scan` still answers `Ok`.
- `words_in_skipped_files_and_paths_are_found`: in a temporary git repository with words
  `["Zorblat"]`: a line holding `zorblat` in `package-lock.json` gives `a private word`; a tracked
  file `docs/zorblat-notes.md` with no matching text gives one finding, line 1, rule `a private
  word in the path`, path `<a path holding a private word>`; a private address in that file gives
  a finding with that same masked path; no field of any finding holds `zorblat`.
- `step_reports_the_word_list`: on a temporary git repository with one private address in
  `notes.md`, `step(root, None)` answers `["private words: not set", "notes.md:1: address
  <the address>"]`; `step(root, Some(<missing file>))` is an error naming the file;
  `step(root, Some(<a file with two words>))` answers a first line `private words: 2`.
- `the_repository_has_no_private_references`: `scan(<repository root>, &[])` is empty.

`xtask/tests/pins.rs`:

- `digest_pinned_from_passes`: `FROM node:24-bookworm-slim@sha256:<64 hex> AS node`,
  `FROM --platform=linux/amd64 rust:1@sha256:<64 hex>` find nothing.
- `from_without_a_digest_is_found`: `FROM rust:1-bookworm`, `FROM rust@sha256:abc` (short) and
  an upper-case digest each give `FROM without a digest` on their line.
- `stage_names_pass`: `FROM node:24@sha256:<64 hex> AS build` then `FROM build` finds nothing;
  `FROM other` (no such stage) is a finding.
- `downloads_need_a_checksum`: a `RUN curl -fsSL <url> -o f \` continued by `&& tar -xzf f` is
  `download without a checksum` on the `RUN` line; with `&& echo "<sha>  f" | sha256sum -c -`
  on a continuation line it passes; `wget` the same; `sha256sum --check` passes too.
- `actions_need_a_full_sha`: `uses: actions/checkout@<40 hex> # v7` and `uses: ./local` pass;
  `uses: actions/checkout@v7`, a 39-hex SHA and `uses: owner/repo/path@main` are `action not
  pinned by SHA`.
- `the_repository_is_pinned`: `pins::scan(<repository root>)` is empty.

`xtask/tests/unsafe_code.rs`:

- `exceptions_are_read_from_agents_md`: a sample AGENTS.md with an "## Unsafe code" section, a
  sentence and a table with one row `` | `peroun-winproc` | `crates/peroun-winproc/src/windows.rs` |
  Windows job objects | `` answers one `Exception`; a second Files value after ", " is read too; a
  file with no table answers no exceptions; one with no section is an error.
- `members_come_from_the_workspace_globs`: a temporary folder whose root `Cargo.toml` has
  `[workspace] members = ["crates/*", "app"]`, with `crates/a/Cargo.toml`, `crates/b/Cargo.toml`,
  `crates/notes/` (no manifest), `app/Cargo.toml` and `fixtures/x/Cargo.toml`: `members` answers
  `["app", "crates/a", "crates/b"]`.
- `members_use_the_workspace_lints`: `manifest_findings` of a manifest with `[lints]
  workspace = true` and `excepted == false` is empty; without it, `<crate>: not on the workspace
  lints`.
- `an_excepted_crate_denies_and_documents`: with the workspace manifest's lint tables as in the
  repository, an excepted manifest holding the tables of `crates/peroun-winproc/Cargo.toml`
  (copied here: `[lints.rust]` `unsafe_code = "deny"`, `rust_2018_idioms = { level = "warn",
  priority = -1 }`, `unused_qualifications = "warn"`; `[lints.clippy]` `dbg_macro`, `todo` and
  `unimplemented` `"warn"`, `undocumented_unsafe_blocks` and `multiple_unsafe_ops_per_block`
  `"deny"`) is empty; one with `unsafe_code =
  "allow"`, one missing `undocumented_unsafe_blocks`, one missing `rust_2018_idioms`, and one with
  `[lints] workspace = true` each give `<crate>: lints differ from the exception's`.
- `unsafe_outside_the_listed_files_is_found`: for each of these texts,
  `unsafe_findings("crates/x/src/other.rs", <text>, &["crates/x/src/windows.rs".into()])` is one
  finding, rule `unsafe code outside an exception`, on the text's line: `#![allow(unsafe_code)]`,
  `#[allow(dead_code, unsafe_code)]`, `#[expect(unsafe_code)]`, `#[warn(unsafe_code)]`,
  `#[cfg_attr(windows, allow(unsafe_code))]`, `unsafe { f() }`, `unsafe fn f() {}`,
  `unsafe impl Send for T {}`, `unsafe extern "C" {}` and `unsafe trait T {}`. The same texts at
  `crates/x/src/windows.rs` give none, and so does `crates/x/tests/t.rs` holding `fn unsafe_ish()
  {}`; `crates/x/tests/t.rs` holding `unsafe { f() }` gives one.
- `the_repository_follows_the_unsafe_rule`: `unsafe_code::scan(<repository root>)` is empty, and
  `exceptions` of the repository's AGENTS.md answers exactly `peroun-winproc`.

`xtask/tests/brand.rs` (temporary git repositories, then the real one):

- `favicon_is_the_mark`: `favicon.svg` equal to `brand/mark.svg`, also when one has CRLF line ends,
  passes; one byte different is `favicon is not the brand mark`.
- `template_files_are_found`: a tracked `app/ui/public/vite.svg`, a tracked `docs/react.svg` and a
  line `href="/tauri.svg"` in `app/ui/index.html` are each `template file`.
- `html_links_the_favicon`: `index.html` without `FAVICON_LINK` is `no favicon link` on
  `app/ui/index.html`; with it, nothing.
- `the_repository_has_no_template_files`: `brand::scan(<repository root>)` is empty.

## Steps

- [ ] Test author: the four files in a sparse worktree; `test(P7-T09)`.
- [ ] Implementer: the four modules; the Dockerfiles, `dependabot.yml`, the favicon and
  `CONTRIBUTING.md`; `cargo xtask check`, then `cargo xtask linux` and `cargo xtask
  windows-check` in the background; the changelog fragment; `feat(P7-T09)`.
- [ ] Reviewer: Review Focus 5; the steps run in `--fast`; no private word in any output.
