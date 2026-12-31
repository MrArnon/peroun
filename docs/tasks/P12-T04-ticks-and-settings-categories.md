---
id: P12-T04
title: "Ticks and Settings categories"
plan: plan-12-release-1-2-0
status: done
depends_on: []
test_commit: 96c005f6950de11a92f7d43232b490c7cb9a0149
feat_commit: b1686968e04230adc6a56f86d91687f482319a56
---

# P12-T04: Ticks and Settings categories

Lane C, branch `lane/p12-c` from `lane/p12-int`. Spec: Goal 3; Design C1 to C3; Limits; Budgets
(`SettingsView` 6 KiB); Decisions 7 to 10. The owner's two requests of 2026-12-31: a visible
tick on each shown activity bar button, and Settings grouped into folded categories like the
session list's groups.

## Files

- Modify: `app/ui/src/explorer/ContextMenu.tsx`, `app/ui/src/explorer/explorer.css`,
  `app/ui/src/workspace/activityMenu.tsx` (only if needed), `app/ui/src/workspace/SettingsView.tsx`,
  `app/ui/src/editor/lsp/LanguageSettings.tsx` and `app/ui/src/agents/AgentSettings.tsx` (their
  outer `<section>` and `<h3>` only; `AgentSettings` keeps a `<div className="agent-settings">`
  wrapper), `app/ui/src/App.css` (the fold rules beside
  `.group-toggle`), `app/ui/src/demo/scenes.ts`, `app/ui/src/demo/steps.ts`,
  `app/ui/lazy-chunks.d/SettingsView.json` (5 → 6)
- Create: `app/ui/src/workspace/settingsFolds.tsx` (the fold component and its stored list),
  `app/ui/src/demo/release120.ts`
- Tests: new `app/ui/tests/p12-activity/**`, `app/ui/tests/p12-settings/**`,
  `app/ui/tests/demo/release120-scenes.test.tsx`; changed by the test author: the item-text checks
  of `app/ui/tests/p11-activity/checklist.test.tsx` (`expectChecklist`) and
  `app/ui/tests/demo/release111-scenes.test.tsx:123-130`, to read an item's text without
  `.explorer-menu-mark`; earlier Settings, agent-settings and language-settings tests changed only
  where a heading's markup moves (named in the report)
- Changelog: `changelog.d/activity-bar-ticks.added.md`, `changelog.d/settings-folds.added.md`

## Behaviour

- **C1. The tick.** Every `kind: "checkbox"` item of `ContextMenu` starts with
  `<span className="explorer-menu-mark" aria-hidden="true">`, "✓" when checked, empty otherwise,
  1.2em wide, `currentColor`. Names and `aria-checked` unchanged; radio and plain items unchanged.
- **C2. The categories**, in this order, with these headings and ids: Appearance (`appearance`),
  Sessions (`sessions`), Chat (`chat`), Notifications (`notifications`), Connections
  (`connections`), Viewers (`viewers`), Language servers (`languages`), Agents (`agents`). Each is
  `<section role="group" className="settings-section" aria-labelledby>` with
  `<h3><button className="settings-fold-toggle" aria-expanded aria-controls>` and an always
  rendered body `<div id hidden={folded}>`; the chevrons
  "▾ " and "▸ " as `.group-toggle`'s. All start unfolded.
- **Storage.** `peroun.settingsFolded`: a JSON list of folded ids; absent, invalid JSON or not a
  list: none folded; unknown ids and repeats dropped. `storage` events from other windows apply.
  A throwing write changes the fold in this window only (an in-memory overlay), without a
  message; the next `storage` event replaces the overlay with the stored list.
- **"Fold all" / "Unfold all"**: one button above the first category; "Fold all" while any is
  open, "Unfold all" when all are folded; one write of the whole list, ids in category order.
- **Mounting.** The content of a body never opened since Settings mounted is not rendered (the
  body `div` is); once opened the content stays mounted, the body `hidden` while folded.
- **C3.** Demo states `p12-settings-folds` (Chat and Notifications folded) and
  `p12-activity-ticks` (the checklist open, Search and Agent configuration hidden, Settings ticked
  and
  disabled), described in `release120.ts` like `release111.ts`'s. The report notes the README
  shot P12-T05 takes: `docs/images/settings-folds-light.png` from `p12-settings-folds`.

## Tests

UI tests, elements by role and accessible name; Settings through `app/ui/tests/theme/harness.ts`;
`../../src/api` mocked as `app/ui/tests/settings/` does.

`app/ui/tests/p12-activity/`:

- `a_shown_button_has_a_tick`: right click the bar; each checked item's `.explorer-menu-mark`
  holds "✓"; an unchecked one's is empty.
- `the_tick_follows_a_flip`: untick Search, reopen: its mark is empty; tick it again: "✓".
- `the_tick_is_hidden_from_the_name`: the item's accessible name is its title alone; the mark has
  `aria-hidden="true"`.
- `settings_shows_its_tick_while_disabled`.
- `radio_items_have_no_mark`: a `ContextMenu` with radio items renders no `.explorer-menu-mark`.

`app/ui/tests/p12-settings/`:

- `the_categories_in_order`: eight level-3 headings, names and order as C2, each holding one
  button with `aria-expanded="true"` and an `aria-controls` that names an element.
- `a_toggle_folds_and_unfolds`: click "Chat": `aria-expanded` false, its body hidden (the checkbox
  "Show tool details unfolded" not in the accessible tree); Enter and Space on the focused toggle
  flip it again; the focus stays on the toggle.
- `the_fold_is_stored`: after folding Chat and Viewers, `peroun.settingsFolded` is
  `["chat","viewers"]` (in folding order); a remount shows both folded.
- `bad_storage_folds_nothing`: invalid JSON, a non-list, unknown ids, repeats: read as the rule
  says.
- `other_windows_follow`: a `storage` event with `["sessions"]` folds Sessions.
- `a_refused_write_folds_here_only`: `setItem` throws; the click still folds; no alert; a later
  `storage` event with `[]` unfolds it.
- `the_categories_are_groups`: each category has `role="group"` named by its heading; no new
  `region` landmarks.
- `fold_all_and_unfold_all`: "Fold all" folds eight, stores the ids in category order and reads
  "Unfold all"; pressing it unfolds
  all and reads "Fold all"; one `setItem` per press.
- `an_unopened_body_is_not_rendered`: stored all folded, mount Settings: the agent and language
  slots' lazy modules are not requested (the mocked slot records no render).
- `an_opened_body_stays_mounted`: open Connections, fold it: its panel's element is still in the
  document (by `container.querySelector`), hidden.
- `headings_keep_their_names`: `getByRole("heading", { name: "Agents" })` and
  `"Language servers"` are found once each.

`app/ui/tests/demo/release120-scenes.test.tsx`: both states render and are listed with their
descriptions; no brand names in their text.

## Gate

`cargo xtask check --fast`; `cd app/ui && npx vitest run && npx tsc --noEmit`. Budgets:
`ContextMenu` 2 KiB, `SettingsView` 6 KiB, `AgentSettings` 6 KiB, `LanguageSettings` 3 KiB;
first chunk +0 B; `App.css` at most 1 KiB of new rules.
