---
id: P9-T12
title: "Nested repositories in the tree"
plan: plan-9-release-1-0
status: done
depends_on: [P9-T11]
test_commit: 30787db35436dec59e6ac1eaea216a7ee76004f3
feat_commit: 85ed26e78219693b46a0ddc326ffe28ee2ad038b
---

# P9-T12: Nested repositories in the tree

Lane D, after P9-T11. Spec: Goal 5, Research R5 (second cause), Design 6 (the tree), Decision 8. The
owner's tree marked every file "U" in a folder of repositories that is itself a repository tracking
little.

## Cause

The tree asks one status for its folder. The outer repository sees each nested repository as one
untracked folder, and `markFor` marks everything under an untracked folder "U"
(`explorer/marks.ts`).

## Files

- Modify: `app/src-tauri/src/editor/tree.rs`,
  `app/ui/src/explorer/{marks.ts,useFolders.ts,Tree.tsx,explorer.css}`
- Create tests: `app/src-tauri/tests/tree_repositories.rs`, `app/ui/tests/p9-nested/**`
- Changelog: `changelog.d/nested-repository-marks.fixed.md`

## Behaviour

- `files_list_with` sets `FolderEntry.repo` for a folder entry that holds `.git` (a folder or a
  file), without following a link out of the listed folder.
- A `repo` folder and everything under it take no mark from the outer status; its row shows the
  `branch` icon (`ui/icons`; no new glyph) with "Repository" in its accessible description.
- Expanding a `repo` folder asks `git_status` for that folder once (and again on Refresh); the marks
  under it come from that answer, with paths relative to the nested folder. At most
  `NESTED_REPOS_MAX` (16) nested repositories are asked per tree, in the order they are expanded;
  past that, the folder's row says "Not checked: too many repositories" and its files show no marks.
- A nested repository's status failing gives its row "Status not available" and no marks.

## Interfaces

```rust
// app/src-tauri/src/editor/mod.rs (frozen; the field from P9-T02)
pub struct FolderEntry { pub name: String, pub kind: EntryKind, pub inside: bool, pub repo: bool }
// app/src-tauri/src/editor/tree.rs (lane D's)
pub fn files_list_with(cwd: &str, rel: &str, known: &[PathBuf]) -> Result<FolderList, String>;
```

```ts
// app/ui/src/explorer/marks.ts
export function markFor(rel: string, folder: boolean, status: StatusList,
  nested?: { roots: Set<string>; status: Map<string, StatusList | "capped" | "failed"> }): TreeMark;
// app/ui/src/releaseLimits.ts
export const NESTED_REPOS_MAX = 16;
```

## Tests

- `folders_holding_git_are_marked_repo` (Rust): in a temporary folder, `inner/.git` (folder) and
  `sub/.git` (file) give `repo: true`; a plain folder `false`; a link to a repository outside the
  listed folder `false`.
- `nested_repositories_take_no_outer_marks`: with the outer status listing `inner/` untracked, no
  row under `inner` is marked "U".
- `expanding_a_nested_repository_asks_its_status`: expanding `inner` calls `gitStatus` with its path
  once; a file modified there is marked "M".
- `nested_status_is_capped`: 16 nested repositories are asked, the 17th is not and says so.
- `a_capped_repository_says_so`: the capped row's text and no marks under it.

## Steps

- [x] Test author: the tests above; commit `test(P9-T12)`.
- [x] Implementer until green; `cargo xtask check`; `feat(P9-T12)`.
- [x] Reviewer: spec compliance, the test diff empty, the gate, the `ExplorerPanel` budget.
