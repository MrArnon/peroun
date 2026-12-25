# Mode colours Implementation Plan (Plan 3d)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to
> implement this plan task by task, with the blind-test protocol. Each task's status and its full
> detail live in `docs/tasks/<id>-<slug>.md`; this plan carries the rules shared by both.

**Goal:** the message box and the mode pill show the session's permission mode in the colours of
the agent's editor extension, in light and dark, kept apart from the attention colours by shape,
place and words. Release 0.6.1.

**Architecture:** three colour tokens per theme in `app/ui/src/App.css`, a `data-mode` attribute
on the composer root, and CSS rules scoped to the composer and its pill. No logic changes.

**Tech stack:** as before. No dependency changes.

**Spec:** `docs/specs/2026-12-25-mode-colours.md` (decided under the owner's delegation; the owner
chose "copy exactly" and accepted the clash with the attention colours on 2026-12-25).

## Global Constraints

- In-app and public text names no brand or product.
- The three new tokens are the only new colours; every other style uses existing tokens.
- Mode colours appear only on `.composer` and `.mode-pill`: never on tabs, Live rows, status
  dots, the status bar, the dock badge or the sidebar. Attention marks keep their filled badge,
  icon and word.
- Mode colours are graphics at 3:1 or more against their surfaces; the pill label stays the
  surface's text colour at 4.5:1 or more on every tint; `forced-colors: active` and
  `prefers-contrast: more` are handled.
- Initial JS grows by at most 0.3 KiB and CSS by at most 0.4 KiB (gzip -9) on top of 0.6.0.
- Synthetic test data only. Commits as Plan 3c's Global Constraints say; task ids never in code.

## Review Focus

1. A chat in Auto next to a tab with "Needs you", and a chat reporting bypass next to a "Failed"
   Live row: each attention mark keeps its badge, icon and word; no mode colour reaches a tab or
   row (P3-T39 `nothing_else_is_marked`; P3-T40 places check).
2. Manual and Don't ask look exactly as today (P3-T39 `mode_rules`).
3. The pill's accessible name is unchanged in every mode (P3-T39 `pill_icon_per_mode`).
4. The computed values match the extension's formulas within one step per channel in a real
   browser (P3-T40 values check).
5. Every rule using a `--mode-` token is scoped to the composer or its pill (P3-T39
   `colour_stays_on_the_composer`).

## Lanes

One lane; the two tasks run in order.

| Lane | Tasks, in order | Files the lane owns |
| --- | --- | --- |
| A — mode colours | P3-T39 → P3-T40 | `app/ui/src/App.css` (the tokens and mode rules), `app/ui/src/chat/Composer.tsx` (attribute and icon); tests: new `app/ui/tests/mode-colours/**`; then P3-T40's verification files |

Order: P3-T39 starts on `main` after 0.6.0 (P3-T38).

---

### P3-T39: Mode colours

**Files:** `app/ui/src/App.css`, `app/ui/src/chat/Composer.tsx`; Tests:
`app/ui/tests/mode-colours/{tokens,contrast}.test.ts`,
`app/ui/tests/mode-colours/composer-mode.test.tsx`.

**Behaviour:** `--mode-plan`, `--mode-auto`, `--mode-bypass` per theme; `data-mode` on the
composer; per-mode colour and tint; the box's resting edge (30% mix) and focus ring; the pill's
border, tint and mode icon; forced colours and more contrast.

**Tests:** `tokens_in_both_themes`, `mode_rules`, `focus_and_rest`, `media_rules`,
`colour_stays_on_the_composer`, `colours_pass_against_surfaces`, `labels_pass_on_tints`,
`composer_carries_the_reported_mode`, `pill_icon_per_mode`, `nothing_else_is_marked`.

### P3-T40: Verification and 0.6.1

- [ ] Gates on `main`; bundle against 0.6.0.
- [ ] The `modes` demo scene; values checked with the browser's relative colour syntax; screens in
  both themes; contrast and places checks; findings fixed in one wave.
- [ ] `docs/verification/plan-3d.md`; P2-T16 manual checks.
- [ ] Changelog; version 0.6.1; push, tag `v0.6.1`, release workflow, tap, bucket, README links.

## Deferred

- A colour for Don't ask (the extension has none).
- Mode colours on the send button, as the extension's classic look does.
