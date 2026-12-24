---
id: P2-T45
title: "Other sessions group"
plan: plan-2d-feedback
status: done
depends_on: [P2-T44]
test_commit: 63ac677
feat_commit: 70f53cc
---

# P2-T45: Other sessions group

Lane C, third task (after P2-T44). Spec: `docs/specs/2026-12-24-feedback-pass.md` (Sidebar groups).
Plan: `docs/plans/plan-2d-feedback.md`.

## Files

- Modify: `app/ui/src/grouping.ts`, `app/ui/src/SessionSidebar.tsx`, `app/ui/src/groupPrefs.ts`,
  `app/ui/src/workspace/SettingsView.tsx`
- Tests: `app/ui/tests/sidebar-groups/other-sessions.test.tsx`
- Existing test to update (by the test author): `app/ui/tests/SessionSidebar.test.tsx`
  (`no_folder_label`, which expects the "(no folder)" heading)
- Changelog: `changelog.d/other-sessions.changed.md`

## Behaviour

- Sessions without a working folder are grouped as "Other sessions", always the last group, in the
  list and in search results.
- "Other sessions" starts collapsed whatever the P2-T43 setting says; once opened it stays open like
  any group. It has no options menu (it cannot be hidden).
- A session with no user message is left out of the session list. Search still finds it.
- When nothing is left to list, the history empty state shows, as when there are no sessions.

## Interfaces

`app/ui/src/grouping.ts`:

```ts
export type Group = { key: string; label: string; sessions: SessionRow[] };
export const NO_FOLDER = "(no folder)"; // the key of the group, kept so stored lists still match
export const OTHER_SESSIONS = "Other sessions"; // its label
export function repoLabel(cwd: string | null): string; // unchanged: the folder name, or NO_FOLDER
export function groupSessions(rows: SessionRow[]): Group[];
export function listedSessions(rows: SessionRow[]): SessionRow[];
```

`app/ui/src/groupPrefs.ts`: `GroupPrefs` gains `startsCollapsed?: boolean`.

## Rulings

1. `groupSessions`: a group's `key` is `repoLabel(cwd)`; its `label` is the key, except
   `OTHER_SESSIONS` for `NO_FOLDER`. Groups sort by their newest session as before, except that the
   `NO_FOLDER` group is always last.
2. `listedSessions(rows)` keeps the rows whose `userMessages` is above 0, in order. The list view
   groups `listedSessions(rows)`; search groups every hit.
3. `isGroupCollapsed` with `startsCollapsed: true` is `!expanded.includes(key)` whatever
   `collapseByDefault` says; its disclosure always uses `EXPANDED_KEY`. The sidebar passes
   `startsCollapsed: true` for the `NO_FOLDER` group only.
4. Element ids, `data-group` and the hidden and collapsed lists use the key; the heading and the
   toggle show the label.
5. The `NO_FOLDER` group renders no options menu. A `NO_FOLDER` entry already in
   `peroun.hiddenGroups` (from 0.4.0) still hides the group, and Settings lists it as
   "Other sessions" with a button named "Show Other sessions".
6. The empty state shows when, outside search, `listedSessions(rows)` is empty after loading; the
   "All repositories are hidden" note keeps its rule over the listed rows.

## Tests

`sidebar-groups/other-sessions.test.tsx` (sidebar and `api` mocked as in the existing sidebar-groups
tests; `COLLAPSE_DEFAULT_KEY` `"false"` unless a test says otherwise):

- `no_folder_sessions_group_last_as_other_sessions`: a newest session without a folder and older
  ones in "alpha": the group headings read "alpha" then "Other sessions"; no heading reads
  "(no folder)".
- `other_sessions_starts_collapsed`: its toggle has `aria-expanded="false"` while "alpha" is open;
  opening it shows the session and stores `"(no folder)"` under `peroun.expandedGroups`; after a
  fresh render it is still open.
- `other_sessions_has_no_hide_menu`: "alpha" has a button "Options for alpha"; there is no
  "Options for Other sessions".
- `empty_sessions_left_out_of_the_list`: a session with `userMessages: 0` in "alpha" is not listed;
  when every session has 0, the empty state passed to the sidebar shows.
- `search_still_finds_empty_sessions`: a search whose hit has `userMessages: 0` lists it.
- `folder_named_like_the_group_stays_separate`: sessions in "/work/Other sessions" and without a
  folder form two groups; the no-folder one is last and has no options menu.
- `old_hidden_no_folder_entry`: with `peroun.hiddenGroups` `["(no folder)"]` the group is hidden
  and `SettingsView` shows "Other sessions" with a "Show Other sessions" button.

## Steps

- [ ] Write the test above and update `no_folder_label` (heading "Other sessions", opened before
  the option is expected) in a sparse worktree.
- [ ] Run `npm run --workspace app/ui test:run -- tests/sidebar-groups tests/SessionSidebar.test.tsx`;
  the new and updated tests fail. Commit `test(P2-T45): …`.
- [ ] Implement rulings 1–6.
- [ ] `npm run --workspace app/ui test:run` passes in full; `cargo xtask check` passes.
- [ ] Changelog fragment ("Sessions without a folder are grouped as Other sessions at the end of
  the sidebar, and sessions with no messages are left out of the list (search still finds them).")
  and `feat(P2-T45): …`.
