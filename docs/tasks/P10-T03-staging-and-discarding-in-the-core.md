---
id: P10-T03
title: "Staging and discarding in the core"
plan: plan-10-release-1-1
status: todo
depends_on: [P10-T02]
test_commit: null
feat_commit: null
---

# P10-T03: Staging and discarding in the core

Lane A, first. Spec: Goal 5, Research R5, Sections 5.1, 5.5 and 5.6, Decisions 3, 9, 10, 12 and 14;
Plan 5b's P5-T24 rebased on 1.0.0 without its filter question, with hunks added.

## Files

- Modify: `crates/peroun-git/src/{stage,step,status,changes}.rs`, `app/src-tauri/src/editor/scm.rs`
- Tests: new `crates/peroun-git/tests/{stage,hunk_steps,step}.rs`,
  `app/src-tauri/tests/scm_steps.rs`; delete `app/src-tauri/tests/stubs_10_a.rs`
- Changelog: `changelog.d/source-control.added.md` (for P10-T03, P10-T04, P10-T06 and P10-T07)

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
- **Paths**: `cwd` checked by `check_known` and refused inside `.git`; each path relative, checked
  as `files_list` checks it, inside the folder, not ignored by git, not a folder on disk (read
  without following links) and not only a prefix of index entries ("Stage or discard folders file
  by file from the list"); at most `MAX_STEP_PATHS` ("Stage these in smaller groups"); passed after
  `--literal-pathspecs` and `--`.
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
- **Hunks**: `git_stage_hunk` (from "Not staged"), `git_unstage_hunk` (from "Staged") and
  `git_discard_hunk` (from "Not staged") run the side's diff again with `file_diff_side`'s own
  arguments, split git's patch text into hunks keeping "\ No newline at end of file" lines, take
  hunk `index`, and refuse unless its `Hunk.id` (P10-T02's rule over the parsed hunk) equals
  `hunkId` ("This file changed since it was shown; look again"); then feed the file header and that
  hunk's own text on standard input to `git apply --cached --whitespace=nowarn -`, `git apply
  --cached -R --whitespace=nowarn -`, or, after `confirm_discard([name], [], true)` and a copy of
  the file made create-new beside it as `<stem> (before discard)<.ext>` (" 2", " 3" when taken)
  and sent to the Trash, `git apply -R --whitespace=nowarn -`. An untracked, binary or too-large
  file, or a conflict, refuses hunk steps ("Use the file's own actions").
- **Answers**: `GitStep::Done { summary: None, output }`, `Failed { reason, hook: None, output }`
  with git's first line as the reason when Peroun has no line of its own, `Cancelled`; every output
  and reason masked with Plan 8's `mask_words`.

## Interfaces

Copied from P10-T02:

```rust
pub const MAX_STEP_PATHS: usize = 2_000;                           // peroun-git::stage
pub const STEP_TIME: Duration = Duration::from_secs(120);          // peroun-git::step
pub const STEP_OUTPUT_MAX: usize = 131_072;
pub struct StepOutput { pub success: bool, pub output: String, pub timed_out: bool,
    pub cancelled: bool, pub lock_left: Option<String> }
#[derive(Clone, Default)] pub struct StepCancel(/* … */);
impl StepCancel { pub fn cancel(&self); pub fn is_cancelled(&self) -> bool; }
pub fn run_step(git: &Path, dir: &Path, args: &[&str], input: Option<&[u8]>, time: Duration,
    cancel: &StepCancel) -> Result<StepOutput, GitError>;
pub enum GitStep { Done { summary: Option<String>, output: String },
    Failed { reason: String, hook: Option<String>, output: String }, Cancelled }
pub struct StepDeps<'a> { pub known: &'a [PathBuf], pub git: &'a Path,
    pub consent: &'a dyn EditConsent, pub trash: &'a dyn Trash, pub cancel: &'a StepCancel }
pub fn git_stage_with(deps: &StepDeps, cwd: &str, paths: &[String]) -> Result<GitStep, String>;
pub fn git_unstage_with(deps: &StepDeps, cwd: &str, paths: &[String]) -> Result<GitStep, String>;
pub fn git_discard_with(deps: &StepDeps, cwd: &str, paths: &[String]) -> Result<GitStep, String>;
pub fn git_hunk_with(deps: &StepDeps, cwd: &str, path: &str, index: usize, hunk_id: &str,
    step: HunkStep) -> Result<GitStep, String>;
pub enum HunkStep { Stage, Unstage, Discard }
pub trait Trash: Send + Sync { fn delete(&self, path: &Path) -> Result<(), FileError>; }
pub trait EditConsent: Send + Sync { /* P10-T02 */ }  // FakeConsent: answering(yes), asked()
```

Tests make their repositories with git under a temporary `HOME`, `XDG_CONFIG_HOME` and
`GIT_CONFIG_GLOBAL`, with `GIT_CONFIG_NOSYSTEM=1`, and a `FakeTrash` of their own (it moves the
path into a temporary folder and records it, or refuses from a given call on).

## Tests

Rust, `crates/peroun-git/tests/step.rs`: `steps_run_by_argument_list` (a path holding `;`, `$()`
and a space reaches git as one argument), `a_step_past_its_time_ends_its_process_group` (a hook
that starts a sleeping child, a 2 s limit, both gone; margins of 10 s), `a_left_lock_is_named`,
`output_is_masked_and_capped` (`STEP_OUTPUT_MAX` and one more byte; a token-like word masked).

Rust, `crates/peroun-git/tests/stage.rs`: `stage_adds_untracked_and_deleted`,
`unstage_before_the_first_commit_uses_rm_cached`, `folders_are_refused`,
`submodules_are_never_discarded`, `step_paths_are_capped` (2,000 and 2,001),
`ignored_paths_are_refused`, `paths_must_stay_inside`.

Rust, `crates/peroun-git/tests/hunk_steps.rs`: `hunk_stage_applies_exactly_that_hunk` (two hunks,
the second staged, the first left), `hunk_unstage_reverses_it`, `hunks_keep_the_no_newline_marker`,
`a_changed_file_refuses_the_hunk`.

Rust, `app/src-tauri/tests/scm_steps.rs`: `discard_asks_then_trashes_then_restores` (the order of
the fake's calls), `cancel_changes_nothing`, `no_trash_refuses_the_discard`,
`a_refused_trash_midway_names_what_was_done`, `hunk_discard_trashes_a_copy_first`,
`the_page_never_sends_patch_text` (the commands' arguments are `cwd`, `path`, `index` and
`hunkId` only), `a_busy_repository_says_so`.

## Steps

- [ ] Test author (blind): the tests above in a sparse worktree; they fail; `test(P10-T03)`.
- [ ] Implementer until green; `cargo xtask check`; the hosted runners' result for the process
  group test; `feat(P10-T03)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
