# Plan 3b verification (0.5.1 fix pass)

- Date: 2026-12-25
- Machine: macOS 26.7.3, Apple silicon; demo build in Playwright Chromium for the layout check;
  Linux checks in Docker; Windows compile and clippy through the x86_64-pc-windows-gnu target in
  Docker
- Commit range: the 0.5.0 release commit (`e1f46f52ac2c2fe30702b6cea8fa5855afd52462`) through
  the 0.5.1 release commit on `main`
- Plan: [plan-3b-feedback.md](../plans/plan-3b-feedback.md); tasks P3-T13 to P3-T18
- The maintainer allowed the browser demo with Playwright for this release. Screenshots stay
  outside the repository; they are listed below by scene, theme and size.

## Owner complaints

The maintainer's feedback on 0.5.0, each with the task that answers it and the evidence.

| Complaint | Task | Evidence |
| --- | --- | --- |
| The Plugins and MCP views scroll down past the app into empty space | P3-T13 | `viewport-css.test.ts` (4), `window_config.rs` (1); page scroll 0 in 84/84 states; `final-resize-plugins-dark-1280x1200.png` |
| No repaint when the window size changes | P3-T13 | The app fills the viewport in 84/84 states, including the resize runs; drag-resizing the native window is a manual check |
| Available plugins are not comfortable to use | P3-T14 | `available-list.test.tsx`, `available-details.test.tsx`, `available-css.test.ts` (14); `final-available-available-long-light-1280x800.png`, `final-available-available-filter-dark-900x700.png` |
| The buttons in the "…" menus differ in style and look poor | P3-T15, P3-T18 | `actions-menu`, `panels`, `menu-source`, `menu-scroll`, `menu-box`, `layer-fixes` tests; `fix-pass-css.test.ts` (7); every menu stacked and inside the viewport in 18/18 menu states; `final-menu-actions-menu-last-row-dark-900x700.png`, `final-menu-mcp-actions-menu-light-1280x800.png`, `final-menu-mcp-actions-menu-dark-1280x800.png` |
| Text runs outside its box | P3-T16 | `card-text-css.test.ts` (7); no element past its card's right edge in the `long-text` scene at every size and scroll position; `final-text-long-text-light-900x700.png`, `final-text-long-text-dark-1280x800.png` |
| No notification when a session needs you | P3-T17 | `notify.rs` and `capabilities.rs` (12 Rust tests); `attention-ui`, `notify`, `no-plugin-api`, `settings`, `visibility`, `test-button` tests; `final-notify-notifications-dark-1280x800.png`; the real systems are a maintainer check |

## Tasks

| Task | Commits | Evidence |
| --- | --- | --- |
| P3-T13 The page never scrolls | test `5157cfdca004cef1873907db992113b72743408b`, feat `e3ed7cfc170d610f5009a5ed07885ef9132ca26d` | Blind tests red, then green; review approved with no change |
| P3-T14 An available plugins list for thousands of rows | test `0d1dd96c2d9a92decaf64774af8d4bcb2108623c`, feat `dc6058c82cc69083acbaaf365b45e81aab536533` | 14 blind tests red, then green; the lazy manager chunk 19.1 KiB of 30; review approved |
| P3-T15 The actions menu | test `b62995b01ec23e53f052f7a8a73316d251220b3d`, feat `c42884bb9ebd5db5e4861acf5cf283f49528f79a`, fixes to `502fcb41f76c7fb7550410a4c7048c0c071ce4f5` | One review round (menu items 24 px wider than the layer), fixed with tests; approved |
| P3-T16 Long text wraps inside chat cards | test `5cc72ba589b54c22dc21ce58656e9995fb33e123`, feat `e3c8903e9dc3795548707d06f3a33fcd5a4c50ec` | 7 blind tests red, then green; review approved |
| P3-T17 Notifications that arrive | test `b55b32c094d78190acaa811a46a9fdd56a3bd4d9`, feat `f4ea90c977d9ccb62783ece2b9dfe5da67474417`, fix `c079187c958c5855426c505e2d2ebd074ea14679`, test harness `9e04f558bd7902ccde3d7ead2725e1aacfab8538` | Two review rounds; two frozen tests had harness faults, fixed without changing an assertion; the Linux module compiled by `cargo xtask linux` |
| P3-T18 Verification and 0.5.1 | `35c6858cc47c066e2f7a8daff0c9778fff3b49bf` to the release commit | Demo scenes with their keys in `manager-scenes.test.tsx`; the layout check below; six layout fixes, each with a test in `fix-pass-css.test.ts` |

