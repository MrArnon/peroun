---
id: P10-T07
title: "The commit box, branches, push and pull in the Changes view"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T06]
test_commit: 4223d6eb1a60576066ee57cf0b1f9c5f071ca653
feat_commit: d9e47d59524cd143591a3bc0c629caaa33087bac
---

# P10-T07: The commit box, branches, push and pull in the Changes view

Lane B, after P10-T06. Spec: Sections 5.2 to 5.5, Decisions 2, 5 to 8, 11, 12 and 37. The tests
mock `api.ts`.

## Files

- Create: `app/ui/src/changes/scm/{SourceControl,CommitBox,BranchMenu,SyncButtons}.tsx`,
  `app/ui/src/changes/scm/scm.css` (the lazy `SourceControl` chunk, 8 KiB)
- Modify: `app/ui/src/changes/{ChangesView,StepStatus}.tsx`
- Tests: new `app/ui/tests/p10-scm/**`
- Changelog: `changelog.d/source-control-commit-view.added.md`

## Behaviour

- **Where.** `ChangesView` loads `SourceControl` lazily once its status says the folder is a
  repository, and renders it between the header and the lists; it reads `gitRepoState(cwd)` on
  load, after every step (its own and the rows') and when the view becomes visible.
- **Commit box.** A labelled multi-line field "Commit message", "Commit" (primary) and a check box
  "Amend the last commit". ⌘Enter on macOS, Ctrl+Enter elsewhere commits. "Commit" is disabled,
  with the reason as its description, when: nothing is staged and Amend is off ("Stage changes to
  commit"); the message is blank; a step runs; `operation` is a rebase, cherry-pick, revert or
  bisect ("A rebase is in progress; finish it in a terminal"); Amend before the first commit. A
  disabled control uses `aria-disabled="true"` with its reason as its description, so the keyboard
  reaches it. With nothing staged, a second button "Stage all and commit" stages every listed
  change, then commits. The Commit button's menu offers "Commit and push". With
  `operation` a merge, the field starts with `mergeMessage`. Checking Amend fills an empty field
  with `lastMessage`; unchecking puts back what was there. The UI refuses a message past
  `COMMIT_MESSAGE_MAX` bytes before the call. Done empties the field.
- **Branch menu.** A menu button with the branch ("main"; "Detached at 1a2b3c4"; "No commits yet
  on main"): a filter field, the local branches from `gitBranches` (current one checked; "More
  branches than are listed" when `truncated`), then "Create branch…", an inline field checked as
  typed (not empty, no leading `-`, no space, no `..`, no control character; the core checks the
  rest), and a "Remote" group of the remote's branches with no local one. Picking a branch calls
  `gitSwitch`; creating calls `gitCreateBranch`. No branches (an unborn head): "No branches yet".
- **Sync.** "↑2 ↓1" with the tooltip "2 to push, 1 to pull, against origin/main as of the last
  fetch" (hidden without an upstream); "Push" (or "Publish branch" without an upstream, with a menu
  of remotes when there are several), "Pull", and "Fetch" in the button's menu. After a commit with
  an upstream, Push is the primary button with its count ("Push ↑1"). Push and Pull are
  `aria-disabled` with a reason when detached ("Not on a branch") or unborn ("No commits yet"), and
  Pull without an upstream ("This branch has no upstream"). After each, the state is read again.
  A failed `gitRepoState` says "Could not read this repository"; no git, "Git was not found".
- **Running.** Each step gets a fresh `stepId`; after `STEP_NOTE_MS` the status line says
  "Committing…", "Pushing…", "Pulling…", "Fetching…" or "Switching…" with "Stop"
  (`gitStepCancel(stepId)`). Done shows `summary` (or "Pushed", "Pulled", "Fetched", "On beta") for
  `STEP_STATUS_MS`, then the line clears; "Show output" stays until the next step.
- **Failures.** `failed` shows its reason as an alert and the output under it (`StepStatus`); with
  `hook` set the reason reads as the core gave it ("The `pre-commit` hook stopped the commit");
  codes `signIn` and `diverged` add "Open a terminal here", which calls the slot's
  `onOpenTerminal(cwd)`; the UI never compares the reason's words.
- **After every step**: `repoChanged(cwd)`.

**Accessibility and look:** the field, the check box and the buttons are labelled; the branch menu
is a WAI-ARIA menu button with a filter (as the model menu); the counts' text is in the button's
name ("Push, 2 to push"); the output region is a labelled `log`; tokens only, both themes, no
colour as the only signal; no product name in any text.

## Interfaces

Copied from P10-T02:

```ts
// in changes/scmApi.ts (P10-T02)
export const gitRepoState: (cwd: string) => Promise<RepoState>;
export const gitCommit: (cwd: string, message: string, amend: boolean, stepId: string) =>
  Promise<GitStep>;
export const gitBranches: (cwd: string) => Promise<BranchList>;
export const gitSwitch: (cwd: string, name: string, stepId: string) => Promise<GitStep>;
export const gitCreateBranch: (cwd: string, name: string, stepId: string) => Promise<GitStep>;
export const gitPush: (cwd: string, remote: string | null, stepId: string) => Promise<GitStep>;
export const gitPull: (cwd: string, stepId: string) => Promise<GitStep>;
export const gitFetch: (cwd: string, stepId: string) => Promise<GitStep>;
export const gitStepCancel: (stepId: string) => Promise<void>;
type RepoState = { repo: boolean; branch: string | null; head: string | null; unborn: boolean;
  upstream: string | null; ahead: number; behind: number; remotes: string[];
  operation: "merge" | "rebase" | "cherry-pick" | "revert" | "bisect" | null;
  lastMessage: string | null; mergeMessage: string | null };
type BranchList = { branches: { name: string; current: boolean; upstream: string | null;
  remote: boolean }[];
  truncated: boolean };
export const COMMIT_MESSAGE_MAX = 65_536;             // releaseLimits.ts
export const STEP_NOTE_MS = 2_000;
export const STEP_STATUS_MS = 8_000;
// ChangesViewProps gains onOpenTerminal: (cwd: string) => void (P10-T02)
```

## Tests

UI, `app/ui/tests/p10-scm/`, with fake timers for the note and the status line:
`commit_box_commits_with_mod_enter`, `commit_disabled_without_staged_changes`,
`amend_fills_and_restores_the_message`, `an_operation_in_progress_disables_commit`,
`branch_menu_lists_and_switches`, `create_branch_validates_inline`, `counts_and_their_tooltip`,
`publish_when_no_upstream`, `several_remotes_ask_which`,
`push_pull_fetch_call_the_core_and_refresh`,
`a_long_step_shows_stop_after_two_seconds` (1,999 and 2,000 ms), `stop_cancels_the_step`,
`a_hook_failure_names_the_hook_and_shows_output`, `a_sign_in_failure_offers_a_terminal`,
`a_diverged_pull_offers_a_terminal`, `stage_all_and_commit`, `commit_and_push`,
`push_and_pull_states_say_why`, `remote_branches_are_listed`, `disabled_controls_keep_focus`,
`empty_and_error_states_have_a_line`, `the_scm_chunk_loads_with_the_view` (not before a repository
status), `uses_tokens_in_both_themes` (no literal colour in `scm.css`).

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T07)`.
- [ ] Implementer until green; the chunk within 8 KiB; `cargo xtask check`; `feat(P10-T07)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
