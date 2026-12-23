---
id: P2-T27
title: "Folders in New session"
plan: plan-2c-usability
status: in-progress
depends_on: [P2-T24]
test_commit: 1f3da2e
feat_commit: null
---

# P2-T27: Folders in New session

**Files:** `app/ui/src/workspace/NewSessionDialog.tsx`, `app/ui/src/api.ts`,
`app/src-tauri/src/commands.rs` (known repositories filter), `app/src-tauri/Cargo.toml`,
`app/src-tauri/src/lib.rs`, `app/src-tauri/capabilities/default.json`; Tests:
`app/ui/tests/folders/*.test.tsx`, `app/src-tauri/tests/known_repos.rs`.

**Behaviour:** the repository list drops missing folders and temporary ones (system temp dir and
below, `/tmp`, `/private/tmp`, `/private/var/folders`); "Choose folder…" opens the native dialog;
the result is selected and added to the recent list; cancel changes nothing.

**Tests:** `drops_missing_and_temporary_folders`, `keeps_recent_order`, `choose_folder_selects_result`,
`cancelled_dialog_changes_nothing`, `chosen_folder_joins_recent`, `dialog_capability_granted`.
