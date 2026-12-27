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
- `WaitForSingleObject(h, 0)` answers `WAIT_OBJECT_0` (the process exited; another holder keeps
  its object alive): `Started::Gone`; it answers `WAIT_FAILED`: `Started::Unknown`;
- otherwise `GetProcessTimes`' creation time, through `filetime_to_unix_ms`: `Started::At(ms)`,
  or `Started::Unknown` when the call fails or the time is before 1970.

The handle is closed on every path. `filetime_to_unix_ms(ticks)` takes 100 ns ticks since
1601-01-01 UTC and answers `(ticks - 116_444_736_000_000_000) / 10_000`, or `None` below that
offset. `open_error_means_gone(code)` is true for 87 only.

**Jobs.** `Job::kill_on_close()` creates an unnamed job with a null security-attributes pointer,
so its handle is not inherited by children (an inherited copy would keep the job open after the
app ends), and sets `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` alone: no breakaway limit (Decision 8).
The limit structure starts as `Default::default()`, which the `windows-sys` structures implement,
never `mem::zeroed`. `assign(pid)` opens the process with `PROCESS_SET_QUOTA | PROCESS_TERMINATE`
and adds it; a process already in another job joins as a nested job, which the targets (Windows
10 and later) allow. Children a process in the job starts later are in the job. One that asks to
break away (`CREATE_BREAKAWAY_FROM_JOB`) cannot leave it: when its parent's immediate job is
`libuv`'s (a non-detached child of `node`), it climbs to Peroun's job, starts and stays there;
when its parent is directly in Peroun's job, its start fails with access denied. `terminate()` ends
every process in the job with exit code 1. `process_ids()` lists the job's processes
(`JobObjectBasicProcessIdList` into a `Vec<usize>`, growing until the list fits, an error past
65,536 ids); the header is decoded in safe code from the buffer's words (64-bit targets only: word
0 holds the assigned count in its low half and the listed count in its high half; the ids follow
from word 1). Dropping a
`Job` closes its handle; the last handle closed ends every process still in it, and so does the
app's exit or crash, since the system closes the handles of a process that ends. `Job` is `Send`
and `Sync`. Errors are `std::io::Error::last_os_error()` with the call named in the message.

**The runtime's own job.** The sidecar, the default agent and many tools run on `node`, whose
process library, `libuv`, puts every non-detached child it starts into a job of its own process,
with `KILL_ON_JOB_CLOSE | BREAKAWAY_OK | SILENT_BREAKAWAY_OK`; inside Peroun's job that job is
nested. A process that such a child starts breaks away silently from `libuv`'s job, and the
system's rule for nested jobs ([Nested jobs](https://learn.microsoft.com/windows/win32/procthread/nested-jobs))
is that it then "breaks away from the immediate job object and from each job in the parent job
chain, moving up the hierarchy until it reaches a job that does not permit breakaway". Peroun's job
permits no breakaway, so the climb stops there and every grandchild stays in Peroun's job. With
`BREAKAWAY_OK` on Peroun's job, everything an agent's tools start would leave it. P7-T06's
`a_node_grandchild_stays_in_the_job` and P7-T07's tests hold this.

**Git Bash.** On Windows the default agent's shell tool, and often a tab, runs Git Bash, whose
runtime decides for itself whether to ask for breakaway when it starts a program. Under a job
that permits none, such a request from a shell directly in Peroun's job would fail every start.
P7-T06's `git_bash_starts_programs_in_the_job` runs `git` and `node` from Git Bash both directly
in a job and under `node`'s own job, and P2-T16 checks a tab and an agent's shell tool by hand
(Decision 31).

Each `unsafe` block holds one system call and carries a `// SAFETY:` comment saying why its
arguments are valid; handles are owned by a private type that closes them on drop and is neither
`Clone` nor `Copy`, so no handle is closed twice.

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

Console programs still attached to the tab's pseudo console already ended with the tab in 0.9.0:
dropping the `Pty` closes the pseudo console, and the system ends what is attached to it. What
the job adds is the rest: detached programs (no console), window programs, and programs whose
parent has exited, which `taskkill /T` cannot reach by parent pid.

### 4. Repository gates

Four new steps of `cargo xtask check`, each a text scan of tracked files (`git ls-files`) that
runs in under a second, so each also runs in `--fast` (Decision 21). Each reports every finding
as `<path>:<line>: <rule>` and fails when there is one.

