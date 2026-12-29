---
id: P10-T04
title: "Commit, branches, push and pull in the core"
plan: plan-10-release-1-1
status: todo
depends_on: [P10-T03]
test_commit: null
feat_commit: null
---

# P10-T04: Commit, branches, push and pull in the core

Lane A, after P10-T03. Spec: Sections 5.2 to 5.6, Decisions 4 to 8, 11, 12 and 37; P10-S1 E3's
rulings and `fixtures/release-1-1/git-failures.json`.

## Files

- Modify: `crates/peroun-git/src/{commit,branch,step}.rs`, `app/src-tauri/src/editor/scm.rs`
- Tests: new `crates/peroun-git/tests/{commit,branch,sync}.rs`, `app/src-tauri/tests/scm_commit.rs`
- Changelog: P10-T03's fragment

## Behaviour

- **Repository state** (`git_repo_state`): `repo` false outside a work tree; `branch` from
  `git symbolic-ref --short -q HEAD` (null when detached), `head` the short commit
  (`git rev-parse --short HEAD`, null before the first commit), `unborn`; `upstream` from
  `git rev-parse --abbrev-ref --symbolic-full-name @{upstream}` (null without one); `ahead` and
  `behind` from `git rev-list --left-right --count @{upstream}...HEAD` (0 without an upstream);
  `remotes` from `git remote`; `operation` from the files `git rev-parse --git-path` names
  (`MERGE_HEAD`, `rebase-merge` or `rebase-apply`, `CHERRY_PICK_HEAD`, `REVERT_HEAD`,
  `BISECT_LOG`); `lastMessage` from `git log -1 --format=%B` and `mergeMessage` from `MERGE_MSG`,
  each cut at `COMMIT_MESSAGE_MAX`. Reads use `run.rs`'s 10 s limit and change nothing.
- **Commit** (`git_commit`): refuses an empty or blank message ("Write a commit message") and one
  past `COMMIT_MESSAGE_MAX`, an amend before the first commit, and a rebase, cherry-pick, revert or
  bisect in progress ("A rebase is in progress; finish it in a terminal"); runs `git commit -F -`
  (`--amend` when asked) with the message on standard input, `LONG_STEP_TIME`, never `--no-verify`
  and never a `-c core.hooksPath`. Done answers `summary` "Committed `<short>` <subject>".
- **Hooks**: before a commit, push or switch the step lists the runnable files of its hooks
  (`pre-commit`, `prepare-commit-msg`, `commit-msg`, `post-commit`; `pre-push`; `post-checkout`) in
  the folder `git rev-parse --git-path hooks` names (which follows `core.hooksPath`), on Windows any
  file of that name; when the step fails and git's output does not hold one of P10-S1 E3's
  non-hook failure lines, `hook` is the first hook of that list that runs before the failure
  point (P10-S1's ruling), and the reason "The `pre-commit` hook stopped the commit" (or "the
  push", "the switch").
- **Branches** (`git_branches`): `git for-each-ref --format=%(refname:short)%00%(upstream:short)
  %00%(HEAD) refs/heads`, at most `MAX_BRANCHES_SHOWN` (`truncated`), names past `MAX_BRANCH_BYTES`
  left out. **Switch**: the name must be a listed local branch, pass `git check-ref-format
  --branch` and not start with `-`; it runs `git switch --end-of-options <name>` (P10-S1 E3 checks
  that `switch` takes it; without it, the checks alone guard the name); git's refusal over local
  changes is `Failed` with its output. **Create**: the same checks, the name not existing, then
  `git switch -c <name>`.
- **Push** (`git_push`): with an upstream, `git push`; without one, `remote` must be one of
  `git remote`'s names (or the only one when null) and the step runs `git push --set-upstream
  <remote> HEAD`. No argument ever holds `--force`, `-f`, `--force-with-lease`, `--mirror`,
  `--delete`, `--no-verify` or a `+` refspec, and `-c push.default` is not set. A rejected
  non-fast-forward push answers "The remote has commits this branch does not; pull first. After
  amending a pushed commit, push from a terminal".
- **Pull** (`git_pull`): `git pull --no-rebase --ff-only` (P10-S1 E3 confirms the flags win over
  `pull.rebase` and `pull.ff`); a branch that cannot fast-forward answers "Your branch and its
  upstream have both moved; pull in a terminal to merge or rebase". **Fetch** (`git_fetch`): `git
  fetch --no-write-fetch-head <the upstream's remote>`, or `git fetch --all --no-write-fetch-head`
  without an upstream.
- **Sign-in needed**: a push, pull or fetch whose output holds git's refused-prompt line (P10-S1
  E3: "terminal prompts disabled", "could not read Username") answers "Git needs to sign in to
  this remote; sign in once from a terminal so git's credential helper keeps it. Peroun never asks
  for passwords."
