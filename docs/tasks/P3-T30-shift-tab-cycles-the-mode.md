---
id: P3-T30
title: "Shift+Tab cycles the mode"
plan: plan-3c-composer-and-sessions
status: done
depends_on: [P3-T29]
test_commit: aa821c3c0a2d6dda483d4aea83eb12bc4b48b657
feat_commit: c747fced4ce70ddca1b2c32281f5ff12c573dcf3
---

# P3-T30: Shift+Tab cycles the mode

Lane E, third. In the message box, Shift+Tab moves to the next permission mode, as the agent's own
tools do; a setting gives Shift+Tab its usual focus move back.

## Files

- Modify: `app/ui/src/chat/Composer.tsx`, `app/ui/src/workspace/SettingsView.tsx`
- Create: `app/ui/src/chat/modeCycle.ts`
- Tests: `app/ui/tests/composer/mode-cycle.test.tsx`, `app/ui/tests/composer/mode-cycle-setting.test.tsx`
- Changelog: `changelog.d/shift-tab-mode.added.md`

## Behaviour

- **Order:** Auto → Plan → Accept edits → Manual → Auto (the order of the mode menu's main
  modes). From Don't ask, a mode only the agent reported (such as bypass), or no known mode, the
  next is Auto.
- **Key:** Shift+Tab in the message box, with no other modifier and outside an IME composition,
  when the setting is on, the composer is not `disabled`, the mode is known, `onSetMode` is given,
  and neither the slash list nor the mention picker is open: the default is prevented,
  `onSetMode(next)` is called, and a polite live region (visually hidden, mounted empty) says
  "Mode: <label>". In every other case Shift+Tab does what it always did.
- **Setting:** Settings → Sessions gains a checkbox "Shift+Tab in the message box changes the
  mode", on by default, with the description "Turn off to move focus back with Shift+Tab, as
  elsewhere." It is stored under `peroun.shiftTabCyclesMode` (`"false"` when off); storage errors
  keep it in memory for the run. Composers already open follow a change at once.
- Initial JS grows by at most 0.25 KiB together with P3-T37's keys.

## Interfaces

```ts
// app/ui/src/chat/modeCycle.ts
export function nextMode(mode: string | null): string;
export function shiftTabCycles(): boolean;
export function setShiftTabCycles(on: boolean): void;
export function onShiftTabCyclesChange(listener: () => void): () => void;
export const SHIFT_TAB_KEY = "peroun.shiftTabCyclesMode";
```

## Tests

`app/ui/tests/composer/mode-cycle.test.tsx`, rendering `Composer`:

- `next_mode_order`: `nextMode` of `auto`, `plan`, `acceptEdits`, `default`, `dontAsk`,
  `bypassPermissions` and `null` → `plan`, `acceptEdits`, `default`, `auto`, `auto`, `auto`,
  `auto`.
- `shift_tab_sets_the_next_mode`: mode `plan`, Shift+Tab in the box → `onSetMode("acceptEdits")`,
  the default prevented, focus still in the box, the live region says "Mode: Accept edits".
- `other_keys_and_modifiers_do_nothing`: Tab, Ctrl+Shift+Tab, Alt+Shift+Tab and Shift+Tab during
  composition → no call.
- `lists_open_keep_shift_tab`: with the slash list or the mention picker open → no call.
- `no_mode_or_disabled_does_nothing`: unknown mode, `disabled`, or no `onSetMode` → no call and
  the default not prevented.
- `live_region_mounted_empty`: before any press the region exists and is empty.

`app/ui/tests/composer/mode-cycle-setting.test.tsx`:

- `setting_is_on_by_default`: the checkbox in Settings → Sessions is checked, with its
  description.
- `turning_it_off_restores_focus_move`: unchecking stores `"false"`; an open composer's
  Shift+Tab then calls nothing and is not prevented.
- `storage_failure_keeps_the_choice`: `localStorage.setItem` throws → the choice holds for the run.

## Steps

- [ ] Write the tests above in a sparse worktree without implementation sources.
- [ ] Run `npm run --workspace app/ui test:run -- tests/composer/mode-cycle`; they fail. Commit
  `test(P3-T30): …`.
- [ ] `modeCycle.ts`; the composer's key and live region; the setting.
- [ ] The tests pass, and the other composer tests; `npm run --workspace app/ui typecheck`;
  `cargo xtask check`.
- [ ] Changelog fragment ("Shift+Tab in the message box switches to the next mode; Settings can
  turn it off.") and `feat(P3-T30): …`.
