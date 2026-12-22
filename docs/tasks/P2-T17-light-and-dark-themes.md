---
id: P2-T17
title: "Light and dark themes"
plan: plan-2-chat-and-agents
status: in-progress
depends_on: [P2-T11]
test_commit: 21ebe55
feat_commit: null
---

# P2-T17: Light and dark themes

**Files:** `app/ui/src/theme.ts`, `app/ui/src/ThemeSelect.tsx`, `app/ui/src/App.css`,
`app/ui/src/TerminalTab.tsx`, `app/src-tauri/capabilities/default.json`; Tests:
`app/ui/tests/theme/*.test.ts(x)`.

**Interfaces (Produces):** `theme.ts` exports `type ThemeChoice = "system" | "light" | "dark"`,
`type Resolved = "light" | "dark"`, `getThemeChoice(): ThemeChoice`,
`setThemeChoice(c: ThemeChoice): void`, `resolvedTheme(): Resolved`,
`onResolvedThemeChange(cb: (t: Resolved) => void): () => void`, `initTheme(): void`, and
`terminalTheme(t: Resolved): { background: string; foreground: string; cursor: string;
selectionBackground: string }`. `<ThemeSelect />` renders a combobox named "Theme" with options
"System", "Light", "Dark" (values `system`, `light`, `dark`).

**Behaviour:** The default is `system`: the app follows the OS theme and switches live when the OS
changes (`matchMedia("(prefers-color-scheme: dark)")` change events). A chosen theme persists in
`localStorage` under `peroun.theme`; every storage access is wrapped so a failing or empty store
falls back to `system`. `initTheme` runs before the first render (no flash): it sets
`document.documentElement.dataset.theme` to the resolved theme and `style.colorScheme` to it, and
calls the window's `setTheme` (from `@tauri-apps/api/window`, `getCurrentWindow().setTheme`) with
`null` for `system` or the chosen theme, so native window chrome matches; a failing `setTheme` is
ignored. Every colour in `App.css` comes from custom properties defined on `:root`, with light
values by default and dark values under `:root[data-theme="dark"]`; no literal colour appears
outside those token blocks. Text and its background meet WCAG AA (4.5:1) in both themes, including
diff added/removed lines, alerts, cards and status dots. Terminals use `terminalTheme(resolved)` and
update live when the resolved theme changes. The ThemeSelect sits in the status bar.

**Tests:** `defaults_to_system_and_follows_os`, `os_change_updates_resolved_theme_live`,
`choice_persists_and_applies_data_theme`, `system_choice_calls_set_theme_null`,
`storage_failure_falls_back_to_system`, `set_theme_failure_is_ignored`,
`theme_select_lists_three_options_and_changes_choice`, `terminal_theme_differs_by_theme`,
`css_has_no_literal_colours_outside_tokens`, `tokens_meet_contrast_in_both_themes`.
