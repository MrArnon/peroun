---
id: P2-T34
title: "Identity"
plan: plan-2c-usability
status: in-progress
depends_on: [P2-T24]
test_commit: 4394317
feat_commit: null
---

# P2-T34: Identity

**Files:** `app/ui/src/App.css` (colour roles), `app/ui/src/ui/icons.tsx` (brand mark),
`app/ui/src/workspace/EmptyState.tsx`, `brand/` (mark source SVG, icon sources), `app/src-tauri/icons/`;
Tests: `app/ui/tests/design/identity.test.ts`.

**Behaviour:** colour roles per the spec (storm indigo accent, lightning gold, oak green, fire red,
ash and stone neutrals) at AA in both themes; an original six-petal thunder rosette as the brand
mark in the empty state and the app icon sources; functional icons unchanged.

**Tests:** `roles_meet_aa_in_both_themes`, `brand_mark_renders_with_title`,
`empty_state_shows_brand_mark`.
