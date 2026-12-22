# Plan 2 verification

- Date: 2026-12-22
- Machine: macOS 26.7, Apple silicon; Linux checks in Docker (colima, arm64)
- Commit range: the end of Plan 1 (`2befbbc`) through the end of Plan 2 on `main`
- Agent: the installed Claude Code CLI 2.1.355, driven through the Agent SDK 0.3.353

## Quality gate

| Check | Result |
| --- | --- |
| `cargo xtask check` on macOS | pass, all steps (210 s, including coverage) |
| `cargo xtask linux` (Debian bookworm container) | pass, all steps (118 s) |
| `cargo xtask windows-check` (x86_64-pc-windows-gnu) | pass (compile and clippy only) |
| Rust tests (nextest) | 298 passed, 16 skipped (the ignored end-to-end probe and slow tests) |
| UI tests (Vitest) | 99 passed |
| Sidecar tests (Vitest) | 98 passed |

Line coverage, against the 80 % floor:

| Package | Lines |
| --- | --- |
| crates/peroun-git | 93.3 % |
| crates/peroun-index | 95.7 % |
| crates/peroun-paths | 97.5 % |
| crates/peroun-pty | 94.6 % |
| crates/peroun-secrets | 91.7 % |
| app/src-tauri (without `ipc.rs` and `lib.rs`) | 89.6 % |
| app/ui | 87.1 % |
| sidecar | 95.1 % |

## End-to-end probe

`app/src-tauri/tests/e2e_agent.rs`, run with
`cargo nextest run -p peroun --run-ignored only --test e2e_agent` against the real agent (model
haiku, scratch folders in the temp directory). All 15 checks pass; the full table and findings are
in [s3-e2e-agent.md](../spikes/s3-e2e-agent.md). Covered: start and `ready`, streaming, a permission
card allowed once, a question answered, a plan approved, interrupt within 3 s, a project hook
blocking a prompt, close, resume, history after reattach, and the connection-profile isolation
checks (only the profile's key reaches a gateway; custom headers, a custom headers helper, a
provider switch and an identity token from the user's own settings or environment never do;
profile settings stay off the agent's command line; no Anthropic host is contacted under a gateway
profile).

The user's own prompt health gate did not block the probe. The probe created SDK sessions in the
agent's projects directory; their ids are listed in the probe document for deletion.

## Tasks

| Id | Task | Status |
| --- | --- | --- |
| P2-T01 | Production license exception for the Agent SDK | done |
| P2-T02 | Login-shell PATH and Node lookup | done |
| P2-T03 | Index schema 2: agent field and project directory | done |
| P2-T04 | Startup robustness and single instance | done |
| P2-T05 | Terminal reliability | done |
| P2-T06 | Sidecar protocol and backend interface | done |
| P2-T07 | Claude backend | done |
| P2-T08 | Sidecar host in the app | done |
| P2-T09 | Chat view | done |
| P2-T10 | Interaction cards | done |
| P2-T11 | Sessions in the workspace | done |
| P2-T12 | Worktrees | done |
| P2-T13 | Connection profiles | done |
| P2-T17 | Light and dark themes | done |
| P2-S1 | End-to-end probe | done |
| P2-T14 | Verification | done with this document |
| P2-T15 | Bound agent history memory | todo |
| P2-T16 | Manual checks on a real desktop | todo |

Every implementation task followed the blind-test protocol: tests written without seeing the code,
confirmed failing, implemented, then reviewed; security-sensitive tasks (the Claude backend, the
sidecar host, connection profiles) were reviewed on the most capable model. A whole-branch review
and one fix wave followed.

## Known issues and open items

- **History memory (P2-T15).** The host and the UI keep each session's event history for the life
  of the app (2,000 events per session, no byte budget). Very long runs with many sessions grow
  memory until P2-T15 lands.
- **Manual checks (P2-T16).** Side-by-side sessions, cards answered from the UI, the user's own
  prompt hook, interrupt, reload and relaunch, the release build's content security policy, and
  the first real keychain read by the key helper (macOS may ask for access).
- **Windows.** The sidecar's child processes are stopped with `taskkill /T`; a Job Object, so that
  they also stop when the sidecar crashes, is required before a Windows release.
- **Packaging (Plan 7).** The SDK's per-platform packages carry their own agent binaries; the app
  uses the installed agent, so the bundle must leave them out (ADR 0008).
- **A theme chosen against the system theme** can show the system colours for a moment before the
  app script runs; an inline script would remove it but the content security policy forbids one.
- Other deferred minor findings are listed in the task review notes and carried into the next
  plans.