## Gates

Run by the controller on the release candidate, after this record.

| Check | Result |
| --- | --- |
| `cargo xtask check` on macOS | Pass at `2b630f571ae433d9ce387d31f2b3696f0607524f` (739 Rust, 620 UI, 237 sidecar tests) |
| `cargo xtask linux` (Debian bookworm container) | Pass (736 Rust tests) |
| `cargo xtask windows-check` (x86_64-pc-windows-gnu) | Pass |
| CI (GitHub Actions) on macOS, Windows and Linux | Pass at the same commit (run 51782861760) |
| Release workflow publishes "Peroun 0.5.1" | Recorded after the tag; see the release page |
| Bundle: initial JavaScript, 170 KiB (0.5.0: 165.1 KiB) | 165.3 KiB |
| Bundle: initial CSS, 20 KiB (0.5.0: 7.7 KiB) | 7.8 KiB |
| Bundle: manager view, 30 KiB (0.5.0: 18.1 KiB) | 19.1 KiB, plus 2.4 KiB CSS |
| Product-name sweep of `app/ui/src`, `sidecar/src` and `app/src-tauri/src` | Pass: 6 hits, all identifiers or an environment variable name, none added since 0.5.0 |
| `cargo xtask check --fast`, UI tests (Vitest) and `tsc --noEmit` | Pass at `73df0b2d8213f201e44c305c5c1992812a4ef49f`; UI 620 passed in 151 files |

## Layout check in the browser

On the demo build (`npm run --workspace app/ui dev`, then `demo.html?state=<scene>`), in
Playwright Chromium with `?theme=` and the matching emulated `colorScheme`. Each state was
measured by one function in the page, not judged from pictures alone.

- Scenes: the new `available-long`, `available-filter`, `available-details`,
  `actions-menu-last-row`, `mcp-actions-menu`, `long-text` and `notifications`, and the existing
  `chat`, `plugins`, `install-menu`, `marketplaces`, `mcp-servers` and `settings`.
- Each scene in light and dark at 1280×800, 900×700 and 1280×1200 (78 states), and one resize run
  per theme on `plugins`: 1280×800 → 900×700 → 1280×1200 → 1280×800, measured after each step
  (6 states). 84 states in all.
- Per state: `document.scrollingElement.scrollHeight <= innerHeight` and
  `scrollWidth <= innerWidth`, and after `window.scrollTo(0, 99999)` both `scrollY` and `scrollX`
  are 0; the `.app` element's rect equals the viewport within 1 px; no element in a card, panel,
  menu or row spills with visible overflow or passes its card's or panel's right edge (scroll
  containers excepted); an open menu has its items stacked, lies wholly inside the viewport and is
  not clipped by an ancestor.
- `long-text` holds a virtualised list, so its cards were also measured with the list scrolled to
  0, 50 % and 100 %: the tool, question, plan and permission cards are each 728 px wide with
  nothing past their right edge; the plan's code line and wide table scroll in their own boxes;
  the permission command wraps.

Result: 84 of 84 states pass, at `c4aaf7fc376cba3d332d73c29996f3296a012909`. The first run passed
the same layout checks; its defects were in the controls, found by measuring each control's
computed size and by eye:

| Finding | Fix |
| --- | --- |
| A long name wrapped the switch and "…" of installed plugin and marketplace rows onto a second line | `c00d0d5f21822614b4ac51d4c1cf09e7b377cb2e` |
| Portalled "…" menus took the 14 px page text, the install menu 13 px | `655007303e5ebeb28e2f16e58e12e38cc84a83f2` |
| The "Sign in" button in a server row took the row's 12 px text | `730e95e9b4e4f4e3d94afedc3a5f3f4e865ccb65` |
| Plugin buttons had 8 px side padding, the other panel buttons 12 px | `dbc8bc84cc2d193e87db53025cbcd70eb8cb485a` |
| In the narrow sidebar a server's address wrapped one or two characters per line | `c4aaf7fc376cba3d332d73c29996f3296a012909` |
| The name of an available plugin could be squeezed to nothing by a long marketplace | `60e5675461a69dd9ede6d4d827ce1dcc9b197930` |

