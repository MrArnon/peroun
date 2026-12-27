---
id: P7-T10
title: "Release provenance, arm64 Linux and channels"
plan: plan-7-packaging-and-release
status: done
depends_on: [P7-T05]
test_commit: d2c07cbb5c5ffe6bf4a80b3b0020d43e19ecaeb4
feat_commit: 64342057b39f92e68935ebdae4b1238546c08a5b
---

# P7-T10: Release provenance, arm64 Linux and channels

Lane E. Plan: `docs/plans/plan-7-packaging-and-release.md`; spec Sections 6 to 8 and Decisions 2,
3, 15 to 20 and 22. The release workflow gains a dry run, a Linux arm64 row, a provenance
attestation and a Windows signing stub; `cargo xtask apt-repo` writes an apt repository's indexes;
`docs/publishing.md` gives the owner's steps for the channels that need the owner.

## Files

- Modify: `.github/workflows/release.yml`, `xtask/src/apt.rs` (bodies), `packaging/README.md`
  (an apt row), `docs/publishing.md`
- Create: `packaging/apt/peroun.sources`
- Tests: new `xtask/tests/{apt,release_workflow}.rs`
- Changelog: `changelog.d/release-provenance.added.md`: "- Every release file comes with a build
  provenance attestation: `gh attestation verify <file> --repo MrArnon/peroun` shows which
  workflow run built it."; `changelog.d/linux-arm64.added.md`: "- Linux arm64 builds: `.deb`,
  `.rpm` and AppImage." (without "and AppImage" if the dry run drops it)

## Behaviour

### Release workflow

- `on: push:` keeps `tags: ["v*"]` and adds `branches: ["release-dry/**"]`; no
  `workflow_dispatch` (spec Decision 25: the orchestrator has no token, and a dispatch needs the
  trigger on the default branch). In the build jobs, the version step compares the tag with the
  app version only when `github.ref_type` is `tag`; otherwise it reads the app version into
  `VERSION` and prints "Dry run: no tag, version <v>".
- Each matrix row gains `files`, the row's release file names with `{v}` for the version: macOS
  `Peroun_{v}_aarch64.dmg Peroun_{v}_x64.dmg`; Windows `Peroun_{v}_x64_en-US.msi
  Peroun_{v}_x64-setup.exe Peroun_{v}_x64-portable.zip`; Linux x64 `Peroun_{v}_amd64.deb
  Peroun-{v}-1.x86_64.rpm Peroun_{v}_amd64.AppImage`; Linux arm64 `Peroun_{v}_arm64.deb
  Peroun-{v}-1.aarch64.rpm Peroun_{v}_aarch64.AppImage`. A new step after the portable archive,
  "Check the release files" (`shell: bash`), writes `::notice title=release file::<name>
  <bytes>` for each file in `dist/`, then `::error::` for each name of `files` missing from
  `dist/` and each file of `dist/` not in `files`, and fails if there was one.
- The `actions/upload-artifact` step and the `release` job gain
  `if: startsWith(github.ref, 'refs/tags/v')`: a dry run publishes nothing and uploads no
  build file (the dependency steps' caches are still saved for its ref; signing and notarization
  run only when their secrets exist, as on a tag).
- A matrix row: `os: ubuntu-22.04-arm`, `name: aarch64-unknown-linux-gnu`, `targets:
  aarch64-unknown-linux-gnu`, `bundles: deb,rpm,appimage`; the Linux package step runs on it as
  on the x64 row. If the dry run shows the AppImage cannot be built there, first add `libfuse2`
  to the Linux package step and `APPIMAGE_EXTRACT_AND_RUN: "1"` to the build step's `env:` on
  Linux rows; only if it still fails do that row's bundles become `deb,rpm` (and its `files` lose
  the AppImage), and `docs/publishing.md` says so.
- The `release` job: `permissions: contents: write, id-token: write, attestations: write`; after
  the checksums step, `actions/attest-build-provenance` pinned by its full SHA (with the version in
  a comment) with `subject-path: dist/*`. No other job's permissions change. The notes' "Install"
  paragraph adds: "`gh attestation verify <file> --repo MrArnon/peroun` checks that a file was
  built by this repository's release workflow."
