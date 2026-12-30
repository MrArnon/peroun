---
id: P10-T03
title: "Staging and discarding in the core"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T02]
test_commit: 6c00b3bb007f5ac833ced06a66cff52bc5b13c13
feat_commit: 32feef3cc39f6e96c9d966016c42a36e3d15a4b5
---

# P10-T03: Staging and discarding in the core

Lane A, first. Spec: Goal 5, Research R5, Sections 5.1, 5.5 and 5.6, Decisions 3, 9, 10, 12 and 14;
Plan 5b's P5-T24 rebased on 1.0.0 without its filter question, with hunks added.

## Files

- Modify: `crates/peroun-git/src/{stage,step,status,changes}.rs`, `app/src-tauri/src/editor/scm.rs`
- Tests: new `crates/peroun-git/tests/{stage,hunk_steps,step}.rs`,
  `app/src-tauri/tests/scm_steps.rs`; delete `app/src-tauri/tests/stubs_10_a.rs`
- Create: `docs/adr/<n>-git-steps.md` (accepted with this task)
- Changelog: `changelog.d/source-control-staging-core.added.md`

## Behaviour

- **The runner** (`step.rs`): `run_step` runs git by argument list with `run.rs`'s switches and
  variables, plus `GIT_MERGE_AUTOEDIT=no` and `GIT_EDITOR=true`, without `GIT_OPTIONAL_LOCKS=0`,
  in its own process group (Unix) or job object (Windows) through `process-wrap`; it reads standard
  output and error into one buffer in arrival order, keeps the last `STEP_OUTPUT_MAX` bytes, strips
  colour codes; past its time, or when its `StepCancel` is set, it ends the whole group and answers
  `timed_out` or `cancelled`, with `lock_left` naming `index.lock` (`git rev-parse --git-path
  index.lock`) when one exists that did not before. The host keeps one running step per
  repository's top folder (`git rev-parse --show-toplevel`); a second answers "Git is busy in this
  repository; try again". `git_step_cancel(stepId)` sets the step's cancel.
