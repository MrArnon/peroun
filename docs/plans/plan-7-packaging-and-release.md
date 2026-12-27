# Packaging and Release Implementation Plan (Plan 7, the remainder)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to
> implement this plan task by task, with the blind-test protocol. Each task's status and its full
> detail live in `docs/tasks/<id>-<slug>.md`; this plan carries the rules shared by all of them.

**Goal:** on Windows the sidecar's and each terminal tab's process trees live in job objects that
end with their owner, start times come from a system call, and the quit waits for the sidecar's
own stop; the one crate allowed `unsafe` code is recorded and fenced; gate steps keep private
references, floating image tags, unpinned actions and template icons out; each release file
carries a provenance attestation, Linux arm64 ships, the release build has a dry run, and the
channels that need the owner get ready-made files and commands. Release 0.10.0.

**Architecture:** a new crate, `peroun-winproc`, wraps the few Windows calls (job objects, process
times) over `windows-sys` in one file of single-call `unsafe` blocks; the core gives each sidecar a
job and reads start times through it; `peroun-pty` gives each terminal a job. `xtask` gains four
text-scan gate steps and an `apt-repo` command; the release workflow gains a dry run, an arm64
row, an attestation and a Windows signing stub.

**Tech stack:** as before; one new workspace crate; no new third-party crate or npm package
(`windows-sys` 0.61 and `sha2` 0.10 are in the lock already).