- Windows signing stub, on the Windows row before the build, with the secrets only in `env:`:
  without both `WINDOWS_CERTIFICATE` and `WINDOWS_CERTIFICATE_PASSWORD`, it prints "No signing
  secrets: the Windows build stays unsigned." and exits 0; with them, it writes the decoded PFX to
  `$RUNNER_TEMP`, imports it with `Import-PfxCertificate` into `Cert:\CurrentUser\My`, deletes the
  file, and writes `target/windows-sign.json` holding `bundle.windows.certificateThumbprint`,
  `digestAlgorithm: "sha256"` and, when `WINDOWS_TIMESTAMP_URL` is set, `timestampUrl`. The build
  step, when that file exists, merges it over `app/src-tauri/tauri.release.conf.json` with `node`
  into `target/release.conf.json` and builds with that; otherwise as today. No secret is echoed.
- Every action stays pinned by full SHA.

### `cargo xtask apt-repo`

The spec's "The apt files", exactly. `write_repo(version, folder, out, date)` reads
`Peroun_<version>_amd64.deb` and `Peroun_<version>_arm64.deb` from `folder` (each optional, at
least one), creates `out`, and writes `Packages`, `Packages.gz` and `Release`, answering their
paths in that order; `date` `None` takes the clock (UTC, RFC 2822, for example
`Tue, 29 Dec 2026 12:00:00 +0000`). Errors: no `.deb` found: "no Peroun_<version>_amd64.deb or
Peroun_<version>_arm64.deb in <folder>"; a member missing: "<deb>: no control.tar.gz"; the other
messages as the spec gives them. `field(control, name)` answers a field's value, compared by
name without case; continuation lines are joined with `\n`, each without its leading space. The
tar header's checksum is not checked; the test's headers may leave it blank.

`packaging/apt/peroun.sources` holds the spec's four lines.

### `docs/publishing.md`

- "Release files" gains the arm64 rows; "Cutting a release" gains the dry run before `main` is
  pushed and tagged: `git push origin HEAD:refs/heads/release-dry/<v>`; follow it on the run's
  page, or without a token through
  `https://api.github.com/repos/MrArnon/peroun/actions/runs?branch=release-dry/<v>` and the run's
  `jobs_url`; each job's file names and sizes are its annotations
  (`/repos/MrArnon/peroun/check-runs/<job id>/annotations`). Every row green and the publishing
  job skipped is a pass; then delete the branch (`git push origin :release-dry/<v>`). It also
  says what to do when the attestation or a publishing step fails on the tag: no release exists
  yet, so delete the tag (`git push origin :refs/tags/v<v>` and `git tag -d v<v>`), fix on
  `main`, push, and tag again.
- "Homebrew tap and Scoop bucket": `SHA256SUMS` is fetched with `curl -fsSL --create-dirs -o
  "/tmp/peroun-$v/SHA256SUMS" "https://github.com/MrArnon/peroun/releases/download/v$v/SHA256SUMS"`
  instead of `gh release download`, and the per-release block's two `gh repo clone` lines become
  `git clone https://github.com/MrArnon/homebrew-tap /tmp/homebrew-tap` and `git clone
  https://github.com/MrArnon/scoop-bucket /tmp/scoop-bucket`, so the per-release step needs no
  `gh`. `gh repo create` stays, as a one-time step for the owner.
- "Checking a download": `gh attestation verify <file> --repo MrArnon/peroun` and
  `sha256sum -c SHA256SUMS --ignore-missing`.
