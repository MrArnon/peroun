---
id: P2-T24
title: "Dialogs, demo screens and verification"
plan: plan-2b-design-pass
status: in-progress
depends_on: [P2-T23, P2-T25]
test_commit: d083351
feat_commit: null
---

# P2-T24: Dialogs, demo screens and verification

**Files:** `app/ui/src/workspace/NewSessionDialog.tsx`, `app/ui/src/profiles/*.tsx`,
`app/ui/src/App.css`, `app/ui/demo.html`, `app/ui/src/demo/*.tsx`, `app/ui/vite.config.ts`;
Tests: `app/ui/tests/dialogs/*.test.tsx`.

**Behaviour:** Dialogs use the overlay surface, a title, grouped labelled fields with help text,
inline validation messages and one primary button; existing roles and names stay. A dev-only
`demo.html` entry (never in the production build — the budget step checks `index.html` only, and
the build input excludes it) renders the shell with synthetic data in fixed states (empty app,
two panes with chat including cards, tool group, diff and hooks, attention states on tabs and
Live sessions, settings) so the look can be
reviewed in a browser in both themes.

**Tests:** `dialog_fields_have_labels_and_help`, `inline_validation_messages`,
`one_primary_button_per_dialog`.

- [ ] Gates: `cargo xtask check` (with the budget step), `cargo xtask linux`,
  `cargo xtask windows-check`.
- [ ] Visual review: screenshots of each demo state in light and dark at 1280×800 and 900×700,
  reviewed against the spec; findings fixed in one wave.
- [ ] `docs/verification/plan-2b.md`; changelog fragments; version 0.3.0.
