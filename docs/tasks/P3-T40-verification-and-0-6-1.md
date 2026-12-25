---
id: P3-T40
title: "Verification and 0.6.1"
plan: plan-3d-mode-colours
status: done
depends_on: [P3-T39]
test_commit: null
feat_commit: 998adb5441177563c4e3f70d1a282cfc830204c1
---

# P3-T40: Verification and 0.6.1

Runs on `main` after P3-T39. The browser demo with Playwright is used for the visual check, as for
0.5.1 and 0.6.0. Tag and push without asking.

## Files

- Create: `docs/verification/plan-3d.md`
- Modify: `app/ui/src/demo/**` (one new scene), `app/ui/tests/demo/**` (its key),
  `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CHANGELOG.md`, `changelog.d/**`
  (fragments removed), `docs/tasks/*.md` front matter, and the version files of P3-T38 plus the
  Linux commands in `README.md`
- Screenshots stay outside the repository (for example `/tmp/peroun-3d-shots/`).

## Behaviour

### Demo scene

`modes` in `app/ui/src/demo/scenes.ts`: four chat panes side by side (Plan, Auto, Accept edits,
Manual) and a fifth state of a session reporting bypass, with one message box focused, and a tab
with the "Needs you" mark and a Live row with "Failed" in view, so the colours sit next to the
attention marks.

### Checks

- **Values.** In the demo page, evaluate the extension's formulas with the browser's relative
  colour syntax (`oklab(from #005FB8 clamp(.4, l, .56) a b)`, `oklab(from #0078D4 clamp(.64, l, .8)
  a b)`, and the error-mark and bypass formulas of the spec) through `getComputedStyle`, and
  compare with the tokens; a difference above one step per channel is fixed in the tokens and
  recorded.
- **Screens.** `modes`, `chat`, `attention` and `mode-menu`, in light and dark, at 1280×800 and
  900×700, focused and unfocused; `forced-colors` emulated once; `prefers-contrast: more` once.
- **Contrast.** For each mode and theme, the rendered pill border and box border against their
  backgrounds (from `getComputedStyle`) at least 3:1, the pill label at least 4.5:1.
- **Places.** No tab, Live row, status dot or status bar element has a computed colour equal to a
  mode token.
- Findings fixed in one wave and shot again.

### Manual checks added to P2-T16

"Mode colours (0.6.1)": on each system, switch modes with the pill and with Shift+Tab, in both
themes, and check that the colour follows at once; with the system's high contrast mode (Windows)
and increased contrast (macOS) the box still has a visible edge; a screen reader announces the
mode by name only.

### Release

- Gates on `main`: `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check`.
- Bundle: initial JS and CSS, with the change from 0.6.0 (at most 0.3 KiB JS, 0.4 KiB CSS).
- Product-name sweep, as in P3-T18.
- `docs/verification/plan-3d.md`, short: date, machine, commits; gates and bundle; the value check
  table (formula, expected, computed); screens and findings; the accepted clash with the attention
  colours and how shape, place and words keep them apart; manual checks added.
- `cargo xtask changelog 0.6.1`; delete the fragments; version 0.6.1; `cargo xtask tasks`; P3-T39
  and P3-T40 done.
- Commits: `docs(P3-T40): Plan 3d verification`, then `chore(P3-T40): release 0.6.1`.
- Push `main`, tag `v0.6.1`, push the tag; watch the release workflow until it publishes "Peroun
  0.6.1"; the tap, the bucket and the README's download links, pushed.

## Tests

The demo scene key; the rest is the checklist.

## Steps

- [ ] Gates on `main`; bundle numbers.
- [ ] The `modes` scene and its key.
- [ ] Value check, screens, contrast and places in the browser; findings fixed and shot again.
- [ ] Product-name sweep.
- [ ] `docs/verification/plan-3d.md`; P2-T16 manual checks.
- [ ] Changelog assembled; version 0.6.1; task board updated; the two commits.
- [ ] Push `main`, tag `v0.6.1`, push the tag; release workflow green; tap, bucket and README links.
