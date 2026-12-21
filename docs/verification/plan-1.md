# Plan 1 verification

- Date: 2026-12-21
- Machine: macOS 26.7, Apple silicon; Linux checks in Docker (colima, arm64)
- Commit range: the first commit through the end of Plan 1 on `main`

## Quality gate

| Check | Result |
| --- | --- |
| `cargo xtask check` on macOS | pass, all 16 steps (178 s cold, including coverage) |
| `cargo xtask linux` (Debian bookworm container) | pass, all steps |
| `cargo xtask windows-check` (x86_64-pc-windows-gnu) | pass (compile and clippy only) |
| Tests | 121 Rust, 16 UI; coverage above the 80 % floor for every gated crate and the UI |

## Performance

| Measure | Target | Result |
| --- | --- | --- |
| Synthetic 300 MB, 150 files, first sync (release) | < 20 s | pass (whole test 1.7 s) |
| Synthetic re-sync with no changes | < 300 ms | pass |
| Real session history, first sync (1,290 files, 3.3 GB) | — | 17.0 s |
| Real session history, re-sync | — | 29 ms |
| Debug build starts and stays up | 5 runs | 5 of 5 up after 4 s |
| Cold launch to an interactive sidebar | < 1 s | **not measured** (needs UI automation) |

## Real data

Measured with a throwaway program that indexed the real session history into a temporary database
and printed counts only (no session content was read out or stored).

| Check | Result |
| --- | --- |
| Top-level sessions indexed vs session files on disk | 172 = 172 |
| Subagent transcripts nested under parents vs files on disk | 1,118 = 1,118 |
| Malformed lines | 0 |
| Files that could not be read | 0 |
| Search for a known file name | 9 sessions found |

## Fixed during verification

- A unit test assumed `chmod 000` makes a directory unreadable, which is false for root (the Linux
  container runs as root). The test now checks that the directory really is unreadable first.
- Closing a terminal whose process had already exited still sent a hang-up signal to the old
  process id; it is now a no-op.

## Final review fixes

The whole-branch review found no critical issues. Its fixes were applied and re-reviewed:
non-Unicode environment variables no longer crash startup; the index is a cache that is rebuilt
when damaged or from another schema version; the index files are private to the user (`0700`
directory, `0600` files); the app identifier is `dev.simargl.desktop`; parallel tool calls show
their own results; a projects directory that appears after launch is picked up; terminals no
longer inherit agent-session variables; the unused opener plugin is gone. After the fixes:
`cargo xtask check` passes (207 s), `cargo xtask linux` passes (131 s, no root-owned files),
`cargo xtask windows-check` passes, and the built app starts.

## Open, needs a person or a runner

Tracked as P1-T16.

- **Windows and Linux runtime**: compile checks only. Real runs wait for the GitHub CI matrix once
  the repository is published.
- **Resume in a work repository**: open a session from a repository that has hooks, press
  "Open in terminal", and confirm `claude --resume` starts and the repository's hooks run on the
  first prompt.
- **Live updates**: with the app open, send a prompt in a terminal session and confirm the sidebar
  updates within about a second.
- **Release build under the content security policy**: Tauri applies the policy only to the
  bundled assets, so check the release build: transcript Markdown, tool calls and the terminal render.
- **Cold launch time**: measure launch to an interactive sidebar.
