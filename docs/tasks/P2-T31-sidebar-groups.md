---
id: P2-T31
title: "Sidebar groups"
plan: plan-2c-usability
status: in-progress
depends_on: [P2-T24]
test_commit: 188fd21
feat_commit: null
---

# P2-T31: Sidebar groups

**Files:** `app/ui/src/SessionSidebar.tsx`, `app/ui/src/workspace/SettingsView.tsx`; Tests:
`app/ui/tests/sidebar-groups/*.test.tsx`.

**Behaviour:** a disclosure button per repository group, state remembered
(`peroun.collapsedGroups`); a group menu with "Hide this repository"; Settings → Sessions lists
hidden repositories with "Show" (`peroun.hiddenGroups`); search still finds hidden sessions and
marks them "Hidden".

**Tests:** `group_collapses_and_remembers`, `hide_and_show_repository`,
`search_finds_hidden_sessions_marked`.
