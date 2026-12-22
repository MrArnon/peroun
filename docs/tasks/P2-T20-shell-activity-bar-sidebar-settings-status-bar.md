---
id: P2-T20
title: "Shell — activity bar, sidebar, settings, status bar"
plan: plan-2b-design-pass
status: in-progress
depends_on: [P2-T19]
test_commit: 5513d1f
feat_commit: null
---

# P2-T20: Shell — activity bar, sidebar, settings, status bar

**Files:** `app/ui/src/App.tsx`, `app/ui/src/workspace/{ActivityBar.tsx,Sidebar.tsx,
SettingsView.tsx}`, `app/ui/src/StatusBar.tsx`, `app/ui/src/App.css`; Tests:
`app/ui/tests/shell/*.test.tsx`.

**Interfaces:** `ActivityBar` renders `role="navigation"` named "Activity" with toggle buttons
"Sessions" and "Settings" (`aria-pressed`); selecting one shows its view in the sidebar; pressing
the active one collapses the sidebar. The sidebar is `role="complementary"` named by the view
title, has a separator `role="separator"` with `aria-orientation="vertical"` named "Resize
sidebar" (Arrow keys ±16 px, drag with the pointer), width clamped to 220–480 px and stored in
`localStorage` key `peroun.sidebarWidth` (guarded). Settings view: headings "Appearance" (contains
the existing ThemeSelect) and "Connections" (contains the existing profiles panel). Status bar:
`role="status"`-free footer `role="contentinfo"` showing the index text (existing), the focused
session's mode and — only when not the default — profile name. The status bar no longer hosts the
ThemeSelect (ruling D3).

**Behaviour:** The existing "Profiles" toggle button in the workspace goes away; the existing
profile and theme tests keep passing because their components are unchanged and still rendered
(inside Settings). The app header with the `<h1>` is replaced by the activity bar; the window keeps
its native title.

**Tests:** `activity_bar_switches_views`, `active_item_toggles_sidebar_collapse`,
`sidebar_resize_by_keyboard_and_clamped`, `sidebar_width_persists_and_survives_storage_errors`,
`settings_shows_appearance_and_connections`, `status_bar_hides_default_profile`,
`theme_switch_only_in_settings`.
