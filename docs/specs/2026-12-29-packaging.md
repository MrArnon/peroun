# Packaging and release (Plan 7, the remainder)

- Status: decided under the owner's delegation (2026-12-29); the owner is away and asked for the
  recommended option every time. Each call is recorded under [Decisions](#decisions).
- Task umbrella: [P7-T01](../tasks/P7-T01-packaging-and-release.md). Done before this spec:
  [P7-T02](../tasks/P7-T02-first-public-release.md) (0.4.1),
  [P7-T03](../tasks/P7-T03-windows-runtime-on-hosted-runners.md). Owner's, still open:
  [P7-T04](../tasks/P7-T04-manual-windows-terminal-check.md).
- Plan: [plan-7-packaging-and-release.md](../plans/plan-7-packaging-and-release.md).

## Intent

Peroun ships unsigned bundles for three systems from one tag, with a tap and a bucket filled from
the release checksums. What P7-T01 carried from Plan 1 is partly done. This plan finishes it:
Windows process trees end with whatever owns them, the one exception to the workspace's ban on
unsafe code is recorded and fenced by a gate, the repository keeps itself free of private names,
template files and floating image tags, each release file carries a signed statement of the run
that built it, Linux arm64 joins the release, and the channels that need the owner's own account
get ready-made files and exact commands. Release 0.10.0.

## What is already done

An audit of P7-T01's list against the code on 2026-12-29 (`lane/p7-design` at `5aadfbe`):

| Item | State | Where |
| --- | --- | --- |
| Bundles: macOS `.dmg` (both architectures), Windows `.msi`, NSIS and a portable zip, Linux `.deb`, `.rpm`, AppImage (x64) | done | `.github/workflows/release.yml` |
| Release on a `v*` tag, actions pinned by SHA, `SHA256SUMS`, notes from the changelog | done | the same |
| `THIRD_PARTY_NOTICES.md` generated from cargo metadata and the npm scan, MPL-2.0 source line, gate step `notices` | done | `xtask/src/notices.rs`, `xtask/src/check.rs` |
| Brand mark and app icons | done | `brand/`, `app/src-tauri/icons/` |
| Favicon | open: `app/ui/index.html` and `app/ui/demo.html` link the template's `/vite.svg`; `app/ui/public/` still holds `vite.svg` and `tauri.svg` | |
| Internal references | clean, with no gate: every address is the owner's, the commit trailer's, on a reserved test domain or one of two samples in a link test (`a@b.io`, `me@corp.com`); every home folder is synthetic | |
| Container bases by digest | open: `node:24-bookworm-slim` and `rust:1-bookworm` by tag; the `cargo-binstall` script and the `actionlint` archive fetched without a checksum | `xtask/docker/*.Dockerfile` |
| Windows process trees | open: `taskkill /T` by root pid, which misses a tree whose root has exited; start times read through `powershell.exe` (1 to 3 s cold); `windows-sys` declared and unused in the app | `app/src-tauri/src/agent/acp.rs`, `app/src-tauri/src/guard.rs`, `crates/peroun-pty/src/lib.rs` |
| Signing | macOS path off without secrets; none on Windows; checksums unsigned | `release.yml` |
| Bundle identifier | done: `dev.peroun.desktop` | `app/src-tauri/tauri.conf.json` |
| Tap and bucket | done: `cargo xtask packages`, pushed by the release steps | `packaging/`, `docs/publishing.md` |
| winget manifests | written, never submitted | `packaging/winget/` |
| Linux arm64 | not built, though the targets name arm64 | |
| apt repository, Flathub, the main cask repository | not started | |
| README | done; lists only shipped features | `README.md` |

## Goals

1. On Windows the sidecar and everything it starts run in one job object that the core holds, and
   each terminal tab's process tree in a job of its own; ending the owner ends the tree, even when
   the tree's root has already exited, and the app's exit or crash ends both.
2. The core reads a Windows process's start time with a system call, not through `powershell.exe`,
   and its quit waits longer than the sidecar's own stop.
3. One crate, `peroun-winproc`, holds every `unsafe` block of the workspace, recorded in ADR 0017
   and in AGENTS.md, and a gate step keeps every other crate on the workspace's `forbid`.
4. Gate steps keep the repository free of private addresses, private home folders and an optional
   private word list; container bases pinned by digest and downloads checked by checksum; actions
   pinned by full SHA; no template icon files.
5. The favicon is the brand mark.
6. Each release file and `SHA256SUMS` carry a build provenance attestation; a Windows signing
   path stays off without secrets; Linux arm64 bundles ship; the release build can run as a dry run
   without publishing.
7. An apt repository generator and owner-run steps for it; owner-run steps for the winget pull
   request; the main cask repository and Flathub decided and documented.
8. Release 0.10.0 with the tap, the bucket and the README links updated.

## Non-goals

- Signing certificates and notarization: the paths exist and stay off without secrets
  (Decision 2).
- An in-app updater: the app makes no network calls; package managers update it (Decision 5).
- A job per agent through a launcher program (Decision 7), and jobs for language servers, CLI
  runs and git runs, which keep `taskkill /T` (Decision 11).
- Unix: a child an agent starts in a new process group of its own may still outlive a stop
  (Plan 6's E5).
- A Windows arm64 build, an rpm repository, Flathub, and a submission to the main cask repository
  while the app is unsigned (Decisions 17 to 20).
- P7-T04, the manual terminal check at a Windows desktop: the owner's, unchanged.

## Design

### 1. Windows process control: `peroun-winproc`

A new crate, `crates/peroun-winproc`, is the only crate with `unsafe` code (Decision 6). It calls
the system through `windows-sys` 0.61, already in `Cargo.lock` and on the allowlist
(MIT OR Apache-2.0); its system calls are in one file, `src/windows.rs`, compiled only on Windows.
`src/lib.rs` holds the parts that are plain arithmetic, compiled and tested on every system.

**Start times.** `started(pid)` opens the process with `PROCESS_QUERY_LIMITED_INFORMATION |
SYNCHRONIZE`:

- the open fails with `ERROR_INVALID_PARAMETER` (87): `Started::Gone` (no such process);
- it fails with any other error, such as `ERROR_ACCESS_DENIED` (5): `Started::Unknown`;
- the handle is signalled (`WaitForSingleObject(h, 0)` answers `WAIT_OBJECT_0`): `Started::Gone`
  (the process exited; another holder keeps its object alive);
- otherwise `GetProcessTimes`' creation time, through `filetime_to_unix_ms`: `Started::At(ms)`,
  or `Started::Unknown` when the call fails or the time is before 1970.

The handle is closed on every path. `filetime_to_unix_ms(ticks)` takes 100 ns ticks since
1601-01-01 UTC and answers `(ticks - 116_444_736_000_000_000) / 10_000`, or `None` below that
offset. `open_error_means_gone(code)` is true for 87 only.

**Jobs.** `Job::kill_on_close()` creates an unnamed job with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE |
JOB_OBJECT_LIMIT_BREAKAWAY_OK` (Decision 8). `assign(pid)` opens the process with
`PROCESS_SET_QUOTA | PROCESS_TERMINATE` and adds it; a process already in another job joins as a
nested job, which the targets (Windows 10 and later) allow. Children a process in the job starts
later are in the job, unless they ask to break away (`CREATE_BREAKAWAY_FROM_JOB`).
`terminate()` ends every process in the job with exit code 1. `process_ids()` lists the job's
processes (`JobObjectBasicProcessIdList`, growing its buffer until the list fits).
Dropping a `Job` closes its handle; the last handle closed ends every process still in it, and so
does the app's exit or crash, since the system closes the handles of a process that ends. `Job` is
`Send` and `Sync`. Errors are `std::io::Error::last_os_error()` with the call named in the
message.

Each `unsafe` block holds one system call and carries a `// SAFETY:` comment saying why its
arguments are valid; handles are owned by a private type that closes them on drop.

### 2. The sidecar's job and start times in the core

`app/src-tauri/src/agent/host.rs` gives each sidecar process its own job on Windows. After
`spawn_sidecar` starts `node` and before the host writes the first request, it calls
`Job::kill_on_close()` and `assign(child.id())`. The sidecar starts no agent before it is asked
to, and the host holds the child's handle, so the pid cannot be reused before it joins
(Decision 9). The job lives as long as the host's record of that sidecar:

- when the sidecar ends (quit, a crash the reader sees as the end of its output, or a restart),
  the host runs the steps it runs today (the sidecar's own stop, then the pid-guarded ends of the
  recorded agents), then calls `terminate()` and drops the job, so what an agent left behind after
  exiting by itself ends too;
- when the app exits or crashes, the system closes the job's handle, which ends the tree.

A job that cannot be made or joined is logged once per sidecar at warning level ("could not hold
the sidecar's processes in a job: <error>") and the sidecar runs without one, as in 0.9.0.

`agent/acp.rs` reads Windows start times through `peroun_winproc::started`, one call per pid,
mapped onto its own `Started`; the `powershell.exe` script, its chunking and the `start_times`
parser are removed, and so is the app's direct `windows-sys` dependency. The pid guard and the
tolerance (`PID_START_TOLERANCE`, 2 s) are unchanged.

The quit waits are named: `SIDECAR_STOP_GRACE` (4 s, the wait for the sidecar to finish its own
stop of three `stopStep`s of 1 s each, plus 1 s) replaces the first 2 s wait, and `KILL_GRACE`
(2 s) stays the wait after the forced kill (Decision 12).

### 3. Terminal tabs

`peroun-pty` gives each terminal's process a job on Windows, right after the pseudo console starts
it, by its pid (`portable-pty` holds the process handle, so the pid cannot be reused first). The
tree kill that closing or killing a tab runs becomes `terminate()` on that job; dropping the
`Pty` drops the job, which ends whatever the shell left running. Without a job (it could not be
made or joined, logged once per terminal) the tab ends its tree with `taskkill /T` as in 0.9.0.
A tab whose process exits by itself keeps its job, and what it left, until the tab's `Pty` is
dropped.

### 4. Repository gates

Four new steps of `cargo xtask check`, each a text scan of tracked files (`git ls-files`) that
runs in under a second, so each also runs in `--fast` (Decision 21). Each reports every finding
as `<path>:<line>: <rule>` and fails when there is one.

**references** (`xtask/src/references.rs`). Text files only (a file with a NUL byte in its first
8,192 bytes is skipped), except `SKIPPED`: `Cargo.lock`, `package-lock.json` and
`THIRD_PARTY_NOTICES.md`, which hold third parties' own addresses.

- Addresses: every match of `[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(\.[A-Za-z0-9-]+)+`, compared without
  case, is a finding unless its last label is a reserved one (`invalid`, `test`, `example`,
  `localhost`), its domain is `example.com`, `example.net` or `example.org`, the address is in
  `ALLOWED_EMAILS` (`max.polyakov.vrn@gmail.com`, `noreply@anthropic.com`, `a@b.io`,
  `me@corp.com`), or its last label is a file extension of `FILE_EXTENSIONS` (`txt`, `md`, `png`,
  `svg`, `jpg`, `json`, `csv`, `pdf`, `rs`, `ts`, `tsx`, `js`), as in `@a.txt` or
  `128x128@2x.png`, or its last label is all digits, as in a pinned version (`tool@1.2.3`) or an
  IP address. Rule text: `address <match>`.
- Home folders: every `/Users/<name>`, `/home/<name>` and `<drive>:\Users\<name>` (with `\`, `\\`
  or `/` as separators), where `<name>` is the run of `[A-Za-z0-9._-]` after the prefix, is a
  finding unless `<name>`, without case, is in `SYNTHETIC_USERS` (the empty name, `a`, `demo`,
  `fake-user`, `me`, `runner`, `someone`). Rule text: `home folder <match>`.
- Private words: when `PEROUN_PRIVATE_WORDS` names a file, each of its lines that is not blank and
  does not start with `#` is a word; a line of a scanned file that holds a word, without case, is
  a finding whose rule text is `a private word`, never the word, so a shared log does not leak the
  list. The variable unset: the step passes on the other rules and says "private words: not set".
  Set to a file that cannot be read: the step fails with the path. The list lives outside the
  repository, on the owner's machine (Decision 13).

**image pins** (`xtask/src/pins.rs`).

- In `xtask/docker/*.Dockerfile`, every `FROM` names `<image>[:<tag>]@sha256:<64 lowercase hex>`
  (an optional `--platform=` flag and `AS <stage>` allowed), or a stage named by an earlier
  `AS`. Rule text: `FROM without a digest`.
- In the same files, every `RUN` instruction (its continuation lines joined) that holds the word
  `curl` or `wget` also holds `sha256sum -c` or `sha256sum --check`. Rule text: `download without
  a checksum`.
- In `.github/workflows/*.yml`, every `uses:` value is a local path (`./…`) or
  `<owner>/<repo>[/<path>]@<40 lowercase hex>`. Rule text: `action not pinned by SHA`.

**unsafe code** (`xtask/src/unsafe_code.rs`). AGENTS.md's "Unsafe code" section holds a table
with the columns Crate, Files and Reason; each row is an exception.

- Every workspace member's `Cargo.toml` has `[lints]` with `workspace = true`, except an excepted
  crate. Rule text: `<crate>: not on the workspace lints`.
- An excepted crate's manifest has no `[lints] workspace` key and its own `[lints.rust]` and
  `[lints.clippy]` tables, equal to the workspace's with `unsafe_code = "deny"` in place of
  `"forbid"`, and with `undocumented_unsafe_blocks = "deny"` and
  `multiple_unsafe_ops_per_block = "deny"` added to clippy's. Rule text: `<crate>: lints differ
  from the exception's`.
- In an excepted crate, `allow(unsafe_code)` appears in no tracked `.rs` file outside the row's
  Files column. Rule text: `allow(unsafe_code) outside an exception`. Every other crate is held
  by the compiler: under `forbid`, an `allow(unsafe_code)` does not build.
- A row whose crate is not a workspace member is a finding: `<crate>: no such crate`.

**brand files** (`xtask/src/brand.rs`).

- `app/ui/public/favicon.svg` equals `brand/mark.svg` byte for byte after CRLF becomes LF. Rule
  text: `favicon is not the brand mark`.
- `app/ui/index.html` and `app/ui/demo.html` each hold
  `<link rel="icon" type="image/svg+xml" href="/favicon.svg" />`. Rule text: `no favicon link`.
- No tracked file is named one of `TEMPLATE_FILES` (`vite.svg`, `tauri.svg`, `react.svg`), and no
  tracked file under `app/ui/` names `/vite.svg` or `/tauri.svg`. Rule text: `template file`.

### 5. Container images

- `xtask/docker/linux.Dockerfile` and `windows.Dockerfile` name their bases by tag and digest
  (`node:24-bookworm-slim@sha256:…`, `rust:1-bookworm@sha256:…`), the digest of the multi-platform
  index, read with `docker buildx imagetools inspect <image>:<tag>`.
- `cargo-binstall` comes from its v1.31.0 release archive for the image's architecture
  (`x86_64-unknown-linux-musl` or `aarch64-unknown-linux-musl`), checked against a pinned SHA-256
  per architecture, instead of piping its install script into a shell. The tools it installs stay
  pinned by version (a limit).
- The `actionlint` archive is checked against a pinned SHA-256 per architecture, read from its
  release's checksum file.
- `.github/dependabot.yml` gains the `docker` ecosystem for `/xtask/docker`, weekly, commit prefix
  `build`, so digests move by reviewed pull requests (Decision 14). CONTRIBUTING.md says how to
  refresh a checksum by hand.

### 6. Release workflow

- **Dry run.** `workflow_dispatch` runs the build jobs on any ref; the version check then reads
  the app version instead of the tag; the publishing job runs only for a `v*` tag
  (`if: startsWith(github.ref, 'refs/tags/v')`). The orchestrator runs it on `ci/p7-release`
  before tagging (Decision 22).
- **Linux arm64.** A matrix row on the hosted `ubuntu-22.04-arm` runner, target
  `aarch64-unknown-linux-gnu`, bundles `deb,rpm,appimage`. If the AppImage cannot be built there,
  that row drops `appimage` and the limit says so; `.deb` and `.rpm` must build.
- **Provenance.** The publishing job, after writing `SHA256SUMS`, runs
  `actions/attest-build-provenance` (pinned by SHA) with `subject-path: dist/*`, and holds
  `contents: write`, `id-token: write` and `attestations: write`; no other job gains a permission.
  The release notes' "Install" paragraph names `gh attestation verify <file> --repo
  MrArnon/peroun` (Decision 3).
- **Windows signing stub.** A step on the Windows row, off unless the repository has both
  `WINDOWS_CERTIFICATE` (a base64 PFX) and `WINDOWS_CERTIFICATE_PASSWORD`: it imports the
  certificate into the runner's current-user store and writes `target/windows-sign.json` with
  `bundle.windows.certificateThumbprint`, `digestAlgorithm: "sha256"` and, when the
  `WINDOWS_TIMESTAMP_URL` secret exists, `timestampUrl`; the build step then merges it with
  `tauri.release.conf.json` into one config file. Without the secrets it prints "No signing
  secrets: the Windows build stays unsigned." and the build is unchanged. The macOS path is
  unchanged (Decision 2).
- **Release files** add `Peroun_<v>_arm64.deb`, `Peroun-<v>-1.aarch64.rpm` and
  `Peroun_<v>_aarch64.AppImage`; the dry run confirms the exact names, and `docs/publishing.md`'s
  table follows them.

### 7. Channels

- **Tap and bucket.** Unchanged: `cargo xtask packages` and the steps in `docs/publishing.md`, run
  by the orchestrator after each release.
- **winget.** Owner-run (Decision 15). `docs/publishing.md` gives the exact steps: fork
  `microsoft/winget-pkgs` with `gh repo fork --clone=false`, a partial sparse clone of the fork
  holding only `manifests/p/Peroun/`, a branch `peroun-<v>`, the generated folder copied in,
  `winget validate --manifest <folder>` and a local `winget install --manifest <folder>` on a
  Windows machine, commit, push to the fork, and `gh pr create --repo microsoft/winget-pkgs`.
- **apt.** A flat repository whose files are assets of a release tagged `apt` in the project's
  own repository (Decision 18). Users add `packaging/apt/peroun.sources`:

  ```text
  Types: deb
  URIs: https://github.com/MrArnon/peroun/releases/download
  Suites: apt/
  Signed-By: /etc/apt/keyrings/peroun.asc
  ```

  apt reads `…/download/apt/InRelease` and `…/download/apt/Packages`; each entry's `Filename` is
  relative to the archive root, `v<version>/<asset>`, the version's own release asset. `cargo
  xtask apt-repo <version> <folder> <out> [--date <RFC 2822>]` reads `Peroun_<version>_amd64.deb`
  and `Peroun_<version>_arm64.deb` from `<folder>` (at least one), and writes `Packages`,
  `Packages.gz` and `Release` into `<out>` (below). The owner signs `Release` with a key of their
  own on their machine (`InRelease` and `Release.gpg`), uploads the files and the public key
  `peroun.asc` to the `apt` release, and adds the README lines once the container check passes.
- **The main cask repository.** Not submitted while the app is unsigned: it takes only casks that
  pass the macOS first-launch check. `docs/publishing.md` lists the steps for when notarization
  exists (Decision 19).
- **Flathub.** Not planned (Decision 20).

#### The apt files

`apt-repo` reads a `.deb` as an `ar` archive (`!<arch>\n`, 60-byte member headers, members padded
to an even length) and its `control.tar.gz` member as a gzip-compressed tar (512-byte headers),
taking the `./control` (or `control`) entry. A `control.tar.xz` or `control.tar.zst` member is
refused with "<deb>: control.tar.<ext> is not read; only control.tar.gz". The control's `Version`
must equal `<version>`, else "<deb>: control Version <x> is not <version>".

- `Packages`: one stanza per `.deb`, `amd64` before `arm64`, separated by one blank line, ending
  with a newline: the control's fields in their order (continuation lines kept), then
  `Filename: v<version>/<asset>`, `Size: <bytes>` and `SHA256: <hex>` of the `.deb`.
- `Packages.gz`: `Packages` compressed at level 9 with a zero modification time and no file name,
  so the same input gives the same bytes.
- `Release`:

  ```text
  Origin: Peroun
  Label: Peroun
  Date: <RFC 2822 date in UTC, from --date or the clock>
  Architectures: <the architectures read, space-separated, amd64 first>
  Description: Peroun releases
  SHA256:
   <hex> <size> Packages
   <hex> <size> Packages.gz
  ```

Only the newest version is listed: apt upgrades to it, and older versions stay on their release
pages.

### 8. Signing

Builds stay unsigned by the owner's choice (Decision 2). The README's "Not signed yet" note and
its first-launch steps stay. The macOS signing and notarization path and the new Windows path
turn on when the owner adds the secrets that `docs/publishing.md` names; nothing else changes.
Provenance (Section 6) is not code signing: it proves which run of the release workflow built a
file from which commit, and needs no secret.

## Interfaces

Frozen by P7-T05; lanes fill the bodies.

### `peroun-winproc` (`crates/peroun-winproc/src/lib.rs`)

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Started {
    Gone,
    At(u64),
    Unknown,
}

pub const ERROR_ACCESS_DENIED: u32 = 5;
pub const ERROR_INVALID_PARAMETER: u32 = 87;
pub const FILETIME_UNIX_EPOCH: u64 = 116_444_736_000_000_000;

/// Unix milliseconds of a FILETIME (100 ns ticks since 1601-01-01 UTC); `None` before 1970.
pub fn filetime_to_unix_ms(ticks: u64) -> Option<u64>;
/// Whether `OpenProcess` failing with `code` means there is no such process.
pub fn open_error_means_gone(code: u32) -> bool;

#[cfg(windows)]
pub use windows::{Job, started};
```

`src/windows.rs` (`#![allow(unsafe_code)]`, `#[cfg(windows)] mod windows;` in `lib.rs`):

```rust
pub fn started(pid: u32) -> Started;

pub struct Job { /* owned handle */ }
impl Job {
    pub fn kill_on_close() -> std::io::Result<Job>;
    pub fn assign(&self, pid: u32) -> std::io::Result<()>;
    pub fn terminate(&self) -> std::io::Result<()>;
    pub fn process_ids(&self) -> std::io::Result<Vec<u32>>;
}
// impl Drop for Job: closes the handle. Job: Send + Sync.
```

### Core (`app/src-tauri/src/agent/host.rs`, reached as `peroun_lib::agent::host::…`)

```rust
/// The wait for the sidecar to finish its own stop: three 1 s steps, plus 1 s.
pub const SIDECAR_STOP_GRACE: Duration = Duration::from_secs(4);
/// The wait for the agents' ends after the sidecar was killed.
pub const KILL_GRACE: Duration = Duration::from_secs(2);
```

### Repository tooling (`xtask/src/…`, reached as `xtask::…`)

```rust
// references.rs
pub const SKIPPED: &[&str] = &["Cargo.lock", "package-lock.json", "THIRD_PARTY_NOTICES.md"];
pub const ALLOWED_EMAILS: &[&str] =
    &["max.polyakov.vrn@gmail.com", "noreply@anthropic.com", "a@b.io", "me@corp.com"];
pub const FILE_EXTENSIONS: &[&str] =
    &["txt", "md", "png", "svg", "jpg", "json", "csv", "pdf", "rs", "ts", "tsx", "js"];
pub const SYNTHETIC_USERS: &[&str] = &["", "a", "demo", "fake-user", "me", "runner", "someone"];
pub const PRIVATE_WORDS_VAR: &str = "PEROUN_PRIVATE_WORDS";
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding { pub path: String, pub line: usize, pub rule: String }
pub fn scan_text(path: &str, text: &str, words: &[String]) -> Vec<Finding>;
pub fn read_words(file: &Path) -> Result<Vec<String>, String>;
/// Tracked text files of `root` (by `git ls-files`), less `SKIPPED`.
pub fn scan(root: &Path, words: &[String]) -> Result<Vec<Finding>, String>;

// pins.rs (reuses references::Finding)
pub fn dockerfile_findings(path: &str, text: &str) -> Vec<Finding>;
pub fn workflow_findings(path: &str, text: &str) -> Vec<Finding>;
pub fn scan(root: &Path) -> Result<Vec<Finding>, String>;

// unsafe_code.rs
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exception { pub krate: String, pub files: Vec<String>, pub reason: String }
pub fn exceptions(agents_md: &str) -> Result<Vec<Exception>, String>;
pub fn manifest_findings(path: &str, manifest: &str, workspace_manifest: &str, excepted: bool)
    -> Vec<Finding>;
pub fn allow_findings(path: &str, text: &str, files: &[String]) -> Vec<Finding>;
pub fn scan(root: &Path) -> Result<Vec<Finding>, String>;

// brand.rs
pub const TEMPLATE_FILES: &[&str] = &["vite.svg", "tauri.svg", "react.svg"];
pub const FAVICON_LINK: &str = r#"<link rel="icon" type="image/svg+xml" href="/favicon.svg" />"#;
pub fn scan(root: &Path) -> Result<Vec<Finding>, String>;

// apt.rs
#[derive(Clone, Debug, PartialEq, Eq)]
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

// check.rs
pub fn step_names(fast: bool) -> Vec<&'static str>;
```

`cargo xtask apt-repo <version> <folder> <out> [--date <D>]` calls `write_repo`. The gate
steps are named `references`, `image pins`, `unsafe code` and `brand files`, and run with and
without `--fast`.

No sidecar or UI interface changes.

## Limits

Named here so the verification record and the README can say them exactly.

- On Windows, what an agent left running after it exited by itself ends with its sidecar (at
  quit, at a crash or a restart of the sidecar), not when its session closes.
- On Windows, a program an agent or a terminal tab started ends with the sidecar or the tab, a
  window program too, such as a browser started when none was running; only a program that asks
  to break away from its job outlives it.
- On Windows, a child that a terminal tab's program starts in the microseconds before the core
  adds the program to its job is outside the job; `taskkill /T` no longer runs when the job
  exists, so that child outlives the tab.
- On Windows, when a job cannot be made or joined (for example under a parent job that forbids
  it), that sidecar or tab ends its tree as 0.9.0 did, with the 0.9.0 limits.
- Language servers, CLI runs and git runs still end through `taskkill /T` on Windows.
- On Unix a child an agent starts in a new process group of its own may outlive a stop (as 0.9.0).
- Builds are unsigned: the macOS and Windows first-launch steps in the README stay; the Windows
  signing path is untested until a certificate exists; no listing in the main cask repository.
- No Windows arm64 build: Windows on arm64 runs the x64 build under emulation.
- A provenance attestation proves which run of the release workflow built a file from which
  commit; checking it needs `gh`; it says nothing about the code's safety.
- The apt repository lists only the newest version, amd64 and arm64; it is signed by hand and
  exists only once the owner has published it; there is no rpm repository and no Flathub.
- The references step finds addresses, home folders and the private list's words; a name of
  another shape that is on no list passes.
- The tools `cargo-binstall` installs in the gate image are pinned by version, not by checksum.

## Constraints

- Plan 1's Global Constraints, Plan 2's additions and the owner rules hold unchanged, among them:
  no network calls by the app; allowlisted licences only; no brand names in public text.
- No new third-party crate or npm package: `windows-sys` 0.61 and `sha2` 0.10 are already in
  `Cargo.lock`; `flate2` is already a dependency of `xtask`.
- Every check an agent runs is headless: never take the active window from the browser the owner
  uses, never run a built app binary, never open an app window; on Windows, test children start
  with `CREATE_NO_WINDOW` (`0x0800_0000`) or inside the pseudo console.
- Windows-only tests run on the hosted Windows runner from branches the orchestrator pushes
  (`ci/p7-*`), as Plan 6 did; lanes never push. `cargo xtask windows-check` compiles and lints
  them locally.
- Tests that wait for a process to end poll every 100 ms for up to 30 s; tests that need a process
  alive first wait up to 30 s for it to appear. No test asserts a duration tighter than 1 s of
  margin on a hosted runner.
- Strings that would be findings of the references step are built at run time in tests (for
  example `format!("/Users/{}", "jdoe")`), never written literally, and task files describe them
  in words.

## Tests

Names per task; each task file gives the full behaviour.

- P7-T05: `winproc_arithmetic_is_declared`, `winproc_windows_api_is_declared` (Windows),
  `host_graces_are_named`, `quit_waits_for_a_slow_sidecar_stop`, `gate_lists_the_new_steps`,
  `apt_repo_is_a_command`.
- P7-T06: `filetime_converts_at_and_after_the_epoch`, `filetime_before_1970_is_none`,
  `open_errors_classify`, `a_live_child_has_its_start_time`, `an_exited_child_is_gone`,
  `a_pid_that_never_existed_is_gone`, `start_times_are_quick`, `children_join_the_job`,
  `terminating_a_job_ends_child_and_grandchild`, `dropping_a_job_ends_what_is_left`,
  `breaking_away_on_request_leaves_the_job`, `assigning_a_gone_pid_fails`,
  `a_process_in_another_job_can_join`.
- P7-T07: `quit_ends_what_the_sidecar_started`, `a_sidecar_that_exits_takes_its_children`.
- P7-T08: `killing_a_terminal_ends_its_tree`, `a_dropped_terminal_ends_what_its_shell_left`,
  `a_terminal_that_exits_keeps_its_children_until_dropped`.
- P7-T09: `reserved_and_allowed_addresses_pass`, `other_addresses_are_found`,
  `file_names_are_not_addresses`, `synthetic_home_folders_pass`, `other_home_folders_are_found`,
  `private_words_are_found_without_showing_them`, `private_words_file_is_read`,
  `skipped_and_binary_files_are_not_read`, `the_repository_has_no_private_references`,
  `digest_pinned_from_passes`, `from_without_a_digest_is_found`, `stage_names_pass`,
  `downloads_need_a_checksum`, `actions_need_a_full_sha`, `the_repository_is_pinned`,
  `exceptions_are_read_from_agents_md`, `members_use_the_workspace_lints`,
  `an_excepted_crate_denies_and_documents`, `allow_outside_the_listed_files_is_found`,
  `the_repository_follows_the_unsafe_rule`, `favicon_is_the_mark`, `template_files_are_found`,
  `html_links_the_favicon`, `the_repository_has_no_template_files`.
- P7-T10: `control_is_read_from_ar_and_gzip_tar`, `other_control_compression_is_refused`,
  `control_version_must_match`, `packages_keep_control_order_and_add_file_fields`,
  `architectures_are_ordered`, `packages_gz_is_reproducible`, `release_lists_both_indexes`,
  `missing_debs_fail`, `write_repo_writes_three_files`, `release_workflow_shape`.

## Decisions

Made on 2026-12-29 under the owner's delegation; each is decision — why — cost if wrong.

1. **Version 0.10.0.** — No owner note asks for 1.0.0, and Plan 6b, Plan 8, signing and the manual
   Windows terminal check (P7-T04) are still open; 1.0.0 should mean checked by hand on every
   system. — None: a later release can be 1.0.0.
2. **Stay unsigned; keep the macOS signing and notarization path off without secrets, and add a
   Windows path the same way.** — The owner's choice: no certificates and no paid services. — First
   launches need the README's steps; the main cask repository stays closed (Decision 19); the
   Windows path is untested until a certificate exists.
3. **Build provenance attestations for every release file and `SHA256SUMS`, instead of signed
   checksums.** — Free for a public repository, keyless, no secret to keep, and it ties each file to
   the workflow run and commit. — Checking needs `gh`; if the service goes away, the step is
   dropped and the checksums remain.
4. **No release pull request: the `chore(<id>): release <v>` commit on `main`, then the tag.** — One
   maintainer; the workflow already refuses a tag that differs from the app version. — None.
5. **No in-app updater.** — The app makes no network calls; Homebrew, Scoop, winget and apt
   update it. — Users of a `.dmg`, `.msi`, AppImage or the portable zip update by hand.
6. **One crate, `peroun-winproc`, over `windows-sys`, holds the workspace's only `unsafe` code
   (ADR 0017, AGENTS.md, the `unsafe code` step).** — `windows-sys` is already in the lock under
   MIT OR Apache-2.0, so no new third-party code ships; no crate on the allowlist wraps both job
   objects and process creation times safely, and a job wrapper would pull the larger `windows`
   bindings and still leave the time to unsafe code; one file of single-call blocks is easy to
   review. — About 150 lines of unsafe code are Peroun's; a mistake there can crash the app on
   Windows, which is why it is the plan's first review focus.
7. **One job per sidecar process and one per terminal tab, not one per agent through a launcher
   program.** — It matches Unix, where the core ends a gone agent's group at quit; it needs no
   helper binary in the bundles and no change to the sidecar's two ways of starting agents. — What
   an agent left after exiting by itself lives until its sidecar ends; a launcher on the same
   crate can be added later.
8. **Jobs end on close and let a child break away only when it asks.** — A crash or kill of the app
   then ends every child; a program that asks to outlive its parent (an installer, a browser's
   broker) still starts, where a job without `BREAKAWAY_OK` would make its start fail. — Such a
   program outlives the tab or the sidecar.
9. **A process joins its job right after it starts, by pid.** — The standard library and the pty
   library start processes without a suspended start; the spawner holds the handle, so the pid
   cannot be reused; the sidecar starts nothing before its first request and a shell nothing before
   input. — A child started in those microseconds escapes (a limit).
10. **Start times by `GetProcessTimes`; the `powershell.exe` path is removed.** — 1 to 3 s per cold
    call, which let the app exit before `taskkill` ran. — None.
11. **Language servers, CLI runs and git runs keep `taskkill /T`.** — P7-T01 names terminal and
    agent trees; the others are short or owned by one request. — Their leftovers on Windows can
    outlive the app; a follow-up can put them in an app-wide job.
12. **`SIDECAR_STOP_GRACE` 4 s for the sidecar's own stop; `KILL_GRACE` 2 s after the forced
    kill.** — The core's backstop no longer cuts the sidecar's three 1 s stop steps short (Plan 6's
    follow-up). — A quit with a hung sidecar takes up to 6 s instead of 4 s.
13. **A `references` step with generic rules and an optional private word list kept outside the
    repository.** — The names to keep out must never be written into the repository, so the gate
    can only hold shapes (addresses, home folders) and read the rest from the owner's machine. — A
    name of another shape that is on no list passes.
14. **Container bases pinned by digest and refreshed by the dependency bot's `docker` ecosystem;
    downloads checked by SHA-256.** — The gate image is then the same on every machine, and a
    changed upstream file fails the build instead of running. — A weekly pull request to review;
    the tools `cargo-binstall` installs stay pinned by version only.
15. **winget, apt signing and the certificates are owner-run; the tap and the bucket stay with the
    orchestrator.** — The first three act in a third party's repository or need the owner's
    identity or key; the tap and bucket are the owner's repositories that the release steps
    already update. — winget and apt wait until the owner acts.
16. **Linux arm64 bundles on the hosted arm64 runner.** — The targets name arm64, and the runner is
    free for public repositories. — A longer release; if the AppImage cannot be built there it is
    dropped for arm64 and named.
17. **No Windows arm64 build.** — Windows on arm64 runs the x64 build under emulation, and native
    arm64 runners are in preview. — Slower on arm64 Windows machines.
18. **apt: a flat repository on a release tagged `apt` in the project's repository, newest version
    only, signed on the owner's machine; no rpm repository.** — Free, no extra hosting, no size
    limit of a pages site, no key in the workflow; one repository channel is enough for now. — The
    owner signs each release by hand; if apt does not follow the release page's redirect, the
    container check fails and the README gets no apt lines.
19. **No submission to the main cask repository while unsigned.** — It accepts only casks that pass
    the macOS first-launch check; an unsigned cask is refused or removed. — Users add the tap.
20. **No Flathub.** — Peroun runs the owner's own programs (agent CLIs, git, shells, language
    servers); a sandbox needs a permission to run host programs, which defeats it and its review.
    — No listing in a Linux software centre; `.deb`, `.rpm` and AppImage cover the systems.
21. **The four new steps run in `--fast` too.** — Text scans under a second. — None.
22. **A dry run of the release build on `ci/p7-release` before the tag.** — The workflow gains an
    arm64 row, an attestation and a signing step; a failed publish after the tag is costlier. — One
    extra run of the build jobs.
23. **An interfaces task, and lane A before lanes B and C.** — Lanes B and C call lane A's crate,
    and lanes D and E share `xtask`'s command list and gate; the Windows tests of B and C need the
    real crate, so they start once lane A has merged. — Lanes B and C start later.
24. **The favicon is `brand/mark.svg`, copied as `app/ui/public/favicon.svg`; the template's
    files are deleted.** — The mark already exists and scales. — None.

## Owner-run steps

None of these blocks 0.10.0; `docs/publishing.md` (P7-T10) holds the exact commands, and the
verification record lists them under "Open: owner".

1. **winget**: submit the generated manifest folder as a pull request to `microsoft/winget-pkgs`
   from the owner's account, after `winget validate` and a local install on Windows.
2. **apt**: once, make a signing key and the `apt` release; per release, run `cargo xtask
   apt-repo`, sign `Release`, upload, run the container check, then add the README's apt lines.
3. **Signing**: when certificates exist, add the macOS secrets (`APPLE_CERTIFICATE`,
   `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`,
   `APPLE_TEAM_ID`) or the Windows ones (`WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD`,
   `WINDOWS_TIMESTAMP_URL`); then the main cask repository steps.
4. **Private word list**: keep a file of the names that must never appear and point
   `PEROUN_PRIVATE_WORDS` at it in the shell that runs `cargo xtask check`.
5. **P7-T04 and P2-T16**: the manual checks at a Windows desktop, now with the process-tree rows.
