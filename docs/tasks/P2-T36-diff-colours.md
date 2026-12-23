---
id: P2-T36
title: "Diff colours"
plan: plan-2c-usability
status: in-progress
depends_on: [P2-T24]
test_commit: 5d7d809
feat_commit: null
---

# P2-T36: Diff colours

**Files:** `app/ui/src/chat/DiffView.tsx`, `app/ui/src/chat/wordDiff.ts`, `app/ui/src/App.css`;
Tests: `app/ui/tests/diff/*.test.tsx`.

**Behaviour:** added and removed lines on green and red tints, changed words within a changed line
on a stronger tint (a small in-house word diff, no dependency), a gutter bar per changed line;
`--add-*` and `--del-*` pairs plus word pairs at AA in both themes; the component takes old and new
text so the code viewer can reuse it.

**Tests:** `added_and_removed_lines_marked`, `changed_words_marked_within_line`,
`unchanged_lines_unmarked`, `diff_pairs_meet_aa`.