After the check, `292a6eddeb0e9d30587f44ab474c2af8547856e5` lets a long version shrink in an
installed row too (the core allows 64 characters; the demo's versions are short, so no state
changes). The demo also gained `e66fa25a95cfe381179bc5a5aeafbcd9c58709ba`, which opens the tool
card once the list has settled.

Screenshots, in `/tmp/peroun-briefs/p3b-shots/` (outside the repository): the first run as
`<scene>-<theme>-<width>x<height>.png`, its resize steps as
`resize-<scene>-<theme>-<step>-<size>.png`, and the shots after the fixes as `after-…` and
`final-…`; the nine `final-` shots are listed in [Owner complaints](#owner-complaints).

## Notifications

Peroun now sends through its own core command, which checks first whether the system will take
the notification and answers Sent, Blocked or Failed with a reason, and Settings shows the last
problem and has a "Send a test notification" button. A session notifies when it needs you,
finishes or fails while its tab is not in front, also when Peroun itself is in front.

| System | What Peroun can tell |
| --- | --- |
| Windows | Whether notifications are on for Peroun (Blocked when turned off for the app, the user, by group policy or manifest); otherwise Sent, or the error |
| Linux and the BSDs | Whether a notification service runs (Failed, no service, when none); otherwise Sent, or the error |
| macOS | Nothing before sending: Sent means the system accepted it, not that it was shown |

## Manual checks added

A "Fix pass (0.5.1)" list in
[P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md), for macOS, Windows and Linux: the
test notification in a release build; a session needing you in a background tab, with Peroun in
front and behind; drag-resizing the window in dark mode down to 720×480; the "…" menu on each
panel's last row by mouse, keyboard and VoiceOver; the available list against the real plugin
directories.

## Known limits

- macOS cannot tell Peroun whether a notification was shown. When the test says Sent and nothing
  appears, Settings asks the user to allow Peroun in the system's notification settings and to
  check do-not-disturb. Asking the system further needs a newer notification interface that
  Rust reaches only through `unsafe` code, which the project does not allow.
- Do-not-disturb and focus modes are not detected on any system; a notification they hold back
  still reads as Sent.
- Live sessions without an open chat tab get no attention mark, so they never notify: the store
  sets a mark only for a session that has a tab (`setAttention` in `workspace/store.ts`).
- An unpainted band while the native window is being dragged to a new size cannot be reproduced
  in a browser; it is a manual check.
- The "…" menu of the last row opens downward when there is room below it, covering what follows
  (at 900×700 the Available heading); it opens upward only when there is no room. It stays inside
  the window either way.
- In a server row a long name hides the address completely before the name itself is cut; the
  full address stays in the row's text for screen readers and in its details.
- The available list scrolls with its whole panel, not in a box of its own.

## Follow-ups

Minor review findings left open, one line each:

- Lane merge commits carry DCO but no Co-Authored-By line (P3-T13 review, Minor 1).
- The available list's production scroll-parent path is untested, since jsdom has no
  ResizeObserver; stub it and drop the window fallback (P3-T14 review, Minor 1).
- Every visible available row's ref is detached and attached again on each render; use one
  stable callback (P3-T14 review, Minor 2).
- Back to a row far down the available list is unchecked in a real web view; pass
  `initialTopMostItemIndex` or retry from `rangeChanged` (P3-T14 review, Minor 3).
- `.markdown table { display: block }` can drop table semantics in WebKit screen readers; wrap
  tables in a scroll box instead (P3-T16 review, Minor 1).
- Sideways-scrolling code blocks and tables cannot be reached by keyboard in WebKit; make them
  focusable named regions (P3-T16 review, Minor 2).

## Open: maintainer

None of these has been done; each needs a person at a real desktop. Steps are in the "Fix pass
(0.5.1)" list of [P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md).

1. "Send a test notification" in a release build on macOS, Windows and Linux: the result shown,
   and whether the notification appeared. On macOS, when it says Sent and nothing appears, the
   Peroun entry in System Settings → Notifications and Focus.
2. Drag-resize the native window in dark mode from small to large on each system: no light band,
   no blank area, no page scroll; it stops at 720×480.
