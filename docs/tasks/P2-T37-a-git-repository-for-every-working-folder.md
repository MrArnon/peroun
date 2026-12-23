---
id: P2-T37
title: "A git repository for every working folder"
plan: plan-2c-usability
status: in-progress
depends_on: [P2-T24]
test_commit: 86d0bd2
feat_commit: null
---

# P2-T37: A git repository for every working folder

**Files:** `crates/peroun-git/src/lib.rs` (`ensure_repo`), `app/src-tauri/src/agent/commands.rs` (call
before start), `app/ui/src/workspace/SettingsView.tsx`, `app/ui/src/api.ts`; Tests:
`crates/peroun-git/tests/ensure_repo.rs`, `app/ui/tests/git-init/*.test.tsx`.

**Interfaces:** `peroun_git::ensure_repo(dir: &Path, refused: &[PathBuf]) -> EnsureRepo` with
`enum EnsureRepo { Existing, Created, Skipped(String) }` — `Existing` when `dir` is inside a work
tree, `Created` after `git init`, `Skipped(reason)` for refused folders (home, a filesystem root, the
temp roots, missing folders) or when git is missing or fails. The start request carries
`initGit: bool` (localStorage `peroun.initGit`, default true).

**Behaviour:** as in the spec; the UI shows the notice "Created a git repository in <folder>" in
the chat when the agent reports `Created`, and a quiet notice with the reason for `Skipped`.

**Tests:** `existing_repo_left_alone`, `plain_folder_initialised_without_commit`,
`subfolder_of_repo_is_existing`, `home_root_and_temp_refused`, `missing_git_is_skipped`; UI
`setting_on_by_default_and_persists`, `start_sends_init_flag`, `created_notice_shown`.
