---
id: P6-T13
title: "Verification and 0.9.0"
plan: plan-6-other-providers
status: todo
depends_on: [P6-T03, P6-T04, P6-T05, P6-T06, P6-T07, P6-T08, P6-T09, P6-T10, P6-T11, P6-T12]
test_commit: null
feat_commit: null
---

# P6-T13: Verification and 0.9.0

Runs on `main` after every lane of Plan 6 has merged. The browser demo with the test browser
driver, headless, is used for the visual check, as for 0.8.0. Tag and push without asking, as the
owner said for each release.

## Files

- Create: `docs/verification/plan-6.md`
- Modify: `app/ui/src/demo/**` (new scenes and a mocked core for the agent commands and the new
  events), `app/ui/tests/demo/**` (their keys),
  `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CONTEXT.md`, `docs/architecture.md`,
  `README.md` (features, and the version in the Linux commands), `CHANGELOG.md`, `changelog.d/**`
  (fragments removed), `docs/tasks/*.md` front matter
- Version 0.9.0 in the files the 0.8.0 release changed, plus `crates/peroun-agents/Cargo.toml`
- Screenshots stay outside the repository (for example `/tmp/peroun-6-shots/`).

## Behaviour

### Demo scenes

New states in `app/ui/src/demo/scenes.ts`, synthetic names (`beta-agent`, `alpha/`) served by the
demo's mocked core, each reachable as `demo.html?state=<id>`:

| State | Shows |
| --- | --- |
| `agent-turn` | An ACP session mid-turn: streamed text, a thought, a `Read` and an `Edit` tool card with its diff, the agent's badge in the status strip |
| `agent-plan` | A plan of five entries in three statuses under a turn |
| `agent-permission` | A permission card from an ACP agent with "Allow once", "Allow always" and "Deny" |
| `agent-sign-in` | The sign-in card with two methods |
| `agent-options` | The composer with the agent's modes open, and the options menu open with a select and a boolean |
| `new-session-agent` | The new session dialog with an agent chosen and the connection disabled |
| `agent-sessions` | The sidebar with listed rows and their badges, and the resume panel |
| `agent-settings` | Settings → Agents with one row found, one not found with its hint, a custom agent and a "Check" result |

### Browser checks

On the demo build with the test browser driver, headless: every new scene plus `chat`, `live`,
`settings` and `editor`, in light and dark, at 1280×800, 900×700 and 1280×1200; the page-scroll
assertions of P3-T18 at each size; in `agent-options`, `agent-settings` and `new-session-agent`
no element sticks out of its box; the network log of a fresh load shows none of `AgentSettings`,
`AgentPlan`, `SignInCard`, `AgentOptions`, `ListedSession` (or `agentsShared`); with each new
scene open the log shows no request outside the app's origin. Findings are fixed in one wave and
shot again.

### Manual checks added to P2-T16

An "Other agents (0.9.0)" list, on macOS, Windows and Linux: each installed table program's
consent dialog, a session with a prompt, a tool call with a diff, a permission answered each way,
interrupt, a mode and a model change, closing the tab (no process left: the system's process
list); an agent that asks to sign in, through "Sign in" and through a terminal; "Read sessions"
and resuming a listed session; a custom agent added with an argument holding a space; a `.cmd`
agent on Windows; quitting with two agents running (no process left); P6-S1's E8 rows.

### Release

- Gates on merged `main`: `cargo xtask check`, `cargo xtask linux` and `cargo xtask
  windows-check`, each with its result and duration; the hosted Windows runner's result for the
  Windows-only sidecar tests.
- Bundle table: initial JS and CSS, and every new chunk (gzip -9), with the change from 0.8.0;
  initial JS within 1,536 B over 0.8.0 (after any P6-T02 move); the gate reports no lazy chunk
  without a budget.
- Binary table: the release app binary on macOS arm64 against 0.8.0, with the share of
  `peroun-agents`; the installer sizes on the three systems from the release workflow.
- Agents table: per row, the pinned version, the install command, the licence, what P6-S1's E1
  recorded (protocol version, loads, lists, resumes, sign-in), or the rule's stop and its reason.
- Product-name sweep, as in P3-T18; agent programs only as commands in code style.
- `docs/verification/plan-6.md`, in the shape of `plan-5.md`: date, machine, commit range, plan
  link; features, tasks, probe facts, gates, bundle, binary, agents, browser checks and findings;
  the manual checks added; known limits (at least: only titles of listed sessions are searched;
  listings refresh only on the owner's action and after a session closes; opening a listed session
  starts the agent; no file system, terminal or elicitation for agents; no rewind, fork, tasks,
  plugins or MCP status for them; their MCP servers are their own; one process per session and at
  most 16; a child an agent starts in a new process group of its own may outlive a stop on Unix;
  a `.cmd` agent whose path or arguments hold shell syntax is refused on Windows; models through
  the unstable method follow its changes by hand; Plan 6b's list).
- `CONTEXT.md` gains Agent program, Agent table, Custom agent, Consent (agents), Launch, Listed
  session and Session source; `docs/architecture.md` the protocol backend, the agent table and
  the consent; `README.md`'s features other agents.
- `cargo xtask changelog 0.9.0`; delete the fragments it lists; version 0.9.0; `cargo xtask
  tasks`; P6-S1, P6-T02 to P6-T13 and the umbrella P6-T01 done (a table row the rule stopped noted
  in P6-T14).
- Commits: `docs(P6-T13): Plan 6 verification and manual checks`, then `chore(P6-T13): release
  0.9.0`.
- Push `main`, then `git tag v0.9.0 && git push origin v0.9.0`; watch the release workflow until
  it publishes "Peroun 0.9.0"; then the tap and bucket as `docs/publishing.md` says, and the
  README's download links in a `docs:` commit, pushed.

## Tests

The demo scene keys above; the rest is the checklist.

## Steps

- [ ] Gates on merged `main`; bundle, binary and agents tables.
- [ ] Demo scenes and keys; browser checks; one wave of fixes; shots again.
- [ ] Verification document, P2-T16 list, `CONTEXT.md`, architecture, README.
- [ ] Changelog and version; task statuses; the two commits.
- [ ] Push, tag, release workflow, tap, bucket, README links.
