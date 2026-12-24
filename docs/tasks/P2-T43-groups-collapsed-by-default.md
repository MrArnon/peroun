---
id: P2-T43
title: "Groups collapsed by default"
plan: plan-2d-feedback
status: done
depends_on: [P7-T02]
test_commit: d7b9bbd
feat_commit: a34cebd
---

# P2-T43: Groups collapsed by default

Lane C, first task. Spec: `docs/specs/2026-12-24-feedback-pass.md` (Sidebar groups). Plan:
`docs/plans/plan-2d-feedback.md`.

## Files

- Modify: `app/ui/src/groupPrefs.ts`, `app/ui/src/SessionSidebar.tsx`,
  `app/ui/src/workspace/SettingsView.tsx`, `app/ui/tests/setup.ts`
- Tests: `app/ui/tests/sidebar-groups/collapse-default.test.tsx`
- Changelog: `changelog.d/groups-collapsed.changed.md`

## Behaviour

- Settings → Sessions has a checkbox "Collapse repository groups by default", on unless the user
  turns it off.
- On: every repository group starts collapsed; a group the user opens stays open, across reloads
  and when new sessions arrive in it, until the user closes it.
- Off: groups start open and the 0.4.0 rule holds (a group the user closed stays closed).
- Changing the setting applies to the sidebar at once. While searching, groups show their hits as
  before (no disclosure).

## Interfaces

`app/ui/src/groupPrefs.ts` keeps `COLLAPSED_KEY`, `HIDDEN_KEY` and `useGroupList`, and adds:

```ts
export const EXPANDED_KEY = "peroun.expandedGroups"; // JSON list of group keys, like COLLAPSED_KEY
export const COLLAPSE_DEFAULT_KEY = "peroun.collapseGroupsByDefault"; // "true" | "false"
export function collapseByDefault(): boolean;
export function setCollapseByDefault(on: boolean): void;
export function useCollapseByDefault(): boolean;
export type GroupPrefs = {
  collapseByDefault: boolean;
  collapsed: readonly string[];
  expanded: readonly string[];
};
export function isGroupCollapsed(key: string, prefs: GroupPrefs): boolean;
```

`app/ui/tests/setup.ts` sets `localStorage["peroun.collapseGroupsByDefault"] = "false"` in a global
`beforeEach`, so suites written for 0.4.0's open groups keep their meaning; tests of this task
remove or set the key themselves.

## Rulings

1. `collapseByDefault()` is false only when the stored value is exactly `"false"`; a missing,
   unreadable or other value is true. `setCollapseByDefault` stores `"true"` or `"false"` and
   notifies every `useCollapseByDefault` user in this window (and storage events from others).
2. `isGroupCollapsed`: on → `!expanded.includes(key)`; off → `collapsed.includes(key)`.
3. The disclosure button toggles by the list of the current setting: on, opening adds the key to
   `EXPANDED_KEY` and closing removes it; off, closing adds it to `COLLAPSED_KEY` and opening removes
   it. Switching the setting clears neither list.
4. The checkbox sits in Settings → Sessions after "Create a git repository when a folder has none";
   its accessible name is exactly "Collapse repository groups by default".
5. With every group collapsed, the group toggles stay in the tab order and the listbox keeps its
   existing keyboard rules.

## Tests

`sidebar-groups/collapse-default.test.tsx` (each test first removes `COLLAPSE_DEFAULT_KEY`; the
sidebar and `api` mocked as in the existing sidebar-groups tests, two repositories):

- `groups_start_collapsed`: both group toggles have `aria-expanded="false"` and no session option is
  shown.
- `opened_group_stays_open_across_reloads`: opening "alpha" shows its options and stores
  `["alpha"]` under `peroun.expandedGroups`; after unmount and a fresh render it is still open; an
  index update adding a session to it keeps it open; closing it removes it from the list.
- `setting_off_restores_open_groups`: with the key `"false"` and `peroun.collapsedGroups`
  `["beta"]`, "alpha" is open and "beta" closed.
- `setting_persists_and_applies_at_once`: `SettingsView` and `SessionSidebar` rendered together;
  the checkbox "Collapse repository groups by default" is checked; unchecking it opens the groups at
  once and stores `"false"`; checking it again collapses them.
- `search_shows_all_groups_open`: with groups collapsed, a search with hits in both repositories
  shows the hit options.

## Steps

- [ ] Write the test above and the `setup.ts` change in a sparse worktree.
- [ ] Run `npm run --workspace app/ui test:run -- tests/sidebar-groups`; the new tests fail, the
  existing ones pass. Commit `test(P2-T43): …`.
- [ ] Implement rulings 1–5.
- [ ] `npm run --workspace app/ui test:run` passes in full.
- [ ] `cargo xtask check` passes.
- [ ] Changelog fragment ("Repository groups in the sidebar start collapsed; a group you open stays
  open. Settings → Sessions can turn this off.") and `feat(P2-T43): …`.
