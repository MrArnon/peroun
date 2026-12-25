---
id: P3-T39
title: "Mode colours"
plan: plan-3d-mode-colours
status: done
depends_on: [P3-T38]
test_commit: 975ed0a7688ee7377f5f57b661ce2b85e9d557c5
feat_commit: 871701a52919b1de36ca509caae89e3c89c490d4
---

# P3-T39: Mode colours

Plan 3d. The message box and the mode pill take the mode colours of the agent's editor extension,
as `docs/specs/2026-12-25-mode-colours.md` computes them, in light and dark, and nowhere else.

## Files

- Modify: `app/ui/src/App.css` (three tokens per theme and the mode rules),
  `app/ui/src/chat/Composer.tsx` (the `data-mode` attribute and the pill's mode icon)
- Tests: `app/ui/tests/mode-colours/tokens.test.ts`, `app/ui/tests/mode-colours/contrast.test.ts`,
  `app/ui/tests/mode-colours/composer-mode.test.tsx`
- Changelog: `changelog.d/mode-colours.added.md`

## Behaviour

- **Tokens** in `:root` and `:root[data-theme="dark"]`:

  | Token | Light | Dark |
  | --- | --- | --- |
  | `--mode-plan` | `#005fb8` | `#2b8fed` |
  | `--mode-auto` | `#c6613f` | `#c6613f` |
  | `--mode-bypass` | `#ce1f3c` | `#f84e5d` |

- **Attribute:** the `.composer` root carries `data-mode` with the mode the agent reports (`auto`,
  `plan`, `acceptEdits`, `default`, `dontAsk`, `bypassPermissions`), and none while the mode is
  unknown.
- **Rules**, all scoped to `.composer[data-mode=…]`:
  - `plan`: `--mode-color: var(--mode-plan)`, `--mode-tint: color-mix(in srgb, var(--mode-color)
    18%, transparent)`;
  - `acceptEdits`: `--mode-color: var(--fg)`, tint 7% in light and 10% in dark;
  - `auto`: `--mode-color: var(--mode-auto)`, no tint;
  - `bypassPermissions`: `--mode-color: var(--mode-bypass)`, tint 16%;
  - `default` and `dontAsk`: no rule (the box keeps its usual look).
- **Message box** (`.composer-box`) when `--mode-color` is set: border `color-mix(in srgb,
  var(--mode-color) 30%, var(--surface-2-bg))` at rest, background the tint layered over
  `--surface-2-bg`; on `:focus-within` the border and the 1 px ring `var(--mode-color)`.
  `@media (prefers-contrast: more)` uses the full mode colour at rest.
- **Mode pill:** border `var(--mode-color)`, background the tint over `--surface-1-bg`, and a
  12 px mode icon before the label in `var(--mode-color)`: a filled circle for Plan, Auto and
  Bypass, a check for Accept edits, none for Manual and Don't ask. The label keeps
  `--surface-1-fg`; the accessible name is unchanged ("Mode: Plan").
- `@media (forced-colors: active)` removes the mode colours, tints and icon colour, keeping the
  system's colours.
- No `--mode-*` token or `data-mode` rule outside `.composer` and `.mode-pill`: tabs, Live rows,
  status dots, the status bar and the sidebar never change.
- The other choice menus (model, effort) are not coloured; only the mode pill.
- Initial JS grows by at most 0.3 KiB and CSS by at most 0.4 KiB.

## Tests

`app/ui/tests/mode-colours/tokens.test.ts`, reading `App.css` as text:

- `tokens_in_both_themes`: the three tokens with the values above in `:root` and in
  `:root[data-theme="dark"]`.
- `mode_rules`: each of `plan`, `acceptEdits`, `auto`, `bypassPermissions` has a
  `.composer[data-mode="…"]` rule setting `--mode-color` as above; `plan` has an 18% tint,
  `bypassPermissions` 16%, `auto` none; no rule for `default` or `dontAsk`.
- `focus_and_rest`: a `:focus-within` rule on the box uses `var(--mode-color)` for border and
  ring; the resting border mixes it 30% with `--surface-2-bg`.
- `media_rules`: `prefers-contrast: more` and `forced-colors: active` rules exist and touch the
  mode colour.
- `colour_stays_on_the_composer`: every rule that uses `--mode-` has `.composer` or `.mode-pill`
  in its selector; no other selector names `data-mode`.

`app/ui/tests/mode-colours/contrast.test.ts` (WCAG relative luminance, computed in the test):

- `colours_pass_against_surfaces`: each mode colour against `--surface-2-bg` and
  `--surface-1-bg` in each theme is at least 3:1.
- `labels_pass_on_tints`: `--surface-1-fg` on each tint mixed over `--surface-1-bg`, and `--fg` on
  each tint over `--surface-2-bg`, is at least 4.5:1.

`app/ui/tests/mode-colours/composer-mode.test.tsx`:

- `composer_carries_the_reported_mode`: mode `plan` → `data-mode="plan"`; `null` → no attribute.
- `pill_icon_per_mode`: Plan, Auto and a reported `bypassPermissions` show the circle icon;
  Accept edits the check; Manual and Don't ask none; the pill's name stays "Mode: <label>".
- `nothing_else_is_marked`: in a rendered `Workspace` with a chat in Auto, no tab, Live row or
  status element carries `data-mode`.

## Steps

- [ ] Write the tests above in a sparse worktree without implementation sources.
- [ ] Run `npm run --workspace app/ui test:run -- tests/mode-colours`; they fail. Commit
  `test(P3-T39): …`.
- [ ] Tokens and rules in `App.css`; the attribute and icon in `Composer.tsx`.
- [ ] The tests pass, and every composer test; `npm run --workspace app/ui typecheck`;
  `cargo xtask check` (record the bundle sizes).
- [ ] Changelog fragment ("The message box and the mode pill show the session's mode in colour:
  blue for Plan, orange for Auto, the text colour for Accept edits, red when the agent reports
  bypass.") and `feat(P3-T39): …`.
