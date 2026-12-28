---
id: P9-T09
title: "A file's own repository and new files"
plan: plan-9-release-1-0
status: done
depends_on: [P9-T08]
test_commit: d0d176bc1c85c0d06338798d06290590b3742213
feat_commit: 7cc0f92f800a271b1157f9b87683089ce975787f
---

# P9-T09: A file's own repository and new files

Lane C, after P9-T08. Spec: Goal 5, Research R5 (second cause), Design 6, Decisions 6 and 7. The
owner opened a file of a repository nested in their folder and saw "No changes against the last
commit" with an empty editor; P9-T13 fixes the empty editor (the page policy), this task the wrong
repository and the empty-diff look of a new file.

## Cause

`file_facts` (`viewer/read.rs:27`) gives every file the granted root as its repository folder when
any folder above the root holds `.git`. A file of a repository nested inside the root is then
compared in the outer repository, which sees the nested repository as one untracked folder and
nothing inside it: no changes, for every file.

## Files

- Modify: `app/src-tauri/src/viewer/{read,hunks}.rs`, `app/ui/src/viewer/code/CodeView.tsx`,
  `app/ui/src/viewer/code/changes/**`, `app/ui/src/editor/EditorView.tsx` (its summary only)
- Create tests: `app/src-tauri/tests/own_repository.rs`, `app/ui/tests/p9-new-files/**`
- Changelog: `changelog.d/nested-repositories.fixed.md`, `changelog.d/new-files-shown.changed.md`

## Behaviour

- `own_repository(file, root)` answers the nearest folder from the file's folder up to `root`,
  both included, that holds `.git` (a folder or a file); `None` when none does. A link is never
  followed out of `root` (the paths are canonical, as the grant's).
- `file_facts` names that folder as `RepoPath.cwd` and the file's path relative to it as
  `RepoPath.path`; when `own_repository` answers `None` and a folder above the root holds `.git`,
  the root, as today; otherwise no repository.
- `viewer_change_revert` and the hunks' `in_repository` use the same rule, so a reject runs in the
  file's own repository.
- The code viewer and the editor read `FileDiff.status`: `untracked` draws no line marks, shows no
  "Show diff" and says "Not committed yet" in the summary line; a tracked file without changes keeps
  "No changes against the last commit"; other states as today.

## Interfaces

```rust
// app/src-tauri/src/viewer/read.rs
pub fn own_repository(file: &Path, root: &Path) -> Option<PathBuf>;
pub fn file_facts(id: String, granted: &Granted, known: &[PathBuf]) -> Result<ViewerFile, String>;
```

```ts
// app/ui/src/viewer/code/changes/SummaryLine.tsx
type Props = { reason: string | null; counts: { added: number; removed: number } | null;
  accepted?: [number, number]; onShowDiff: (() => void) | null; untracked?: boolean };
```

Tests build an outer repository and a nested one with `git init` in a temporary folder, as the
existing viewer tests do, never in the owner's folders.

## Tests

- `nested_repository_files_use_their_own_repository`: a file in `outer/inner/` (both repositories)
  gets `cwd` `outer/inner` and the path relative to it; its file diff counts a change made to it.
- `files_without_a_nested_repository_keep_the_root`: a file in `outer/plain/` gets `cwd` `outer`.
- `own_repository_stays_inside_the_root`: a `.git` above the root is never answered; a root that is
  itself the repository answers the root.
- `new_files_show_as_themselves` (UI): an `untracked` diff gives no line marks, no "Show diff" and
  "Not committed yet".
- `tracked_files_without_changes_keep_the_line`: a tracked file with no hunks still says "No
  changes against the last commit".
- `reject_uses_the_file_s_repository`: `change_revert_with` for a nested file reverts it in the
  inner repository.

## Steps

- [x] Test author: the tests above; commit `test(P9-T09)`.
- [x] Implementer until green; `cargo xtask check`; `feat(P9-T09)`.
- [x] Reviewer: spec compliance, the test diff empty, the gate.