**references** (`xtask/src/references.rs`). Tracked files that exist in the working tree (a
tracked file deleted locally is skipped, not an error), text only (a file with a NUL byte in its
first 8,192 bytes is skipped). Matching uses the `regex` crate (Decision 26).

- Addresses, in every scanned file except those whose file name is in `SKIPPED` (`Cargo.lock`,
  `package-lock.json`, `THIRD_PARTY_NOTICES.md`, which hold third parties' own addresses): every
  match of `[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(\.[A-Za-z0-9-]+)+`, compared without case, is a
  finding unless its last label is a reserved one (`invalid`, `test`, `example`, `localhost`), its
  domain is `example.com`, `example.net` or `example.org`, the address is in `ALLOWED_EMAILS`
  (`max.polyakov.vrn@gmail.com`, `noreply@anthropic.com`, `a@b.io`, `me@corp.com`), or its last
  label is a file extension of `FILE_EXTENSIONS` (`txt`, `md`, `png`, `svg`, `jpg`, `json`, `csv`,
  `pdf`, `rs`, `ts`, `tsx`, `js`), as in `@a.txt` or `128x128@2x.png`, or its last label is all
  digits, as in a pinned version (`tool@1.2.3`) or an IP address. Rule text: `address <match>`, in
  lower case.
- Home folders, in every scanned file, `SKIPPED` included (a lockfile is where a private registry
  mirror or a user folder shows up): every `/Users/<name>`, `/home/<name>` and
  `<drive>:\Users\<name>` (with `\`, `\\` or `/` as separators, drive and `Users` in any case),
  where `<name>` is the run of `[A-Za-z0-9._-]` after the prefix, is a finding unless `<name>`,
  without case, is in `SYNTHETIC_USERS` (the empty name, `a`, `demo`, `fake-user`, `me`, `runner`,
  `someone`). Rule text: `home folder <match>`.
- Private words, in every scanned file, `SKIPPED` included, and in every tracked path: when
  `PEROUN_PRIVATE_WORDS` names a file, each of its lines that is not blank and does not start with
  `#`, trimmed, is a word. A line of a scanned file that holds a word, without case, is a finding
  whose rule text is `a private word`, never the word. An address or home-folder match that holds a
  word, or any run of letters and digits of one, is reported as `address holding a private word`
  or `home folder holding a private word`, without the match, and replaces the line's `a private
  word` finding: a line gives one `a private word` finding only when none of its masked findings
  exists, so a line whose only word sits in one address or home folder gives exactly one finding.
  A tracked path that holds a word gives one finding, line 1, rule `a private word in the path`,
  and every finding of that file shows the path as `<a path holding a private word>`. So a shared
  log never shows a word of the list (Decision 27).
- The variable unset or empty: the other rules run and the step says "private words: not set".
  Set to a file that cannot be read: the step fails with the path. Set and read: it says "private
  words: <n>". The list lives outside the repository, on the owner's machine (Decision 13).

`references::step(root, words_file)` does all of this and answers the lines to print: first the
"private words" note, then one `<path>:<line>: <rule>` line per finding; or the error. `check.rs`
only reads the variable, calls `step`, prints every line, and fails on an error or when there is a
line after the note.

**image pins** (`xtask/src/pins.rs`).

- In `xtask/docker/*.Dockerfile`, every `FROM` names `<image>[:<tag>]@sha256:<64 lowercase hex>`
  (an optional `--platform=` flag and `AS <stage>` allowed), or a stage named by an earlier
  `AS`. Rule text: `FROM without a digest`. A `COPY --from=` value is held to the same rule (a
  stage's number also passes).
- In the same files, every `RUN` instruction (its continuation lines joined) that holds the word
  `curl` or `wget` also holds `sha256sum -c` or `sha256sum --check`, and every `ADD` with an
  `http://`, `https://` or `git@` source has a `--checksum=sha256:` flag. Rule text: `download
  without a checksum`.
- In `.github/workflows/*.yml` and `*.yaml`, and in every `action.yml` or `action.yaml` under
  `.github/`, every `uses:` value is a local path (`./…`) or
  `<owner>/<repo>[/<path>]@<40 lowercase hex>`. Rule text: `action not pinned by SHA`.

**unsafe code** (`xtask/src/unsafe_code.rs`). AGENTS.md's "Unsafe code" section holds a table
with the columns Crate, Files and Reason; each row is an exception. Workspace members are found by
expanding the root manifest's `[workspace] members` globs (today `crates/*`, `app/src-tauri`,
`xtask`) to folders holding a `Cargo.toml`; a tracked manifest elsewhere, such as the editor
fixture's `fixtures/editor/lsp/rust/Cargo.toml`, is not a member.

- The root manifest's `[workspace.lints.rust]` sets `unsafe_code` to `"forbid"` (as a string or
  as `level`). Rule text: `workspace unsafe_code is not forbid`, at the line of the `unsafe_code`
  key, else of the table's header, else line 1.
- Every workspace member's `Cargo.toml` has `[lints]` with `workspace = true`, except an excepted
  crate. Rule text: `<crate>: not on the workspace lints`.
- An excepted crate's manifest has no `[lints] workspace` key and its own `[lints.rust]` and
  `[lints.clippy]` tables, equal to the workspace's with `unsafe_code = "deny"` in place of
  `"forbid"`, and with `undocumented_unsafe_blocks = "deny"` and
  `multiple_unsafe_ops_per_block = "deny"` added to clippy's. Rule text: `<crate>: lints differ
  from the exception's`.
- In an excepted crate (its `src/`, `tests/`, `benches/`, `examples/` and `build.rs` alike), a
  tracked `.rs` file outside the row's Files column that holds the token `unsafe_code` (in any
  attribute: `allow`, `expect`, `warn`, a list such as `allow(dead_code, unsafe_code)`, or inside
  `cfg_attr`) or the keyword `unsafe` before `{`, `fn`, `impl`, `extern` or `trait` is a finding,
  one per line. Rule text: `unsafe code outside an exception`. The lint is `deny` there, so any of
  these forms would turn it off outside the listed files (Decision 28). Every other crate is held
  by the compiler: under `forbid`, no attribute can lower the lint.
- A row whose crate is not a workspace member is a finding: `<crate>: no such crate`.

**brand files** (`xtask/src/brand.rs`).

- `app/ui/public/favicon.svg` equals `brand/mark.svg` byte for byte after CRLF becomes LF. Rule
  text: `favicon is not the brand mark`.
- `app/ui/index.html` and `app/ui/demo.html` each hold
  `<link rel="icon" type="image/svg+xml" href="/favicon.svg" />`. Rule text: `no favicon link`.
- No tracked file is named one of `TEMPLATE_FILES` (`vite.svg`, `tauri.svg`, `react.svg`), and no
  tracked file under `app/ui/` names `/vite.svg` or `/tauri.svg`. Rule text: `template file`.

### 5. Container images

- `xtask/docker/linux.Dockerfile` names `node:24-bookworm-slim@sha256:…` and
  `rust:1-bookworm@sha256:…`, and `windows.Dockerfile` names `rust:1-bookworm@sha256:…`: tag and
  the digest of the multi-platform index, read with `docker buildx imagetools inspect
  <image>:<tag>`.
- `cargo-binstall` comes from its v1.31.0 release archive for the image's architecture
  (`x86_64-unknown-linux-musl` or `aarch64-unknown-linux-musl`), checked against a pinned SHA-256
  per architecture, instead of piping its install script into a shell. The tools it installs stay
  pinned by version (a limit).
- The `actionlint` archive is checked against a pinned SHA-256 per architecture, read from its
  release's checksum file.
- `.github/dependabot.yml` gains the `docker` ecosystem for `/xtask/docker`, weekly, commit prefix
  `build`, with `ignore: [{dependency-name: node, update-types: ["version-update:semver-major"]}]`
  so it proposes new digests and minor tags but never a `node` line without long-term support
  (Decision 14). CONTRIBUTING.md says how to refresh a checksum by hand.

### 6. Release workflow

- **Dry run** (Decisions 22 and 25). The workflow's `push` trigger lists `tags: ["v*"]` and
  `branches: ["release-dry/**"]`; there is no `workflow_dispatch`. Pushing a branch is all it takes,
  so the orchestrator, which can push branches and read the public API but holds no token, can start
  it before `main` is pushed, and it needs nothing on the default branch. On a branch the version
  step reads the app version and prints "Dry run: no tag, version <v>"; on a tag it compares as
  today. Every build row builds and runs a new step, "Check the release files", which compares
  `dist/` with the row's `files` list (a new matrix key, `{v}` replaced by the version), writes one
  `::notice title=release file::<name> <bytes>` annotation per file, and fails with `::error::`
  naming each missing or unexpected file. The upload of the row's files (`actions/upload-artifact`)
  and the whole `release` job carry `if: startsWith(github.ref, 'refs/tags/v')`, so a dry run
  publishes nothing and uploads no build file: no artifact, no release, no attestation. The build
  caches of the dependency steps are still saved for the `release-dry/*` ref (private, and no tag
  run reads them), and signing and notarization run on a dry run only when their secrets exist, as
  on a tag. The orchestrator reads the run's jobs and their conclusions, and each job's annotations
  (`/check-runs/<job id>/annotations`), from the public API without a token.
- **Linux arm64.** A matrix row on the hosted `ubuntu-22.04-arm` runner, target
  `aarch64-unknown-linux-gnu`, bundles `deb,rpm,appimage`. If the AppImage cannot be built there,
  the Linux package step first adds `libfuse2` and the build step sets
  `APPIMAGE_EXTRACT_AND_RUN=1` (the AppImage tools then run without FUSE); only if it still fails
  does that row drop `appimage`, and the limit says so. `.deb` and `.rpm` must build.
- **Provenance.** The publishing job, after writing `SHA256SUMS`, runs
  `actions/attest-build-provenance` (pinned by SHA) with `subject-path: dist/*`, and holds
  `contents: write`, `id-token: write` and `attestations: write`; no other job gains a permission.
  The release notes' "Install" paragraph names `gh attestation verify <file> --repo
  MrArnon/peroun` (Decision 3). The dry run never runs this step or the publishing ones. If one
  fails on the tag, no release exists yet, since the attestation runs before `gh release create`:
  delete the tag (`git push origin :refs/tags/v<v>` and `git tag -d v<v>`), fix on `main`, push,
  and tag again.
- **Windows signing stub.** A step on the Windows row, off unless the repository has both
  `WINDOWS_CERTIFICATE` (a base64 PFX) and `WINDOWS_CERTIFICATE_PASSWORD`: it imports the
  certificate into the runner's current-user store and writes `target/windows-sign.json` with
  `bundle.windows.certificateThumbprint`, `digestAlgorithm: "sha256"` and, when the
  `WINDOWS_TIMESTAMP_URL` secret exists, `timestampUrl`; the build step then merges it with
  `tauri.release.conf.json` into one config file. Without the secrets it prints "No signing
  secrets: the Windows build stays unsigned." and the build is unchanged. The macOS path is
  unchanged (Decision 2).
- **Release files** add `Peroun_<v>_arm64.deb`, `Peroun-<v>-1.aarch64.rpm` and
  `Peroun_<v>_aarch64.AppImage`; the arm64 row's `files` list holds them, so the dry run fails
  if a name differs, and `docs/publishing.md`'s table follows them.

### 7. Channels

- **Tap and bucket.** `cargo xtask packages` and the steps in `docs/publishing.md`, run by the
  orchestrator after each release; the step that fetches `SHA256SUMS` uses `curl` on the release's
  public download address instead of `gh release download`, and the tap and bucket are cloned
  with `git clone` over their public addresses instead of `gh repo clone`, since the orchestrator
  has no `gh`; creating them (`gh repo create`) stays a one-time owner step.
- **winget.** Owner-run (Decision 15). `docs/publishing.md` gives the exact steps: fork
  `microsoft/winget-pkgs` with `gh repo fork --clone=false` (later versions first bring the fork
  up to date with `gh repo sync MrArnon/winget-pkgs`), a shallow, blob-less, sparse clone of the
  fork (`--depth 1 --filter=blob:none --sparse`) holding only `manifests/p/Peroun/`, a branch
  `peroun-<v>`, the generated folder copied in,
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
taking the `./control` (or `control`) entry: a ustar header's name (bytes 0 to 99, up to the
first NUL) and its octal size (bytes 124 to 135); the header checksum is not checked, so a test
may leave it blank. A `control.tar.xz` or `control.tar.zst` member is
refused with "<deb>: control.tar.<ext> is not read; only control.tar.gz". The control's `Version`
must equal `<version>`, else "<deb>: control Version <x> is not <version>". `field(control,
name)` answers a field's value, compared by name without case; continuation lines are joined with
`\n`, each without its leading space.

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
// impl Drop for Job: closes the handle. Job: Send + Sync, neither Clone nor Copy.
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
/// Tracked text files of `root` (by `git ls-files`) that exist, and every tracked path.
pub fn scan(root: &Path, words: &[String]) -> Result<Vec<Finding>, String>;
/// The step's lines: "private words: not set" or "private words: <n>", then
/// `<path>:<line>: <rule>` per finding; or the error (an unreadable list names its path).
pub fn step(root: &Path, words_file: Option<&Path>) -> Result<Vec<String>, String>;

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
pub fn unsafe_findings(path: &str, text: &str, files: &[String]) -> Vec<Finding>;
/// Member folders, relative to the root, from the root manifest's `[workspace] members` globs.
pub fn members(root: &Path) -> Result<Vec<String>, String>;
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
  window program too, such as a browser started when none was running. A program that asks to
  break away (`CREATE_BREAKAWAY_FROM_JOB`, as some installers do) cannot leave Peroun's job.
  When its parent runs under `node`'s own job (most tools an agent runs), it starts and stays in
  the job. When its parent is directly in Peroun's job (a tab's shell and what that shell starts
  itself), its start fails with access denied, shown only as that program's own error; Peroun
  logs nothing. It can be started from outside Peroun (Decision 8).
- On Windows, console programs attached to a terminal tab already ended with the tab in 0.9.0;
  the job adds detached programs, window programs and programs whose parent has exited.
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
  commit; checking it needs `gh`; it says nothing about the code's safety. The release check
  confirms through the public API that each file has one; `gh attestation verify` is the owner's.
- A release dry run uploads no build file, so its files are checked by name and size in the run only;
  the installer table compares the published release with 0.9.0's.
- The apt repository lists only the newest version, amd64 and arm64; it is signed by hand and
  exists only once the owner has published it; there is no rpm repository and no Flathub.
- The references step finds addresses, home folders and the private list's words; a name of
  another shape that is on no list passes; the hosted runners run it without a list.
- The tools `cargo-binstall` installs in the gate image are pinned by version, not by checksum.

## Constraints

- Plan 1's Global Constraints, Plan 2's additions and the owner rules hold unchanged, among them:
  no network calls by the app; allowlisted licences only; no brand names in public text.
- No new third-party crate or npm package: `windows-sys` 0.61, `sha2` 0.10 and `regex` 1 are
  already in `Cargo.lock`; `flate2` is already a dependency of `xtask`.
- The orchestrator holds no token and no `gh`: it pushes branches and reads the public API
  (unauthenticated, 60 requests an hour, so once a run is found it polls only the run's
  `jobs_url`, every 3 minutes, with `If-None-Match`, and waits for `x-ratelimit-reset` after a
  `403`). Anything that needs a token
  (a workflow dispatch, a rerun, `gh attestation verify`) is the owner's.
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
  `breaking_away_is_refused` (with its child, `breakaway_helper`), `assigning_a_gone_pid_fails`,
  `a_process_in_another_job_can_join`, `a_long_process_list_is_read`,
  `a_node_grandchild_stays_in_the_job`, `breaking_away_under_node_stays_in_the_job`,
  `git_bash_starts_programs_in_the_job`.
- P7-T07: `quit_ends_what_the_sidecar_started`, `a_sidecar_that_exits_takes_its_children`;
  `start_times_start_no_powershell`, `the_sidecar_starts_without_a_window` (every system).
- P7-T08: `killing_a_terminal_ends_its_tree`, `a_dropped_terminal_ends_what_its_shell_left`,
  `a_terminal_that_exits_keeps_its_children_until_dropped`,
  `an_attached_grandchild_ends_with_the_tab`.
- P7-T09: `reserved_and_allowed_addresses_pass`, `other_addresses_are_found`,
  `file_names_are_not_addresses`, `synthetic_home_folders_pass`, `other_home_folders_are_found`,
  `private_words_are_found_without_showing_them`, `words_in_matches_are_not_shown`,
  `private_words_file_is_read`, `scan_reads_tracked_text_files`,
  `words_in_skipped_files_and_paths_are_found`, `step_reports_the_word_list`,
  `the_repository_has_no_private_references`,
  `digest_pinned_from_passes`, `from_without_a_digest_is_found`, `stage_names_pass`,
  `downloads_need_a_checksum`, `actions_need_a_full_sha`, `the_repository_is_pinned`,
  `exceptions_are_read_from_agents_md`, `members_come_from_the_workspace_globs`,
  `members_use_the_workspace_lints`, `an_excepted_crate_denies_and_documents`,
  `unsafe_outside_the_listed_files_is_found`,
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
   objects and process creation times safely. The `windows` bindings, already an app dependency,
   declare these job and process functions `unsafe fn` too, so they would save no `unsafe`; a
   job-wrapper crate would be new third-party code to review. Std's `OwnedHandle` was considered
   for the handles and not taken: building one from a raw handle is one more `unsafe` per handle,
   where a private type over the integer value needs none. One file of single-call blocks is easy
   to review. — About 150 lines of unsafe code are Peroun's; a mistake there can crash the app on
   Windows, which is why it is the plan's first review focus.
7. **One job per sidecar process and one per terminal tab, not one per agent through a launcher
   program.** — It matches Unix, where the core ends a gone agent's group at quit; it needs no
   helper binary in the bundles and no change to the sidecar's two ways of starting agents. — What
   an agent left after exiting by itself lives until its sidecar ends; a launcher on the same
   crate can be added later.
8. **Jobs end on close and permit no breakaway.** (Changed after review; it first allowed
   `BREAKAWAY_OK`.) — A crash or kill of the app then ends every child. `node`'s process library,
   `libuv`, puts each non-detached child in a nested job of its own that allows silent
   breakaway, and under the system's climb rule a grandchild then leaves every job up the chain
   that permits breakaway (Section 1); with `BREAKAWAY_OK` on Peroun's job, everything an
   agent's tools start would escape it. Without it the climb stops at Peroun's job. P7-T06's `a_node_grandchild_stays_in_the_job`
   holds it on a hosted runner. (Changed after the re-review: a breakaway request does not always
   fail.) — A program that asks to break away cannot leave Peroun's job. When its parent runs
   under `node`'s own job (most tools an agent runs), it starts and stays in the job; when its
   parent is directly in Peroun's job (a tab's shell and what that shell starts itself), its start
   fails with access denied, shown only as that program's own error, and Peroun logs nothing
   (P7-T06's `breaking_away_is_refused` and `breaking_away_under_node_stays_in_the_job`). Such a
   program is started from outside Peroun. If such programs turn out
   common, a follow-up can start them through a helper outside the job.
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
22. **A dry run of the release build on a `release-dry/<v>` branch before `main` is pushed and
    tagged.** (Changed after review: it first named a dispatch on `ci/p7-release`.) — The workflow
    gains an arm64 row, an attestation and a signing step; a failed publish after the tag is
    costlier. — One extra run of the build jobs.
23. **An interfaces task, and lane A before lanes B and C; `ci/p7-0` pushed after P7-T05.** —
    Lanes B and C call lane A's crate, and lanes D and E share `xtask`'s command list and gate;
    the Windows tests of B and C need the real crate, so they start once lane A has merged. P7-T05's
    own Windows test and its slow-stop test first run on the hosted runner from `ci/p7-0`, so lane
    A's branch does not inherit their failures. — Lanes B and C start later.
24. **The favicon is `brand/mark.svg`, copied as `app/ui/public/favicon.svg`; the template's
    files are deleted.** — The mark already exists and scales. — None.
25. **The dry run starts by pushing a branch that matches `release-dry/**`; no `workflow_dispatch`;
    a dry run publishes nothing and uploads no build file.** — A dispatch needs a token and a
    workflow file on the default branch that declares it; the orchestrator has neither, and the
    default branch still holds 0.9.0's workflow. A branch push needs only the branch. `ci/**` is not
    used because the CI workflow already runs on it. Guarding the artifact upload too means a dry
    run leaves no downloadable file for anyone. — Its files cannot be fetched for a closer look:
    names and sizes are read from the run's annotations, and the installer table and the apt layout
    check wait for the published release (Decision 29).
26. **`xtask` adds `regex = "1"` for the scan rules.** — The rules are regular expressions;
    `regex` 1.13.2 is already in the lock (MIT OR Apache-2.0), so the lock gains nothing, and
    hand-written matchers would need their own matching rules spelt out for test authors. — None.
27. **The references step never prints a word of the list: matches holding one are masked, paths
    are checked and masked, and `SKIPPED` files skip only the address rule.** — A private address
    or user folder that holds a word would otherwise print it, paths were not checked, and
    lockfiles are where a private registry mirror appears. — A masked finding takes a look at the
    file to see which name it is.
28. **The `unsafe code` step looks for the token `unsafe_code` and the keyword `unsafe` outside the
    listed files of an excepted crate, not one attribute's text.** — Under `deny`, `expect`, `warn`,
    a list or a `cfg_attr` would turn the lint off just as well. — A comment or string that holds
    the token is a finding too; such text belongs in the listed files or nowhere.
29. **Checks that need the built files run on the published release, with no token: the installer
    table from the public release listing, the apt layout check on the downloaded `.deb` files,
    and each file's attestation found through the attestations endpoint where it answers without
    a token; `gh attestation verify` is the owner's.** — The orchestrator has no token, workflow
    artifacts need one, and a dry run uploads none. — A fault found there needs a patch release;
    the apt repository is published only after the owner's own check, so no user meets it first.
30. **Windows tests identify the processes they watch by pid files and assert sets, not counts.**
    — A console program started without a window gets a console host of its own, which usually
    joins the job too, so counts of a job's processes vary. — None.
31. **(After the re-review.) Git Bash is tested directly in a job and under `node`'s job.** — It
    is the default agent's shell tool on Windows and a common tab shell, and its runtime decides
    for itself whether to ask for breakaway; `node`, `cmd` and PowerShell tell nothing about it.
    The test skips with a note where Git Bash is missing; the hosted runner has it. — If it is red,
    Decision 8 needs a helper outside the job for that shell before 0.10.0.
32. **(After the re-review.) Breakaway under `node`'s job has a test of its own,
    `breaking_away_under_node_stays_in_the_job`, beside `breaking_away_is_refused`.** — The two
    answers differ (the program starts and stays, or fails with access denied), and each is a
    user-facing limit; one test with two parts would hide which part failed. — None.
33. **(After the re-review.) Windows test commands with nested quotes go through a temporary
    `.cmd` file, and `start` always gets `""` as its title.** — `Command::args` escapes inner
    quotes as `\"`, which `cmd.exe` does not read, and `start` takes a first quoted argument as the
    window title. — None.
34. **(After the re-review.) A masked address or home-folder finding replaces the line's
    `a private word` finding.** — One finding per match keeps the count fixed for test authors
    and says the same thing once. — A line with a word both inside and outside a match shows only
    the masked finding; the file is opened anyway to find the name.
35. **(After the re-review.) Polling uses the run's `jobs_url` alone, every 3 minutes, with
    `If-None-Match`, and waits for `x-ratelimit-reset` after a `403`.** — The runs list and the
    jobs list every 2 minutes spend the whole unauthenticated budget before the annotations,
    release listings and attestation lookups. — A job's end is seen up to 3 minutes late.
36. **(After the re-review.) The `use regex as _;` line in `xtask/src/lib.rs` stays once lane D
    uses the crate.** — The file is frozen, and the line is harmless. — None.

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
6. **Checks that need a token**: `gh attestation verify` on a downloaded release file (and the
   attestation lookup, if the public endpoint asks for a token), and a rerun of a release workflow
   job that failed for a passing reason (a hosted runner's fault), from the run's page.

## Amendments from the final review

- **Workspace lint.** The `unsafe code` step also checks that the root manifest still forbids
  `unsafe_code` (the first bullet of that step), since every crate outside the exceptions relies on
  it and the excepted crate's expected tables follow the workspace's.
- **Windows home folders without case.** The drive form of the home-folder rule matches the drive
  letter and `Users` in any case, as Windows reads them (`c:\users\<name>`).
- **Parts of a word.** An address or home-folder match is masked when it holds any run of letters
  and digits of a listed word, not only the whole word, so a match that stops inside a multi-part
  word (`/Users/<first>` against `<first> <last>`) shows no part of it.
- **More image and action forms.** The `image pins` step also reads `ADD` downloads, `COPY --from=`
  images, `.yaml` workflows and composite actions' `action.yml` files under `.github/`.
- **A list that does not fit.** `process_ids()` answers an error, not a cut list, when the job
  still holds more ids than fit in 65,536.
