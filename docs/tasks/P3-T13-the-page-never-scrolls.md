---
id: P3-T13
title: "The page never scrolls, and the app fills the window at every size"
plan: plan-3b-feedback
status: done
depends_on: []
test_commit: 5157cfdca004cef1873907db992113b72743408b
feat_commit: e3ed7cfc170d610f5009a5ed07885ef9132ca26d
---

# P3-T13: The page never scrolls, and the app fills the window at every size

Lane A, first task (P3-T16 follows on the same file). Plan: `docs/plans/plan-3b-feedback.md`.

## Files

- Modify: `app/ui/src/App.css`; `app/src-tauri/tauri.conf.json` (the `main` window's `minWidth`
  and `minHeight` only)
- Tests: `app/ui/tests/layout/viewport-css.test.ts`, `app/src-tauri/tests/window_config.rs`
- Changelog: `changelog.d/page-never-scrolls.fixed.md`

## Behaviour

- The document itself never scrolls. `html`, `body` and `#root` are exactly the size of the
  window, hide overflow and have no overscroll bounce, so a layer that sticks out (an open menu
  near the bottom, a toast, a dialog) can never make the page taller than the window.
- `.app` fills `#root` (`height: 100%`) instead of `100vh`, and hides overflow. Only the panels
  inside it scroll: the sidebar, the message list, the Plugins and MCP panels, Settings.
- The layout is pure CSS, so it follows the window as it is resized, larger or smaller, and nothing
  is left blank or scrolled away after a resize.
- The main column (`.app main`) can shrink below its content's width and height; a long line in a
  panel never widens the window's grid.
- The main window cannot be made smaller than 720×480, below which the activity bar, sidebar and a
  chat no longer fit. Its default size stays 800×600.

## Interfaces

CSS, in `App.css`:

```css
html,
body,
#root {
  height: 100%;
  overflow: hidden;
  overscroll-behavior: none;
}
```

That exact selector list, one selector per line as the formatter writes it, in its own rule. The
existing `body` rule keeps `margin: 0`. `.app` gains `height: 100%` and `overflow: hidden` and
loses `height: 100vh`. The `.app main` rule gains `min-width: 0` (it has `min-height: 0`).

`tauri.conf.json`, in the window whose `label` is `main`: `"minWidth": 720, "minHeight": 480`.

Nothing else changes: no new class, no token, no script.

## Rulings

1. No `100vh`, `100dvh` or `100svh` anywhere in the UI's CSS; heights come from `#root`. Width
   units (`cqw`, `vw` inside `calc` or `max-width`) are not affected by this rule.
2. jsdom does no layout, so the tests here check the CSS contract and the window config; the real
   rendering (no page scroll at 1280×800, 900×700 and 1280×1200, and after resizing between them)
   is checked in the browser by P3-T18.
3. If P3-T18's screenshots or the owner's desktop still show an unpainted band while the native
   window is resized, that is the window's own background, not this CSS, and P3-T18 records it as
   a finding rather than this task growing a Rust change.

## Tests

UI, `app/ui/tests/layout/viewport-css.test.ts`. Vitest turns imported CSS into an empty module,
so the test reads `app/ui/src/App.css` (and, for the third test, every `.css` file under
`app/ui/src/`) as text, as `app/ui/tests/layout-css.test.ts` does, with a helper that finds a
rule by its exact selector text (a selector list is matched with its line breaks).

- `page_is_locked_to_the_viewport`: the rule for `html,\nbody,\n#root` has `height: 100%`,
  `overflow: hidden` and `overscroll-behavior: none`; the `body` rule has `margin: 0`.
- `app_fills_its_root`: the `.app` rule has `height: 100%` and `overflow: hidden`, and no `height`
  of `100vh`.
- `no_viewport_heights`: no CSS file under `app/ui/src/` contains `100vh`, `100dvh` or `100svh`.
- `main_column_can_shrink`: the `.app main` rule has `min-height: 0` and `min-width: 0`; the
  `.app` rule's `grid-template-columns` ends in `minmax(0, 1fr)`.

Rust, `app/src-tauri/tests/window_config.rs` (reads `tauri.conf.json` from
`CARGO_MANIFEST_DIR`, as `capabilities.rs` reads the capability file):

- `main_window_has_a_minimum_size`: the window with `label` `main` has `minWidth` 720 and
  `minHeight` 480, and its `width` and `height` are at least those.

## Steps

- [x] Write the tests above in a sparse worktree without implementation sources.
- [x] Run `npm run --workspace app/ui test:run -- tests/layout` and
  `cargo nextest run -p peroun --test window_config`; they fail. Commit `test(P3-T13): …`.
- [x] Add the page rule, change `.app` and `.app main`, add the window's minimum size.
- [x] The two commands pass, and so does the existing `tests/layout-css.test.ts`.
- [x] `cargo xtask check` passes.
- [x] Changelog fragment ("The window no longer scrolls as a page: after a resize, or with a menu
  open near the bottom, the app always fills the window and only its panels scroll. The window
  keeps a minimum size of 720×480.") and `feat(P3-T13): …`.