**Spec:** `docs/specs/2026-12-29-packaging.md` (decided under the owner's delegation, with its
[Decisions](../specs/2026-12-29-packaging.md#decisions),
[Limits](../specs/2026-12-29-packaging.md#limits) and
[Owner-run steps](../specs/2026-12-29-packaging.md#owner-run-steps)).

## Global Constraints

Plan 1's Global Constraints, Plan 2's additions and the owner rules apply unchanged; the spec's
[Constraints](../specs/2026-12-29-packaging.md#constraints) add:

- No new third-party dependency.
- Every check is headless: never take the active window from the owner's browser, never run a
  built app binary, never open an app window; Windows test children start with
  `CREATE_NO_WINDOW` or inside the pseudo console.
- Windows-only tests run on the hosted Windows runner from `ci/p7-*` branches that the
  orchestrator pushes; lanes never push. `cargo xtask windows-check` compiles and lints locally.
- Waits in tests: poll every 100 ms for up to 30 s; no assertion tighter than 1 s of margin.
- Strings the `references` step would flag are built at run time in tests and described in words
  in docs.

## Review Focus

Each item names the tests that hold it; "review only" marks what no test can see.

1. `crates/peroun-winproc/src/windows.rs`: each `unsafe` block holds one system call and a
   `// SAFETY:` comment (review only; clippy's `undocumented_unsafe_blocks` and
   `multiple_unsafe_ops_per_block` deny the rest); every handle is owned by a type that closes it
   on drop, on every path, and is neither `Clone` nor `Copy`; the job handle is not inheritable;
   the job permits no breakaway; the process-id buffer grows from 64 ids, doubling, to at most
   65,536. Tests: P7-T06's `tests/jobs.rs`, among them `a_node_grandchild_stays_in_the_job`,
   `breaking_away_is_refused`, `breaking_away_under_node_stays_in_the_job`,
   `git_bash_starts_programs_in_the_job` and `a_long_process_list_is_read`.
2. No `unsafe` and no `unsafe_code` attribute anywhere else; ADR 0017 and the AGENTS.md row exist
   before the crate; the `unsafe code` step is green on `main`. Tests: P7-T09's
   `unsafe_outside_the_listed_files_is_found` and `the_repository_follows_the_unsafe_rule`.
3. The sidecar joins its job before the host's first request (review only; the tests see only
   that its grandchildren end); the job ends after the sidecar's own stop and the recorded agents'
   ends (`quit_ends_what_the_sidecar_started`, `a_sidecar_that_exits_takes_its_children`); a job
   that fails falls back to 0.9.0's behaviour with one warning (review only: no test can make the
   system refuse a job); reading start times starts no `powershell.exe`
   (`start_times_start_no_powershell`); the sidecar still starts without a window
   (`the_sidecar_starts_without_a_window`) (P7-T07).
4. A terminal's kill terminates its job; dropping its `Pty` ends what the shell left; without a
   job, `taskkill /T` as before (the last part review only). Tests: P7-T08's
   `killing_a_terminal_ends_its_tree`, `a_dropped_terminal_ends_what_its_shell_left` and
   `an_attached_grandchild_ends_with_the_tab`.
5. The `references` step never prints a private word, and no list of private words enters the
   repository; the scan of the repository is clean. Tests: P7-T09's
   `private_words_are_found_without_showing_them`, `words_in_matches_are_not_shown`,
   `words_in_skipped_files_and_paths_are_found`, `step_reports_the_word_list` and
   `the_repository_has_no_private_references`.
6. Release workflow: `id-token: write` and `attestations: write` only on the publishing job; the
   upload and the publishing job run only for `v*` tags, and a `release-dry/**` push builds every
   row, publishes nothing and uploads no build file; the signing steps never print a secret and
   change nothing without them (review only for the secrets); every action pinned by full SHA. Tests:
   `release_workflow_shape`, `the_repository_is_pinned` (P7-T10, P7-T09).
7. `apt-repo` writes byte-identical files for the same input (`packages_gz_is_reproducible`,
   `write_repo_writes_three_files`); no key, passphrase or signature step in the repository or
   the workflow (review only) (P7-T10).

## Owner decisions

The owner set the scope (`docs/tasks/P7-T01-packaging-and-release.md`), chose to ship unsigned on
2026-12-24, and delegated every other call; the spec's
[Decisions](../specs/2026-12-29-packaging.md#decisions) record each as decision — why — cost if
wrong. Outward-facing steps (winget, apt signing, certificates) stay the owner's
([Owner-run steps](../specs/2026-12-29-packaging.md#owner-run-steps)).

## Lanes

No two lanes edit the same file; tasks within a lane run in the order listed, and `depends_on`
records that order.

| Lane | Tasks | Files the lane owns |
| --- | --- | --- |
| 0 — interfaces | P7-T05 | the files P7-T05 lists |
| A — Windows process control | P7-T06 | the bodies in `crates/peroun-winproc/src/{lib,windows}.rs`; tests: new `crates/peroun-winproc/tests/{times,jobs}.rs` |
| B — the core (after lane A merges) | P7-T07 | `app/src-tauri/src/agent/{host,acp}.rs` (not the two constants), `app/src-tauri/src/guard.rs`, `app/src-tauri/src/lib.rs` (its `use peroun_winproc as _;` line only); tests: new `app/src-tauri/tests/{agent_windows_trees,windows_sources}.rs`, `app/src-tauri/tests/fake-sidecar-tree.mjs`; `changelog.d/windows-agent-trees.fixed.md` |
| C — terminal tabs (after lane A merges) | P7-T08 | `crates/peroun-pty/src/lib.rs`; tests: new `crates/peroun-pty/tests/windows_tree.rs`; `changelog.d/windows-terminal-trees.fixed.md` |
| D — repository gates | P7-T09 | `xtask/src/{references,pins,unsafe_code,brand}.rs`, `xtask/docker/*.Dockerfile`, `.github/dependabot.yml`, `app/ui/public/**`, `app/ui/{index,demo}.html`, `CONTRIBUTING.md`; tests: new `xtask/tests/{references,pins,unsafe_code,brand}.rs`; `changelog.d/favicon.fixed.md` |
| E — release and channels | P7-T10 | `.github/workflows/release.yml`, `xtask/src/apt.rs`, `packaging/apt/**`, `packaging/README.md`, `docs/publishing.md`; tests: new `xtask/tests/{apt,release_workflow}.rs`; `changelog.d/{release-provenance,linux-arm64}.added.md` |
| — (after the lanes) | P7-T11 | `docs/verification/plan-7.md`, `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CONTEXT.md`, `docs/architecture.md`, `README.md`, `CHANGELOG.md`, `changelog.d/**`, version files, `docs/tasks/**` front matter |

Order: P7-T05 starts on `main` after 0.9.0 (P6-T13). The orchestrator pushes its merged `main` as
`ci/p7-0`, so its Windows and slow-stop tests first run on the hosted runner there and lane A's
branch does not inherit their failures. Then lanes A, D and E start at once. Lanes B
and C start from `main` once lane A has merged: their Windows tests need the real crate. Each lane
merges after its own final `cargo xtask check` on a rebase onto `main`, and, for lanes A, B and C,
after the hosted Windows runner is green on the lane's `ci/p7-<lane>` branch. P7-T11 starts after
every lane has merged.

Frozen after P7-T05: every `Cargo.toml`, `Cargo.lock`, the signatures and constants of
`crates/peroun-winproc/src/lib.rs` and `src/windows.rs`, `xtask/src/{lib,main,check}.rs`,
`SIDECAR_STOP_GRACE` and `KILL_GRACE` in `app/src-tauri/src/agent/host.rs`, `AGENTS.md`,
`docs/adr/0017-windows-process-control.md`, `docs/adr/README.md`, `deny.toml`, `typos.toml`,
`THIRD_PARTY_NOTICES.md` and `app/src-tauri/tauri*.json`. A lane that needs a change there
reports it, and the orchestrator makes it on `main` and rebases the lanes.

Cross-lane facts that hold without shared files:

- `peroun-winproc`'s API is the spec's [Interfaces](../specs/2026-12-29-packaging.md#interfaces);
  from P7-T05 it compiles on every system with stub bodies (`Started::Unknown`, `None`, `false`,
  and an `io::Error` "not available yet" from every `Job` method). Lanes B and C use only that API.
- `app/src-tauri` and `peroun-pty` depend on `peroun-winproc` on Windows only, for code and for
  tests; the app's direct `windows-sys` dependency is gone from P7-T05 (it was unused).
- The four gate steps and the `apt-repo` command are registered by P7-T05 and call stubs that
  find nothing and write nothing; lanes D and E fill the modules and never edit
  `check.rs`, `main.rs` or `lib.rs`.
- `references::Finding` is the one finding type of the four steps; lane D owns it.
- The `references` step's output is `references::step`'s (frozen signature, lane D's body);
  `check.rs` only reads `PEROUN_PRIVATE_WORDS`, calls it, prints its lines and fails on an error
  or on any line after the first.
- Lane E's new action in `release.yml` is pinned by full SHA, which lane D's `image pins` step
  checks once both have merged.

---

### P7-T05: Interfaces (lane 0)

ADR 0017 and the AGENTS.md "Unsafe code" row; the `peroun-winproc` crate with its own lint
tables and the frozen API as stubs; the manifests (`app/src-tauri` drops `windows-sys` and adds
`peroun-winproc` on Windows, `peroun-pty` adds it on Windows; `xtask` adds `sha2` and `regex`);
the two host constants; the four gate steps, `references::step`, `step_names` and the `apt-repo`
command, registered over stubs; `ci/p7-0` pushed after the merge.
**Tests:** `winproc_arithmetic_is_declared`,
`winproc_windows_api_is_declared`, `host_graces_are_named`, `quit_waits_for_a_slow_sidecar_stop`,
`gate_lists_the_new_steps`, `apt_repo_is_a_command`.

### P7-T06: Windows process control (lane A)

`started`, the arithmetic helpers and `Job` in `peroun-winproc`. **Tests:**
`filetime_converts_at_and_after_the_epoch`, `filetime_before_1970_is_none`,
`open_errors_classify`, `a_live_child_has_its_start_time`, `an_exited_child_is_gone`,
`a_pid_that_never_existed_is_gone`, `start_times_are_quick`, `children_join_the_job`,
`terminating_a_job_ends_child_and_grandchild`, `dropping_a_job_ends_what_is_left`,
`breaking_away_is_refused` (with its child, `breakaway_helper`), `assigning_a_gone_pid_fails`,
`a_process_in_another_job_can_join`, `a_long_process_list_is_read`,
`a_node_grandchild_stays_in_the_job`, `breaking_away_under_node_stays_in_the_job`,
`git_bash_starts_programs_in_the_job`.

### P7-T07: The sidecar's job and start times (lane B, after lane A)

The sidecar joins a job before the first request and the job ends with the sidecar; start times
through `peroun_winproc::started`; the `powershell.exe` reader removed.
**Tests:** `quit_ends_what_the_sidecar_started`, `a_sidecar_that_exits_takes_its_children`,
`start_times_start_no_powershell`, `the_sidecar_starts_without_a_window`.

### P7-T08: Terminal trees on Windows (lane C, after lane A)

A job per terminal; kill terminates it, drop ends what is left, `taskkill /T` without one.
**Tests:** `killing_a_terminal_ends_its_tree`, `a_dropped_terminal_ends_what_its_shell_left`,
`a_terminal_that_exits_keeps_its_children_until_dropped`,
`an_attached_grandchild_ends_with_the_tab`.

### P7-T09: Repository gates, image pins and the favicon (lane D)

The `references`, `image pins`, `unsafe code` and `brand files` steps; the Dockerfiles by digest
with checked downloads; the dependency bot's `docker` entry; the favicon. **Tests:** the
twenty-eight names in the spec's [Tests](../specs/2026-12-29-packaging.md#tests) for P7-T09.

### P7-T10: Release provenance, arm64 Linux and channels (lane E)

The `release-dry/**` dry run, the arm64 row, the attestation, the Windows signing stub;
`cargo xtask apt-repo`
and `packaging/apt/peroun.sources`; `docs/publishing.md` with the winget, apt, main cask and
Flathub sections. **Tests:** `control_is_read_from_ar_and_gzip_tar`,
`other_control_compression_is_refused`, `control_version_must_match`,
`packages_keep_control_order_and_add_file_fields`, `architectures_are_ordered`,
`packages_gz_is_reproducible`, `release_lists_both_indexes`, `missing_debs_fail`,
`write_repo_writes_three_files`, `release_workflow_shape`.

### P7-T11: Verification and 0.10.0 (after the lanes)

- [ ] Gates on merged `main`; the hosted Windows runner; the release dry run from a
  `release-dry/0.10.0` push; the binary table against 0.9.0.
- [ ] The references step with a private list in `/tmp`; the product-name sweep; one headless
  browser load of the demo for the favicon.
- [ ] `docs/verification/plan-7.md`; P2-T16 rows; `CONTEXT.md`, architecture, README.
- [ ] Changelog; version 0.10.0; push, tag `v0.10.0`, release workflow; then, on the published
  files, the installer table, the attestation lookup and the apt layout check; tap, bucket,
  README links.

## Deferred

A job per agent through a launcher program (spec Decision 7); an app-wide job for language
servers, CLI runs and git runs (Decision 11); a Windows arm64 build (Decision 17); an rpm
repository (Decision 18); the main cask repository once signed (Decision 19); Flathub
(Decision 20); an in-app updater (Decision 5); Unix children in a process group of their own
(Plan 6's E5). Plan 6b (P6-T14) and Plan 8 (P8-T01) are unchanged.
