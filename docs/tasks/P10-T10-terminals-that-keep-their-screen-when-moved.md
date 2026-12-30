---
id: P10-T10
title: "Terminals that keep their screen when moved"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T02]
test_commit: 6eb0c86a9ff528a6be77f1e0b2d6aa57e98b64c4
feat_commit: beed3877cfa53589011fe247068ac1fe88fae270
---

# P10-T10: Terminals that keep their screen when moved

Lane E, first. Spec: Goal 3, Research R3, Section 3, Decision 13; P10-S1 E6's ruling. The owner's
bug: a terminal tab moved to another split or tab shows a blank pane, without prompt or
background, and lags.

## What the code does today

A tab moved to another pane mounts again there (each panel is a child of its pane). `TerminalTab`
disposes its terminal object on unmount and makes a new one on mount; the core sends a pty's output
once and keeps only what came before the first resize, so the new terminal has nothing to show
until the shell prints again.

## Files

- Modify: `app/ui/src/{TerminalTab.tsx,terminalAttach.ts}`, the terminal rules in
  `app/ui/src/TerminalTab.tsx`'s host style (no `App.css` change: the background is set inline from
  the theme's terminal colour)
- Tests: new `app/ui/tests/p10-terminal/**`; delete `app/ui/tests/interfaces-10/lane-e.test.ts`
- Changelog: `changelog.d/terminal-move.fixed.md`

## Behaviour

- A registry in `terminalAttach.ts` keeps one live terminal per pty id: its object, its fit add-on,
  its element and its listeners. `attach(host, ptyId, …)` takes a parked one when there is one
  (moves its element into `host`, fits it, sends the size with `ptyResize` only when the columns or
  rows changed) and otherwise makes one as today.
- On unmount `TerminalTab` parks the terminal instead of disposing it: its element moves into a
  hidden holder outside the panes (`display: none` is not used, so its size stays), its pty
  listeners stay, and a timer of `TERMINAL_PARK_MS` disposes it unless a mount takes it first.
- `releaseTerminal(ptyId)` (P10-T02's wire, called when a terminal tab closes) disposes at once,
  parked or not.
- The host div's background is the theme's terminal background from its first paint, so a
  terminal still loading never shows the panel's colour.
- The first chunk grows by at most lane E's share (150 B together with P10-T11): the registry and
  the park live in the lazy `terminalAttach` chunk (3 KiB).

## Interfaces

```ts
// terminalAttach.ts
export function attach(el: HTMLElement, ptyId: string, make: () => { term: Terminal;
  fit: FitAddon }, alreadyExited: boolean): () => void;   // the returned function parks
export function release(ptyId: string): void;
// TerminalTab.tsx (P10-T02's stub, filled here)
export function releaseTerminal(ptyId: string): void;
export const TERMINAL_PARK_MS = 10_000;                   // releaseLimits.ts
```

## Tests

UI, `app/ui/tests/p10-terminal/`, the terminal library mocked as `TerminalReattach.test.tsx` mocks
it, fake timers: `a_moved_terminal_keeps_its_object_and_screen` (a tab moved between two panes:
one `Terminal` made, none disposed, its element in the new pane, `open` called once),
`a_parked_terminal_is_disposed_after_the_limit` (disposed at 10,000 ms, not at 9,999),
`closing_a_tab_releases_at_once`, `the_host_has_the_terminal_background_from_the_start`,
`a_taken_terminal_fits_and_sends_its_size` (a resize only when the size changed). P10-T19's
headless round moves a real terminal and reads its screen (P10-S1 E6's method).

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T10)`.
- [ ] Implementer until green; `cargo xtask check`; `feat(P10-T10)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.

## From P10-S1

P10-S1's rulings (spec, Amendments from P10-S1) hold over the passages above.

- **Tests (P8).** The park keeps buffer, renderer and colours with no redraw; read the screen after
  one frame (WebKit paints the first frame late).

## Record

- **Room.** By the gate's encoder the first chunk is 167,592 B, 98 B over the base's 167,494 B,
  which leaves 52 B of lane E's 150 B for P10-T11. The lazy `terminalAttach` chunk is 1,279 B of
  its 3 KiB.
