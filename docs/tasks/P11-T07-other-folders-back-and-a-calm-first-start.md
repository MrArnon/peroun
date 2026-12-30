---
id: P11-T07
title: "Other folders back in one step, and a calm first start"
plan: plan-11-release-1-1-1
status: done
depends_on: [P11-T02]
test_commit: ac662505bc7349d502ba00497179fb97459016bd
feat_commit: 1283cf3cbb13d4c1dc8ccd9d7014e21857d4b3aa
---

# P11-T07: Other folders back in one step, and a calm first start

Lane D. Spec: Goals 9 and 10; Sections 7 and 8; Decisions 17 and 18. After "Hide all" on Other
folders the group could not come back as a group (spec, R5), and a fresh machine's status bar said
"projects directory not found" (R6).

## Files

- Modify: `app/ui/src/workspace/otherFolders.tsx`, `app/ui/src/workspace/SettingsView.tsx` (the
  hidden list's part), `app/src-tauri/src/state.rs` (`wait_for_dir` only)
- Tests: new `app/ui/tests/p11-sessions/**`, new `app/src-tauri/tests/index_first_start.rs`;
  1.1.0's `app/ui/tests/p10-sessions/**` and the Settings tests updated only where they pin the
  hint or the hidden list's rows (each named in the report); a 1.1.0 core test that pins the
  missing-folder line, if any, updated the same way
- Changelog: `changelog.d/other-folders-back.fixed.md`, `changelog.d/calm-first-start.fixed.md`

## Behaviour

- **"Hide all"** keeps 1.1.0's behaviour (each session hidden in `peroun.hiddenSessions`) and also
  stores the ids it hid in `peroun.hiddenOtherFolders` (`HIDDEN_OTHER_FOLDERS_KEY`, exported from
  `otherFolders.tsx`; a JSON list, at most `HIDDEN_SESSIONS_MAX`, the oldest dropped, merged with
  what is there).
- **"Show all"** in the session list: in the hidden part, when any hidden row belongs to Other
  folders (by `grouping.ts` with the folder states `folderStates` gives, or by the kept ids), the
  line "Other folders: N hidden" with "Show all" (accessible name "Show all sessions of Other
  folders") comes before "Show hidden sessions (M)". It unhides those rows and every kept id in
  one write of each key, clears `peroun.hiddenOtherFolders`, and moves focus to the group's
  heading once it is drawn (collapsed, as the group starts).
- **Settings** (`SettingsView.tsx`): while `peroun.hiddenOtherFolders` holds an id still in
  `peroun.hiddenSessions`, the "Hidden repositories" list gains the row "Other folders" with "N
  hidden sessions" and "Show" (accessible name "Show Other folders"), which does what "Show all"
  does; the hint "To hide a repository, open the options menu on its group in the sidebar." shows
  only when neither list has an entry. Both parts follow other windows through the `storage`
  event; a refused write keeps the list and shows "Peroun could not save this change."
- **The first start** (`state.rs`): while the projects folder does not exist, `wait_for_dir` sets
  `indexing` false and leaves `last_error` unset; it waits and indexes once the folder appears, as
  today. Every other `last_error` is unchanged.
- Nothing is deleted anywhere.

## Tests

UI tests, `app/ui/tests/p11-sessions/`, rendering the sidebar and Settings as
`app/ui/tests/p10-sessions/` and `app/ui/tests/theme/harness.ts` do:

- `hide_all_keeps_the_group_s_ids`, `kept_ids_are_capped` (4,999 kept plus two: 5,000, the
  oldest gone).
- `show_all_brings_the_group_back`: one press; every Other folders session listed again, the
  group collapsed, focus on its heading; sessions hidden elsewhere stay hidden.
- `show_all_counts_the_group_s_hidden`.
- `settings_lists_other_folders`, `settings_show_brings_it_back`.
- `other_windows_follow` (a `storage` event from another window updates both parts).
- `the_hint_shows_only_when_nothing_is_hidden`.
- `a_refused_write_keeps_the_list` ("Peroun could not save this change.").

Rust, `app/src-tauri/tests/index_first_start.rs`, with a temporary home and agent folder through
the isolation helper:

- `a_missing_projects_folder_is_no_error`: the status has no `last_error` and is not indexing.
- `indexing_starts_when_the_folder_appears`: a session file written after the folder is made is
  indexed (wide margins: up to 10 s).
- `other_index_errors_still_show`.

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P11-T07)`.
- [ ] Implementer until green; `cd app/ui && npx vitest run && npx tsc --noEmit`, `cargo xtask
  check --fast`, clippy; the `otherFolders` and `SettingsView` budgets held; `feat(P11-T07)`.
- [ ] Reviewer: spec compliance, the test diff empty, nothing deleted, the gate.