- **Every long step**: `LONG_STEP_TIME`, the process group, the lock check, the one-step rule and
  `git_step_cancel` from P10-T03; output masked.

## Interfaces

Copied from P10-T02:

```rust
pub const LONG_STEP_TIME: Duration = Duration::from_secs(600);     // peroun-git::step
pub const COMMIT_MESSAGE_MAX: usize = 65_536;                      // peroun-git::commit
pub const MAX_BRANCHES_SHOWN: usize = 200;                         // peroun-git::branch
pub const MAX_BRANCH_BYTES: usize = 255;
pub struct RepoState { pub repo: bool, pub branch: Option<String>, pub head: Option<String>,
    pub unborn: bool, pub upstream: Option<String>, pub ahead: u32, pub behind: u32,
    pub remotes: Vec<String>, pub operation: Option<Operation>, pub last_message: Option<String>,
    pub merge_message: Option<String> }
pub enum Operation { Merge, Rebase, CherryPick, Revert, Bisect }   // serialised kebab-case
pub struct Branch { pub name: String, pub current: bool, pub upstream: Option<String> }
pub struct BranchList { pub branches: Vec<Branch>, pub truncated: bool }
pub fn repo_state_with(known: &[PathBuf], git: &Path, cwd: &str) -> Result<RepoState, String>;
pub fn git_commit_with(deps: &StepDeps, cwd: &str, message: &str, amend: bool)
    -> Result<GitStep, String>;
pub fn git_branches_with(known: &[PathBuf], git: &Path, cwd: &str) -> Result<BranchList, String>;
pub fn git_switch_with(deps: &StepDeps, cwd: &str, name: &str, create: bool)
    -> Result<GitStep, String>;
pub fn git_push_with(deps: &StepDeps, cwd: &str, remote: Option<&str>) -> Result<GitStep, String>;
pub fn git_pull_with(deps: &StepDeps, cwd: &str) -> Result<GitStep, String>;
pub fn git_fetch_with(deps: &StepDeps, cwd: &str) -> Result<GitStep, String>;
```

## Tests

Remotes are local bare repositories made by the tests; hooks are scripts the tests write (`sh` on
Unix; on Windows git runs them through its own shell). Every timing margin is 10 s or more.

Rust, `crates/peroun-git/tests/commit.rs`: `commit_sends_the_message_on_stdin` (a message with a
leading `-`, quotes and a line starting `#` arrives whole), `amend_replaces_the_last_commit`,
`an_empty_message_is_refused`, `commit_message_is_capped` (65,536 and 65,537 bytes),
`hooks_run_and_their_failure_is_named` (a failing `pre-commit`, also through `core.hooksPath`),
`no_step_overrides_hooks_path` (the argument lists of every step hold neither `core.hooksPath`
nor `--no-verify`), `stop_ends_a_running_hook`.

Rust, `crates/peroun-git/tests/branch.rs`: `repo_state_reads_branch_upstream_and_counts`,
`repo_state_names_an_operation_in_progress` (a merge with a conflict), `detached_and_unborn_heads`,
`branches_are_listed_and_capped` (200 and 201), `switch_refuses_over_local_changes_with_git_s_output`,
`create_branch_checks_the_name`, `names_starting_with_a_dash_are_refused`.

Rust, `crates/peroun-git/tests/sync.rs`: `push_pushes_to_the_upstream`, `push_never_forces` (a
diverged remote stays as it was, and no argument list holds a force word), `publish_sets_the_upstream`,
`a_rejected_push_says_why`, `pull_fast_forwards_only` (with `pull.rebase=true` set),
`a_diverged_pull_says_so`, `fetch_updates_the_counts`, `a_needed_prompt_fails_with_the_sign_in_line`
(a fake HTTP server on `127.0.0.1` answering 401).

Rust, `app/src-tauri/tests/scm_commit.rs`: the commands over the `_with` functions with the
test's known folders; `windows_hooks_run_through_git` (`#[cfg(windows)]`, hosted runner: a failing
`pre-commit` is named and its output shown).

## Steps

- [ ] Test author (blind): the tests above in a sparse worktree; they fail; `test(P10-T04)`.
- [ ] Implementer until green; `cargo xtask check`; the hosted Windows runner's result;
  `feat(P10-T04)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
