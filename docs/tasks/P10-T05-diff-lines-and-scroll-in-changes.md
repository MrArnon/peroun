---
id: P10-T05
title: "Diff lines and scroll in Changes"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T02]
test_commit: 0feac80dfa407347486ce021a5c65e31b2d7bc1e
feat_commit: d712c05ce7b07226e771b7b010cdf80b620aac62
---

# P10-T05: Diff lines and scroll in Changes

Lane B, first. Spec: Goal 4, Research R4, Section 4, Decision 23. The owner's bug: after resizing
the window, an untracked file's added lines are coloured only in a narrow band and the code looks
scrolled sideways.

## What the code does today

`.diff` (moved by P10-T02 into `app/ui/src/ui/diff.css`) is a grid with `grid-template-columns:
minmax(100%, max-content)`; a track of 100 % has no free space to grow into, so every line box is
as wide as the visible area and longer text overflows its background. The Changes view's figure
(`changes/HunkView.tsx`) keeps its scroll offsets when the file shown or its width changes.

## Files

- Modify: `app/ui/src/ui/diff.css`, `app/ui/src/changes/{HunkView,ChangesView}.tsx`
- Tests: new `app/ui/tests/p10-diff/**`; delete `app/ui/tests/interfaces-10/lane-b.test.ts`
- Changelog: `changelog.d/diff-line-colours.fixed.md`

## Behaviour

- `.diff`'s columns become `minmax(max-content, 1fr)`: each line box is as wide as the longest
  line or the visible area, whichever is wider; nothing else in the rule changes, so the chat's
  diffs get the same fix.
- `HunkView` takes a `resetKey` (the path and side shown): when it changes, the figure's
  `scrollLeft` and `scrollTop` go to 0. A resize observer on the figure sets `scrollLeft` to 0
  when its width changes (a change of height alone does nothing).

## Interfaces

```ts
export const HunkView: (props: { hunks: Hunk[]; resetKey: string }) => JSX.Element;
```

## Tests

- `the_diff_column_spans_the_longest_line`: the stylesheet's `.diff` rule has
  `grid-template-columns:
  minmax(max-content, 1fr)` (jsdom does no layout; the widths are P10-T19's headless check at three
  sizes: every line box as wide as the widest).
- `a_new_file_starts_at_the_left`: a figure scrolled to 300 px shows another path at 0 and 0.
- `a_width_change_scrolls_to_the_left`: the observer's callback with a new width sets 0; with the
  same width and a new height it leaves the offset.
- `chat_diffs_share_the_rule`: the chat's `DiffView` renders the `.diff` class the rule styles.

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T05)`.
- [ ] Implementer until green; `cargo xtask check`; `feat(P10-T05)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