- "winget" (owner-run), replacing "winget, later":

  ```sh
  v=0.10.0
  gh release download "v$v" --repo MrArnon/peroun --pattern SHA256SUMS --dir "/tmp/peroun-$v"
  cargo xtask packages "$v" "/tmp/peroun-$v/SHA256SUMS"
  gh repo fork microsoft/winget-pkgs --clone=false
  gh repo sync MrArnon/winget-pkgs
  git clone --depth 1 --filter=blob:none --sparse https://github.com/MrArnon/winget-pkgs /tmp/winget-pkgs
  git -C /tmp/winget-pkgs sparse-checkout set manifests/p/Peroun
  git -C /tmp/winget-pkgs switch -c "peroun-$v"
  mkdir -p /tmp/winget-pkgs/manifests/p/Peroun/Peroun
  cp -R "target/packages/winget/manifests/p/Peroun/Peroun/$v" /tmp/winget-pkgs/manifests/p/Peroun/Peroun/
  ```

  then on Windows `winget validate --manifest <folder>`, `winget settings --enable
  LocalManifestFiles` (an administrator shell) and `winget install --manifest <folder>`; then
  `git -C /tmp/winget-pkgs add manifests/p/Peroun/Peroun/$v`, commit "New package: Peroun.Peroun
  version $v", `git -C /tmp/winget-pkgs push -u origin "peroun-$v"` and `gh pr create --repo
  microsoft/winget-pkgs --head "MrArnon:peroun-$v" --title "New package: Peroun.Peroun version
  $v" --body "Peroun $v from https://github.com/MrArnon/peroun/releases/tag/v$v"`. Later versions
  use the title "New version: …".
- "apt repository" (owner-run). Once: `gpg --quick-generate-key "Peroun releases
  <max.polyakov.vrn@gmail.com>" ed25519 sign 2y` and `gh release create apt --repo
  MrArnon/peroun --title "apt repository" --notes "Package indexes for apt; not a release. See
  the README." --prerelease --latest=false`.
  Per release:

  ```sh
  v=0.10.0
  gh release download "v$v" --repo MrArnon/peroun --pattern '*.deb' --dir "/tmp/peroun-$v"
  cargo xtask apt-repo "$v" "/tmp/peroun-$v" target/apt
  gpg --armor --export "Peroun releases" > target/apt/peroun.asc
  gpg --local-user "Peroun releases" --clearsign -o target/apt/InRelease target/apt/Release
  gpg --local-user "Peroun releases" --armor --detach-sign -o target/apt/Release.gpg target/apt/Release
  gh release upload apt --repo MrArnon/peroun --clobber target/apt/Packages \
    target/apt/Packages.gz target/apt/Release target/apt/InRelease target/apt/Release.gpg \
    target/apt/peroun.asc
  ```

  The container check (headless; it installs into a throwaway container only):

  ```sh
  docker run --rm debian:bookworm-slim sh -ec '
    apt-get update && apt-get install -y --no-install-recommends ca-certificates curl
    install -d /etc/apt/keyrings
    curl -fsSL https://github.com/MrArnon/peroun/releases/download/apt/peroun.asc -o /etc/apt/keyrings/peroun.asc
    curl -fsSL https://raw.githubusercontent.com/MrArnon/peroun/main/packaging/apt/peroun.sources -o /etc/apt/sources.list.d/peroun.sources
    apt-get update && apt-get install -y peroun && dpkg -s peroun | grep "^Version"'
  ```

  and, once it prints the version, the README lines to add under Linux (the same `install`,
  `curl` and `apt` commands with `sudo`).
- "The main cask repository, once signed": the tap's cask without its `caveats` block, as
  `Casks/p/peroun.rb` in a fork of `Homebrew/homebrew-cask`, `brew audit --cask --new --online
  peroun`, `brew style --fix Casks/p/peroun.rb`, and a pull request; not before notarization
  works.
- "Flathub": not planned, with the spec's reason in one sentence.
- "Signing, later" lists the Windows secrets beside the macOS ones and says the Windows path is
  untested until a certificate exists.

## Interfaces

```rust
// xtask::apt
pub struct Deb { pub asset: String, pub control: String, pub size: u64, pub sha256: String }
pub fn read_deb(path: &Path) -> Result<Deb, String>;
pub fn control_from_deb(bytes: &[u8]) -> Result<String, String>;
pub fn field(control: &str, name: &str) -> Option<String>;
pub fn packages(version: &str, debs: &[Deb]) -> String;
pub fn gzip(bytes: &[u8]) -> Vec<u8>;
pub fn release(packages: &[u8], packages_gz: &[u8], architectures: &[String], date: &str)
    -> String;
pub fn write_repo(version: &str, folder: &Path, out: &Path, date: Option<&str>)
    -> Result<Vec<PathBuf>, String>;
```

`Deb::asset` is the file name; `size` its length in bytes; `sha256` lower-case hex. `packages`
orders by the control's `Architecture`, `amd64` first.

