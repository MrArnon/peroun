---
id: P3-T18
title: "Verification and 0.5.1"
plan: plan-3b-feedback
status: done
depends_on: [P3-T13, P3-T14, P3-T15, P3-T16, P3-T17]
test_commit: null
feat_commit: 35c6858cc47c066e2f7a8daff0c9778fff3b49bf
---

# P3-T18: Verification and 0.5.1

Runs on `main` after Lanes A to D have merged (plan, merge order). The owner allowed the browser
demo with Playwright for this release (2026-12-25), and said to tag and push without asking.

## Files

- Create: `docs/verification/plan-3b.md`
- Modify: `app/ui/src/demo/**` (new scenes), `app/ui/tests/demo/**` (their keys),
  `app/ui/src/extensions/plugins/plugins.css` (delete the unused `.plg-menu-layer`,
  `.plg-menu-layer .ext-menu-list` and `.plg-menu-hint` rules only),
  `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `docs/tasks/*.md` front matter (the
  orchestrator's usual updates), `CHANGELOG.md`, `changelog.d/**` (fragments removed)
- Version 0.5.1 in the files the 0.5.0 release changed: `app/src-tauri/Cargo.toml`,
  `crates/peroun-{cli,git,index,paths,pty,secrets}/Cargo.toml`, `Cargo.lock`,
  `app/src-tauri/tauri.conf.json`, `app/ui/package.json`, `sidecar/package.json`,
  `package-lock.json`; and the version in `README.md`'s Linux commands (`docs/publishing.md`,
  step 1)
- Screenshots stay outside the repository (for example `/tmp/peroun-3b-shots/`); the verification
  record lists them by scene, size and theme.

## Behaviour

### Demo scenes

New states in `app/ui/src/demo/scenes.ts` (and `manager.ts`, `fakeExt.ts` as needed), all with
synthetic names, each reachable as `app/ui/demo.html?state=<id>`:

| State | Shows |
| --- | --- |
| `available-long` | The Plugins tab with the available list shown: 5,000 plugins from three marketplaces, long names, long and missing descriptions, some installed |
| `available-filter` | The same, with a marketplace chosen and a search typed |
| `available-details` | Details of an available plugin with a long description and both cost lines |
| `actions-menu-last-row` | Installed plugins long enough to scroll, scrolled to the end, with the "…" menu of the last row open (it opens upward) |
| `mcp-actions-menu` | The MCP servers tab with a row's "…" menu open |
| `long-text` | A chat with a question card whose options and descriptions hold a 300-character path and a long URL, a permission card with a long command, a plan card with a wide table and a long code line, and an expanded tool card with a long path |
| `notifications` | Settings → Notifications with a last-problem line and a test result |

`app/ui/tests/demo/manager-scenes.test.tsx` (and the chat scenes' test, if one lists states)
gains a key for each new state, as for the existing ones.

### Browser checks

On the demo build (`npm run --workspace app/ui dev`, then `demo.html?state=…`), with Playwright:

- Every new scene and the existing `chat`, `plugins`, `install-menu`, `marketplaces`,
  `mcp-servers` and `settings` scenes, in light and dark (`colorScheme`), at 1280×800, 900×700 and
  1280×1200.
- In one page per theme, resize 1280×800 → 900×700 → 1280×1200 → 1280×800 and shoot after each
  step.
- At every size and after every resize, assert in the page:
  `document.scrollingElement.scrollHeight <= innerHeight`, `scrollWidth <= innerWidth`, and after
  `window.scrollTo(0, 99999)` that `scrollY` and `scrollX` are 0; the `.app` element's rect equals
  the viewport.
- In `actions-menu-last-row` and `mcp-actions-menu`: the `menu` is wholly inside the viewport.
- In `long-text`: no element inside a `.card` has a right edge past its card's right edge.
- Findings fixed in one wave, then re-shot. If an unpainted band shows only while the native
  window is resized (not reproducible in the browser), it goes to the manual checks, not this wave.

### Manual checks added to P2-T16

A "Fix pass (0.5.1)" list for a person on a real desktop, on macOS, Windows and Linux:

- "Send a test notification" in a release build: the result, and whether the notification
  appeared. On macOS, when it says Sent and nothing appears, the Peroun entry in System Settings →
  Notifications (allowed? banners or alerts?) and Focus.
- A session that needs you in a background tab while Peroun is in front: a notification arrives.
  The same with Peroun in the background.
- Resize the window by dragging, in dark mode, from small to large: no light band, no blank area,
  no page scroll; the window stops at 720×480.
- The "…" menu on the last row of each panel, by mouse and keyboard; VoiceOver (macOS) reads it as
  a menu of items.
- The available list with the real directories: scrolling, search, the marketplace filter,
  details, install.

### Release

- Gates on merged `main`: `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check`.
  Record each result and duration.
- Bundle budget: the initial JavaScript and CSS and the `ExtensionsView` chunk (gzip -9), with the
  change from 0.5.0 (165.1 KiB, 7.7 KiB, 18.1 KiB).
- Product-name sweep, as in P2-T46: `rg -n 'Claude|Opus|Sonnet|Haiku' app/ui/src sidecar/src
  app/src-tauri/src`; every remaining hit is a comment, an identifier, a file or environment
  variable name, or the agent's binary name, never text a person sees.
- `docs/verification/plan-3b.md`, short, in the shape of `plan-3.md`: date, machine, commit range,
  plan link; the gate and bundle tables; the browser checks (scenes, sizes, themes, the page-scroll
  assertions) and the findings fixed; the notification facts in two sentences (from P3-T17) and
  what each system can report; the manual checks added; known limits (at least: macOS cannot tell
  Peroun whether a notification was shown; do-not-disturb modes are not detected anywhere;
  sessions without an open tab get no attention mark and so no notification).
- `cargo xtask changelog 0.5.1`; delete the fragments it lists.
- Bump the version to 0.5.1 in the files above; `cargo xtask tasks`; P3-T13 to P3-T18 done.
- Commits: `docs(P3-T18): Plan 3b verification and manual checks`, then
  `chore(P3-T18): release 0.5.1`.
- Tag and push without asking (owner, 2026-12-25): `git push origin main`, then
  `git tag v0.5.1 && git push origin v0.5.1`. Watch the release workflow until it publishes
  "Peroun 0.5.1"; then the tap and bucket as `docs/publishing.md` says, and the README's download
  links to 0.5.1 in a `docs:` commit, pushed.

## Tests

The demo scene keys above; the rest is the checklist.

## Steps

- [ ] Gates on merged `main`; bundle numbers.
- [ ] Unused `.plg-menu-*` rules deleted; `cargo xtask check` still passes.
- [x] Demo scenes and their keys.
- [x] Browser checks and screenshots at the three sizes, both themes, and after resizing; findings
  fixed in one wave and re-shot.
- [x] Product-name sweep.
- [x] `docs/verification/plan-3b.md`; P2-T16 manual checks.
- [x] Changelog assembled; version 0.5.1; task board updated; the two commits.
- [ ] Push `main`, tag `v0.5.1`, push the tag; release workflow green; tap, bucket and README
  links.
