---
id: P2-T44
title: "Hidden repositories hint"
plan: plan-2d-feedback
status: done
depends_on: [P2-T43]
test_commit: 51327ba07c4d9abfa8e2cd2f1c6e9b9aad14a782
feat_commit: 0f5c116
---

# P2-T44: Hidden repositories hint

Lane C, second task (after P2-T43, which also edits `SettingsView.tsx`). Spec:
`docs/specs/2026-12-24-feedback-pass.md` (Sidebar groups and the hidden list). Plan:
`docs/plans/plan-2d-feedback.md`. This task also carries P2-T39's wording rule into
`SettingsView.tsx`, which Lane C owns.

## Files

- Modify: `app/ui/src/workspace/SettingsView.tsx`
- Tests: `app/ui/tests/settings/hidden-hint.test.tsx`
- Existing tests to update (by the test author): `app/ui/tests/sidebar-groups/group-menu.test.tsx`
  (the "No repositories are hidden." line), `app/ui/tests/modes/workspace-modes.test.tsx` (the
  "Use my Claude settings" option label)
- Changelog: `changelog.d/hidden-repositories-hint.changed.md`

## Behaviour

- Nothing hidden: Settings → Sessions shows one hint line and no heading:
  "To hide a repository, open the options menu on its group in the sidebar."
- Something hidden: the heading "Hidden repositories" (level 4) and the list with a "Show" button
  per repository, as in 0.4.0.
- The default-mode select names no product: its last option reads "Use my agent settings" and its
  hint reads "New and resumed sessions start in this mode. If it is not available, the session
  starts in the mode from your agent settings and says why."

## Interfaces

No new exports. The option keeps its value `settings` (`USE_SETTINGS`); stored choices still load.

## Rulings

1. The hint is a `p.settings-hint`, the same style as the other Settings hints.
2. When the last hidden repository is shown again, the list and heading give way to the hint; focus
   moves to the control just before it, the "Collapse repository groups by default" checkbox
   (P2-T43), and is not lost to `body`.
3. Accessible names of the list's "Show" buttons stay "Show <repository>".

## Tests

`settings/hidden-hint.test.tsx` (`SettingsView` alone, `localStorage` set per test):

- `hint_line_when_nothing_is_hidden`: no heading named "Hidden repositories"; the hint text above
  is shown; no list.
- `heading_and_list_when_something_is_hidden`: with `peroun.hiddenGroups` `["alpha"]` the heading
  and a "Show alpha" button are shown and no hint; pressing it removes the heading, shows the hint,
  and focus is on the "Collapse repository groups by default" checkbox.
- `default_mode_wording_names_no_product`: the select's options include "Use my agent settings";
  no text in the Sessions section matches `/Claude/`.

## Steps

- [ ] Write the test above and update the two listed tests in a sparse worktree.
- [ ] Run `npm run --workspace app/ui test:run -- tests/settings tests/sidebar-groups
  tests/modes/workspace-modes.test.tsx`; the new and updated tests fail. Commit `test(P2-T44): …`.
- [ ] Implement the behaviour and rulings in `SettingsView.tsx`.
- [ ] The command passes; `cargo xtask check` passes.
- [ ] Changelog fragment ("Settings shows a short hint instead of an empty hidden-repositories
  list.") and `feat(P2-T44): …`.
