---
id: P11-T08
title: "Hiding activity bar buttons"
plan: plan-11-release-1-1-1
status: done
depends_on: [P11-T02]
test_commit: 0e229bdb601e1657de24100d3dc0dd985b35b734
feat_commit: afc6d02c353dca0592c29d26cb816715e9822c9b
---

# P11-T08: Hiding activity bar buttons

Lane E. Spec: Goal 11; Section 9; Limits (`ACTIVITY_VIEWS_MAX`); Budgets (lane E's 300 B);
Decision 19. The owner asked to hide activity bar buttons from a right-click checklist, as an
editor's sidebar does: all shown by default, then the owner's last choice.

## Files

- Modify: `app/ui/src/workspace/ActivityBar.tsx`, `app/ui/src/workspace/activityPrefs.ts`
  (replacing P11-T02's stub)
- Create: `app/ui/src/workspace/activityMenu.tsx` (replacing P11-T02's stub)
- Tests: new `app/ui/tests/p11-activity/**`; 1.1.0's activity bar and marker tests updated only
  where a new wrapper changes their setup (named in the report); deletes
  `app/ui/tests/interfaces-11/lane-e.test.ts`
- Changelog: `changelog.d/activity-bar-hide.added.md`

## Behaviour

The spec's Amendments from the design review (A24, A30) are part of this file.

- **The checklist.** A `contextmenu` event anywhere on the bar, or Shift+F10 or the context menu
  key on one of its buttons, prevents the default menu and loads `activityMenu` (lazy), which
  renders the frozen `ContextMenu` labelled "Activity bar buttons" at the pointer (or at the
  focused button) with one `kind: "checkbox"` item per view in the bar's order, named by
  `VIEW_TITLE`, `checked` when shown. Picking an item flips it through `setActivityHidden` and
  closes the menu; focus returns as `ContextMenu` returns it.
- **Settings** is always checked, with `disabled: "Settings always stays"`.
- **Plugins and MCP**, when hidden, is drawn while `mcpWatch.problems()` lists one (with its
  marker), and hidden again when none remains; its item then shows "Shown while it has a problem"
  at its end through `MenuChoice.hint` (`disabled` is not set: it can still be ticked).
- **Storage** (`activityPrefs.ts`): `peroun.activityHidden`, a JSON list of view ids; absent or
  unreadable means all shown; a list is read without unknown ids, without `settings`, without
  repeats and without what comes after `ACTIVITY_VIEWS_MAX` entries.
  `useActivityHidden` follows the `storage` event (other windows) and its own writes, as
  `groupPrefs.ts` does; `setActivityHidden` writes and answers `false` when the write is refused,
  and the bar then stays as it was and the menu's place shows "Peroun could not save this choice."
  (a polite status for 8 s).
- **Hidden means not drawn.** A hidden button is not in the bar's tab order; its view stays
  reachable by its keys and menus; a hidden button whose view is open stays hidden and the view
  stays open.
- The first chunk grows by at most 300 B: the stored list's read and the right-click wire; the
  menu and its items load lazily.

## Tests

UI tests, `app/ui/tests/p11-activity/`, rendering `ActivityBar` alone and through App with
`app/ui/tests/theme/harness.ts`; elements by role and accessible name:

- `right_click_opens_the_checklist` (on a button and on the bar's empty end),
  `the_menu_key_opens_it` (Shift+F10 and the context menu key on a focused button).
- `unticking_hides_a_button`, `ticking_shows_it_again` (each of the five that can be hidden).
- `settings_cannot_be_hidden`: its item is checked and disabled with "Settings always stays";
  picking it changes nothing.
- `plugins_shows_while_it_has_a_problem`: hidden, a problem arrives: the button and its marker
  show; the problem clears: hidden again.
- `the_choice_is_stored` (the key and its JSON), `other_windows_follow` (a `storage` event).
- `unknown_and_unreadable_storage_show_all` (an unknown id, `settings`, a repeat, a non-list,
  invalid JSON, seven ids: read as the Storage rule says).
- `the_plugins_item_notes_its_problem` (its hint while hidden with a problem).
- `a_refused_write_says_so` (a `setItem` that throws).
- `a_hidden_view_stays_open`.
- `the_menu_is_lazy`: `ActivityBar` imports `activityMenu` only through `lazy()`.

## Amendments from P11-S1

The spec's Amendments from P11-S1 hold over this file where they differ:

- **P14.** A direct prototype costs 410 B of the first chunk (the read 185 B, the wires 225 B), over
  lane E's 300 B; with two trims it costs 284 B: `activityPrefs.ts` reads its list through
  `groupPrefs.ts`' `useGroupList(ACTIVITY_HIDDEN_KEY)` (the same parse, cache and `storage`
  event) and applies A24's filters to the list it answers; and the bar has one `onKeyDown` for
  Shift+F10 and the context menu key, reading the focused button from the event, instead of one
  per button. Take both trims first; the allowance stays 300 B.

## Record

- **First chunk** by the gate's encoder: 169,607 B at the base, **169,946 B** after (+339 B of
  lane E's 300 B: 39 B over, for the reserve to cover or the controller to rule on). The
  one-handler trim is taken. The `useGroupList` trim measured +261 B but fails
  `other_windows_follow`, which wants another key's `storage` event to leave the bar alone while
  `useGroupList` reads every list again on any key's event; the list is therefore kept by
  `activityPrefs.ts` itself, following only its own key (+77 B over the trim).
- **`activityMenu`**: 746 B of its 2 KiB.

## Steps

- [x] Test author (blind): the tests above; they fail; `test(P11-T08)` (deleting `lane-e.test.ts`).
- [ ] Implementer until green; `cd app/ui && npx vitest run && npx tsc --noEmit`, `cargo xtask
  check --fast`; the first chunk within lane E's 300 B and `activityMenu` within its budget,
  recorded here; `feat(P11-T08)`.
- [ ] Reviewer: spec compliance, the test diff empty, the first chunk, the gate.
