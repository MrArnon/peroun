# Plan 2c verification (usability pass)

- Date: 2026-12-23
- Machine: macOS 26.7, Apple silicon; Linux checks in Docker (colima, arm64); Windows compile and
  clippy through the x86_64-pc-windows-gnu target in Docker
- Commit range: the 0.3.0 release commit (`5a5f62f`) through the 0.4.0 release commit on `main`
- Spec: [2026-12-23-usability-pass.md](../specs/2026-12-23-usability-pass.md); plan:
  [plan-2c-usability.md](../plans/plan-2c-usability.md)

## Quality gate

| Check | Result |
| --- | --- |
| `cargo xtask check` on macOS | pass, all steps (208 s, including coverage and the bundle budget) |
| `cargo xtask linux` (Debian bookworm container) | pass, all steps (255 s; 376 Rust tests passed, the UI and sidecar suites as on macOS) |
| `cargo xtask windows-check` (x86_64-pc-windows-gnu) | pass (compile and clippy only; no Rust changed since its previous full run) |
| Rust tests (nextest) | 379 passed, 22 skipped (the ignored end-to-end probes and slow tests) |
| UI tests (Vitest) | 310 passed (75 files) |
| Sidecar tests (Vitest) | 154 passed (21 files) |

Bundle budget (production build of `index.html`, gzip -9):

| Chunk | Size | Budget |
| --- | --- | --- |
| Initial JavaScript | 167.0 KiB | 170 KiB |
| CSS | 7.3 KiB | 20 KiB |
| Terminal (xterm) | lazy, about 80 KiB | not counted |
| Other lazy chunks | about 1.5 KiB (two plugin chunks and the terminal fit addon) | not counted |

The dev-only `demo.html` and its fakes are not part of the production build.

Debug bundle: `cargo tauri build --debug --bundles app` builds `target/debug/bundle/macos/Peroun.app`
with the bundle identifier `dev.peroun.desktop`. The default `--bundles all` also tries a disk
image, whose Finder script timed out on this machine; the `.app` is what the manual checks use.

## End-to-end checks against a fake gateway

These run the real sidecar and the installed `claude` under a gateway connection profile whose
address is a local fake gateway. The fake answers every request with 401, so no model ever runs,
and it records only the request line, the beta headers and a few body fields (never the prompt or
any key). Command:

```sh
cargo nextest run -p peroun --run-ignored only --test e2e_agent --no-capture \
  -E 'test(/^gateway_/) | test(=no_model_request_before_first_prompt)'
```

12 of 12 passed (93 s). The results that matter for this plan:

| Check | Result |
| --- | --- |
| No model request before the first prompt | pass: the command list and the model list both arrive at open, and no request reaches the gateway in the next 3 s; the prompt then does |
| The profile's default model applies on its own | pass: with a default of haiku and no change, the first request asks for haiku |
| A model picked in the session outranks the profile default | pass: default haiku, sonnet picked before the first prompt, the first request asks for sonnet |
| Effort survives a model change | pass: effort low, then a change to sonnet; the request carries sonnet with effort low, and the picker shows low |
| Model and effort set before the first prompt | pass: both calls are accepted, in the order a restart uses, and the first request carries both |
| Profile isolation (the seven earlier gateway checks) | pass: only the profile's key is sent, no settings reach a command line, no other provider host is reached |

Auto start and the fallback to the user's own mode when Auto is unavailable are covered by the UI
and sidecar tests (`modes/chat-modes`, `modes/mode-recovery`, `modes/restart-mode`), not by an
end-to-end run: a run that reports Auto unavailable needs an account or policy that turns it off.

## Visual review

Twelve demo screens (`app/ui/demo.html?state=…`: empty, chat, attention, settings, new-session,
profile-error, and the new mode-menu, model-menu, effort-menu, first-prompt, groups and live) were
captured in light and dark at 1280×800 and 900×700 and checked against the spec. Findings, fixed in
one wave:

- At 900×700 the composer's controls ran past the pane: the effort pill was cut off and "Manual
  (from your settings)" broke over three lines. The controls now wrap to a second row and each
  pill stays on one line.
- At 900×700 the model menu was squeezed to the width of its pill, so each description took three
  lines, and it opened past the pane's right edge. Menus now size to their content, up to the
  pane's width, and move sideways to stay inside the pane.
- The effort pill showed raw level ids ("xhigh") and a lower-case "default", and did not say it
  was effort. Levels now read Low, Medium, High, Extra high and Max, an unset level reads Default,
  and the pill reads, for example, "High effort".
- In Live, a long repository name pushed the remove button past the sidebar's edge. The title now
  truncates first and the button stays in place at any width.
- In Settings, the "Hidden repositories" heading was larger than the section headings around it.
  It now uses the small heading size.

The affected screens were captured again in both themes and sizes and checked, with the element
positions measured in the page.

## Tasks

| Id | Task | Status |
| --- | --- | --- |
| P2-T27 | Folders in New session | done |
| P2-T28 | Modes | done |
| P2-T29 | Models | done |
| P2-T30 | Slash commands from the start | done |
| P2-T37 | A git repository for every working folder | done |
| P2-T31 | Sidebar groups | done |
| P2-T32 | Live sessions | done |
| P2-T33 | File links | done |
| P2-T36 | Diff colours | done |
| P2-T34 | Identity | done |
| P2-T35 | Verification and 0.4.0 | done with this document |

Every feature task followed the blind-test protocol. A whole-plan review followed; its fix wave in
P2-T35 settled a restart before the first prompt that could widen the mode, a mode suggestion that
could be saved into the user's own Claude settings, the model picker and mode pill appearing only
after the first prompt, a removal from Live that took away an open tab's Restart, a restart that
lost the chosen model and effort, the macOS developer-tools prompt on start, and the missing
changelog fragments and decision records ([ADR 0010](../adr/0010-file-link-security.md),
[ADR 0011](../adr/0011-git-init-guard.md)).

## Manual checks

Added to [P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md), for a person on a real
desktop, mostly in the debug bundle: notifications and the dock badge attributed to Peroun; the app
icon in the Dock; the real "Choose folder…" dialog; the git-init notice in a new folder; file links
opening the right app or revealing; the macOS "Open with" reveal; and choosing a model and effort
before the first prompt.

## Known limits

- Run unbundled (`npm run dev`), macOS attributes notifications to the terminal; use the debug
  bundle to see them as Peroun.
- After a reload, a mode that came from the user's settings shows without "(from your settings)".
- Why Auto is unavailable shows in the pill's tooltip and to screen readers, not as visible text.
  An older CLI that reports no mode can show an empty "Auto is unavailable" notice.
- A model that is current but not in the offered list cannot be chosen again from the picker.
  With a profile default given as an alias, the picker shows that alias until the first reply.
- If the agent fails to list its models, the model picker is simply absent; if it never answers
  for commands, slash suggestions show only the built-in names.
- Two repositories with the same folder name share a sidebar group, and a repository whose name
  has spaces gives its group an unreliable accessible name.
- The 60-minute Live removal clock restarts when the app restarts, and a clock step backwards can
  leave a closed session in Live until the list next changes.
- A file link whose open or reveal fails does nothing visible. Notebook paths are not linked yet.
  On volumes without extended attributes, documents are revealed instead of opened.
- On Linux, opening a file trusts the desktop's content sniffing; executable content still needs
  the executable bit, which Peroun checks.
- In the light theme, the word-level marks inside a changed diff line are faint; the line tints,
  gutter bars and +/− signs still carry the change.
- The brand mark blurs slightly at 16 px.