- **Paths** (spec, Amendments from the design review, 3): `cwd` checked by `check_known` and refused
  inside `.git`; each path relative, without `..` above the folder or a `.git` component, its parent
  resolved inside the folder, its final name never resolved (a path git lists as deleted, or a
  rename's old path, need not exist); a path that exists must not be a folder on disk (read without
  following links) and must not be only a prefix of index entries ("Stage or discard folders file
  by file from the list"); not ignored by git; at most `MAX_STEP_PATHS` ("Stage these in smaller
  groups"); passed after `--literal-pathspecs` and `--`. Steps run in the repository's top folder
  (`git rev-parse --show-toplevel`) with the paths made relative to it.
- **Stage**: `git add -A -- <paths>`; a conflicted path is staged the same way ("Mark as
  resolved"). **Unstage**: `git restore --staged -- <paths>`; before the first commit `git rm
  --cached -q -- <paths>`. Every step passes `-c submodule.recurse=false`. `STEP_TIME` each.
- **Discard**: refuses a submodule-only request ("Discard a submodule's changes inside it") and
  leaves submodules (mode `160000` in `git ls-files -s`) out of a larger one, naming them; refuses
  a conflicted path; checks the lock; asks `consent.confirm_discard(names, kept, false)` (Cancel
  answers `cancelled`); then sends each current file to the `Trash` in order (a tracked file
  already deleted has nothing to send), then `git restore --worktree -- <paths>`. An untracked file
  is only sent to the Trash. When git fails after the Trash took the files: "Git could not restore
  beta.ts; your version is in the Trash". When the Trash refuses one midway, the files already sent
  are restored all the same and the answer names the rest: "Peroun could not move gamma.ts to the
  Trash; 4 files before it were discarded, and their versions are in the Trash; gamma.ts and the 7
  after it are unchanged". `NoTrash` before the first file refuses the discard, nothing changed.
  A tracked link is discarded as the link: the link itself (never its target) goes to the Trash
  where P10-S1 E1 found the system does so, else the discard refuses ("Peroun cannot move this
  link to the Trash here"); nothing is ever copied or read through a link.
- **Hunks** (Amendment 2, A54): the side's diff runs again through P10-T02's `side_diff_raw`, the
  same function and flags that made the ids the page shows (`-c diff.noprefix=false -c
  diff.mnemonicPrefix=false --src-prefix=a/ --dst-prefix=b/ --no-relative`, the top folder);
  git's raw patch bytes are split into hunks keeping "\ No newline at end of file" lines; hunk
  `index` is taken and refused unless its id (P10-T02's rule over the file header without `index`
  and the raw hunk lines) equals `hunkId` (code `changed`: "This file changed since it was shown;
  look again"). Refused with "Use the file's own actions": an untracked, binary or too-large file,
  a conflict, a mode change, a rename or copy, a link (`120000`) or a submodule (`160000`). Those
  exact bytes go on standard input, in the top folder, to `git apply --cached --whitespace=nowarn
  -`, `git apply --cached -R --whitespace=nowarn -`, or, after `confirm_discard([name], [], true)`
  and a copy of the file made create-new beside it as `<stem> (before discard)<.ext>` (" 2" up to
  " 100") and sent to the Trash, `git apply -R --whitespace=nowarn -`; a copy the Trash refuses is
  removed before the answer.
- **Answers**: `GitStep::Done { summary: None, output }`,
  `Failed { code, reason, hook: None, output }`
  with git's first line as the reason when Peroun has no line of its own, `Cancelled`; every output
  and reason masked with Plan 8's `mask_words`.

## Interfaces

Copied from P10-T02. The crate has plain functions over a checked top folder; the checks, the
consent, the Trash, the masking and the codes live in the app (spec, Amendments from the design
review, 8).

```rust
// peroun-git (plain functions; tested in the crate)
pub const MAX_STEP_PATHS: usize = 2_000;                           // stage.rs
pub const STEP_TIME: Duration = Duration::from_secs(120);          // step.rs
pub const STEP_OUTPUT_MAX: usize = 131_072;
pub struct StepOutput { pub success: bool, pub output: String, pub timed_out: bool,
    pub cancelled: bool, pub lock_left: Option<String> }
#[derive(Clone, Default)] pub struct StepCancel(/* … */);
impl StepCancel { pub fn cancel(&self); pub fn is_cancelled(&self) -> bool; }
pub fn run_step(git: &Path, top: &Path, args: &[&str], input: Option<&[u8]>, time: Duration,
    network: bool, cancel: &StepCancel) -> Result<StepOutput, GitError>;
pub fn add(git: &Path, top: &Path, paths: &[String], c: &StepCancel) -> Result<StepOutput, GitError>;
pub fn restore_staged(…) -> …; pub fn rm_cached(…) -> …; pub fn restore_worktree(…) -> …;
pub enum HunkRefusal { Changed, NotPlain, NotFound }
pub fn hunk_patch(git: &Path, top: &Path, path: &str, side: Side, index: usize, hunk_id: &str)
    -> Result<Vec<u8>, HunkRefusal>;                                // the exact bytes checked
pub enum ApplyTo { Index, IndexReverse, WorktreeReverse }
pub fn apply(git: &Path, top: &Path, patch: &[u8], to: ApplyTo, c: &StepCancel)
    -> Result<StepOutput, GitError>;
// app/src-tauri/src/editor/scm.rs (tested in app/src-tauri/tests)
pub enum GitStep { Done { summary: Option<String>, output: String },
    Failed { code: FailCode, reason: String, hook: Option<String>, output: String }, Cancelled }
pub enum FailCode { SignIn, Diverged, Rejected, Hook, Busy, Timeout, Changed, Other }
pub struct StepDeps<'a> { pub known: &'a [PathBuf], pub git: &'a Path,
    pub consent: &'a dyn EditConsent, pub trash: &'a dyn Trash, pub cancel: &'a StepCancel }
pub fn git_stage_with(deps: &StepDeps, cwd: &str, paths: &[String]) -> Result<GitStep, String>;
pub fn git_unstage_with(…) -> …; pub fn git_discard_with(…) -> …;
pub fn git_hunk_with(deps: &StepDeps, cwd: &str, path: &str, index: usize, hunk_id: &str,
    step: HunkStep) -> Result<GitStep, String>;
pub enum HunkStep { Stage, Unstage, Discard }
```

Tests make their repositories with git under a temporary `HOME`, `XDG_CONFIG_HOME` and
`GIT_CONFIG_GLOBAL`, with `GIT_CONFIG_NOSYSTEM=1`, and with `GIT_ASKPASS`, `SSH_ASKPASS`,
`GIT_SSH` and `GIT_SSH_COMMAND` removed; app tests use a `FakeTrash` of their own (it moves the path
into a temporary folder and records it, or refuses from a given call on).

## Tests

Rust, `crates/peroun-git/tests/step.rs`: `steps_run_by_argument_list` (a path holding `;`, `$()`
and a space reaches git as one argument), `a_step_past_its_time_ends_its_process_group` (a hook
that starts a sleeping child, a 2 s limit, both gone; margins of 10 s), `a_left_lock_is_named`,
`output_is_capped` (`STEP_OUTPUT_MAX` and one more byte).

Rust, `crates/peroun-git/tests/stage.rs`: `stage_adds_untracked_and_deleted`,
`unstage_before_the_first_commit_uses_rm_cached`.

Rust, `crates/peroun-git/tests/hunk_steps.rs`: `hunk_stage_applies_exactly_that_hunk`,
`hunk_unstage_reverses_it`, `hunks_keep_the_no_newline_marker`, `a_changed_file_refuses_the_hunk`,
`hunks_refuse_renames_modes_links_and_submodules`, `hunks_ignore_noprefix_and_relative_settings`
(the id taken from `git_file_diff_side`'s answer; also a file that is not UTF-8)
(`diff.noprefix=true`, and the session folder one level below the top).

Rust, `app/src-tauri/tests/scm_steps.rs`: `paths_must_stay_inside`, `folders_are_refused`,
`ignored_paths_are_refused`, `step_paths_are_capped` (2,000 and 2,001), `links_are_staged_as_links`,
`submodules_are_never_discarded`, `discard_asks_then_trashes_then_restores` (the order of the
fake's calls), `cancel_changes_nothing`, `no_trash_refuses_the_discard`,
`a_refused_trash_midway_names_what_was_done`, `hunk_discard_trashes_a_copy_first`,
`a_refused_copy_is_removed`, `the_page_never_sends_patch_text` (the commands' arguments are `cwd`,
`path`, `index` and `hunkId` only), `a_busy_repository_says_so`, `output_is_masked`,
`failures_carry_their_code`, `discarding_a_link_trashes_the_link_or_refuses` (the `FakeTrash`
records the path it is given: the link's, never the target's), `nothing_is_copied_through_a_link`.

## Steps

- [ ] Test author (blind): the tests above in a sparse worktree; they fail; `test(P10-T03)`.
- [ ] Implementer until green; `cargo xtask check`; the hosted runners' result for the process
  group test; `feat(P10-T03)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.

## From P10-S1

P10-S1's rulings (spec, Amendments from P10-S1) hold over the passages above.

- **Apply in the top folder (P4).** `git apply` run from a subfolder skips the path and exits 0;
  every apply runs in the top folder, and an answer holding "Skipped patch" fails as `changed`.
  "\ No newline at end of file" must stay in the bytes fed to it. A held `index.lock` ("File
  exists.") is `busy`; a stopped process group leaves no lock. Fixtures:
  `fixtures/release-1-1/git-failures.json`.

## From P10-T02

- **The "All" diff's ids.** `git_file_diff` (HEAD against the work tree, through
  `file_diff_context`) computes its hunks' ids from its own run in the asked folder, not through
  `side_diff_raw`, so the two agree only while both runs print the same bytes. "All" offers no hunk
  steps, so nothing depends on it yet; a step offered there reads its diff through `side_diff_raw`
  first.
