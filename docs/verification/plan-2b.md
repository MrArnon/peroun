# Plan 2b verification (design pass)

- Date: 2026-12-23
- Machine: macOS 26.7, Apple silicon; Linux checks in Docker (colima, arm64); Windows compile and
  clippy through the x86_64-pc-windows-gnu target in Docker
- Commit range: the end of Plan 2 (`891f2ae`) through the 0.3.0 release commit on `main`
- Spec: [2026-12-22-design-pass.md](../specs/2026-12-22-design-pass.md); plan:
  [plan-2b-design-pass.md](../plans/plan-2b-design-pass.md)

## Quality gate

| Check | Result |
| --- | --- |
| `cargo xtask check` on macOS | pass, all steps (241 s, including coverage and the bundle budget) |
| `cargo xtask linux` (Debian bookworm container) | pass, all steps (147 s) |
| `cargo xtask windows-check` (x86_64-pc-windows-gnu) | pass (compile and clippy only) |
| Rust tests (nextest) | 309 passed, 16 skipped (the ignored end-to-end probe and slow tests) |
| UI tests (Vitest) | 198 passed |
| Sidecar tests (Vitest) | 105 passed |

Bundle budget (production build of `index.html`, gzip):

| Chunk | Size | Budget |
| --- | --- | --- |
| Initial JavaScript | 160.8 KB | 170 KB |
| CSS | 6.5 KB | 20 KB |
| Terminal (xterm) | lazy, about 83 KB | not counted |
| Notifications plugin | lazy, about 1 KB | not counted |

The dev-only `demo.html` and its fakes are not part of the production build.

Line coverage, against the 80 % floor:

| Package | Lines |
| --- | --- |
| crates/peroun-git | 93.3 % |
| crates/peroun-index | 95.8 % |
| crates/peroun-paths | 97.5 % |
| crates/peroun-pty | 94.6 % |
| crates/peroun-secrets | 91.7 % |
| app/src-tauri (without `ipc.rs` and `lib.rs`) | 86.0 % |
| app/ui | 88.5 % |
| sidecar | 95.1 % |

## Visual review

The demo screens (`app/ui/demo.html?state=…`: empty, chat, attention, settings, new-session,
profile-error) were captured in light and dark at 1280×800 and 900×700 and checked against the
spec. Findings fixed in one wave: attention markers hid tab titles in narrow windows (tabs now show
the icon, the label stays the tab's description and tooltip); the chat header squeezed the session
title in narrow panes (the path, the profile and then the header mode select give way first); an
empty Live section showed a bare heading; a single pane showed the focus accent line; a disabled
Start gave no reason; the close-session confirmation used the primary style instead of danger.

## Tasks

| Id | Task | Status |
| --- | --- | --- |
| P2-T19 | Foundations and the bundle budget | done |
| P2-T20 | Shell: activity bar, sidebar, settings, status bar | done |
| P2-T21 | Panes, tabs and empty states | done |
| P2-T22 | Chat look | done |
| P2-T23 | Composer and keyboard | done |
| P2-T25 | Attention signals (added at the user's request during the plan) | done |
| P2-T24 | Dialogs, demo screens and verification | done with this document |

Every task followed the blind-test protocol: tests written without seeing the code, confirmed
failing, implemented, then reviewed, with fix rounds where the review asked for changes. The
keyboard, menu and attention tasks were reviewed on the most capable model. A whole-branch review
and one fix wave followed; its scoped re-review found every item addressed.

## Known issues and open items

- **Manual checks on a real desktop**, added to [P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md):
  on Windows and Linux, Ctrl+1–4 leave a terminal and Ctrl+C still reaches it (the Windows Edit
  menu was removed for this); menu labels show their shortcuts and Alt mnemonics open menus; the
  OS notification permission prompt, notifications and the dock or taskbar badge in a bundled app;
  window focus tracking for the attention marks on each system; forced colours; a screen reader
  announcing "N need you".
- **Off mac, a focused terminal does not receive Ctrl+3 and Ctrl+4**, which now always focus a
  pane.
- **Two permission-mode controls**: the chat header's select stays beside the composer's mode pill,
  because older tests pin it; it hides first in narrow panes.
- **A fresh start shows a closable "Start" tab** instead of the centred "No sessions open" block;
  removing it means changing the setup of two older tests.
- **Notifications capability**: `notification:default` is broader than the three commands the app
  uses; narrowing it needs the capability test changed.
- Deferred minor findings (cohesion of `Workspace.tsx` and `store.ts`, the remaining legacy colour
  tokens, history times that go stale until the next render, and others) are carried into the next
  plans.