## Tests

`xtask/tests/apt.rs` builds synthetic `.deb` files itself: an `ar` archive (`!<arch>\n`, then for
each member a 60-byte header of name padded to 16, mtime 12, owner 6, group 6, mode 8, size 10 and
`` `\n ``, the data, and one `\n` when the size is odd) holding `debian-binary` (`2.0\n`),
`control.tar.gz` (a gzip of a ustar tar with one entry `./control`: name in bytes 0 to 99,
octal size in bytes 124 to 135, the checksum field left blank) and `data.tar.gz` (an empty
tar). The control used:

```text
Package: peroun
Version: 0.10.0
Architecture: amd64
Maintainer: The Peroun Authors
Installed-Size: 1234
Depends: libwebkit2gtk-4.1-0, libgtk-3-0
Description: Desktop app for many agent sessions
 A second line.
```

- `control_is_read_from_ar_and_gzip_tar`: `control_from_deb` answers the control above; an entry
  named `control` (no `./`) is read too; an odd-sized first member is skipped by its padding.
- `other_control_compression_is_refused`: a member `control.tar.xz` gives an error naming
  `control.tar.xz`; no control member gives "no control.tar.gz".
- `control_version_must_match`: `write_repo("0.10.1", …)` over a `Peroun_0.10.1_amd64.deb` whose
  control says `0.10.0` fails with "control Version 0.10.0 is not 0.10.1".
- `packages_keep_control_order_and_add_file_fields`: `packages("0.10.0", &[deb])` is the control's
  lines in order, then `Filename: v0.10.0/Peroun_0.10.0_amd64.deb`, `Size: <the file's length>`,
  `SHA256: <its hash>`, and a final newline; `field(control, "description")` answers
  `"Desktop app for many agent sessions\nA second line."`.
- `architectures_are_ordered`: an `arm64` deb given first and an `amd64` second give the `amd64`
  stanza first, one blank line between.
- `packages_gz_is_reproducible`: `gzip` of the same bytes twice is equal, its bytes 4 to 7 (the
  time) are zero, its flags byte (3) has no file name bit, and it decompresses to the input.
- `release_lists_both_indexes`: `release(p, gz, &["amd64", "arm64"], "Tue, 29 Dec 2026 12:00:00
  +0000")` is exactly the spec's text with `Architectures: amd64 arm64` and the SHA-256 and size
  of both inputs, one space before each hash line.
- `missing_debs_fail`: an empty folder gives the "no Peroun_0.10.0_amd64.deb or …" error.
- `write_repo_writes_three_files`: with both debs and `--date`'s value, the three files exist
  in a new `out`, `Packages.gz` decompresses to `Packages`, and `Release` names both files' hashes.

`xtask/tests/release_workflow.rs` reads `.github/workflows/release.yml` as text:

- `release_workflow_shape`: it holds no `workflow_dispatch`; under `on:` the `push:` trigger
  lists `v*` under `tags` and `release-dry/**` under `branches`; a row with
  `os: ubuntu-22.04-arm` and `aarch64-unknown-linux-gnu`, and that row's `files` holds
  `Peroun_{v}_arm64.deb`; the text "Check the release files"; `actions/attest-build-provenance@`
  followed by 40 lower-case hex; `id-token: write` and `attestations: write` once each, both
  after the `release:` job's line (two spaces in); the line
  `if: startsWith(github.ref, 'refs/tags/v')` once after that job's line and once within the four
  lines before or after the `actions/upload-artifact@` line; the text "No signing secrets: the
  Windows build stays unsigned."; and every `secrets.` reference on a line of the form
  `<NAME>: ${{ secrets.<NAME> }}`.

## Steps

- [ ] Test author: both files in a sparse worktree; `test(P7-T10)`.
- [ ] Implementer: the workflow, `apt.rs`, `peroun.sources`, `packaging/README.md`,
  `docs/publishing.md`; `cargo xtask check` (actionlint included); the changelog fragments;
  `feat(P7-T10)`. The dry run itself is P7-T11's; lane E may push nothing.
- [ ] Reviewer: Review Focus 6 and 7; the publishing steps are exact and need nothing outside them.
