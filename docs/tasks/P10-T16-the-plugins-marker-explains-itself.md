---
id: P10-T16
title: "The plugins marker explains itself"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T02]
test_commit: af474f209dcd8f14acb22ed2d4f0d61d63b93d90
feat_commit: 1c64d5c47635f32ad11b54c38ebd345232d3df31
---

# P10-T16: The plugins marker explains itself

Lane J. Spec: Goal 2, Research R2, Section 2, Decisions 21 and 22; P10-S1 E4's rulings and
`fixtures/release-1-1/mcp-frames.json`. The owner's bug: a red dot on the Plugins icon that
nothing in the panel explains, and that stayed after a reconnect.

## What the code does today

The marker counts server names that failed or need sign-in, from each `ready` frame's snapshot and
from the MCP panel's own asks while that panel is shown; a reconnect asks again only its own
session; the view opens on its Plugins tab; the MCP tab lists configured servers only, badged from
the panel's own copy of the rows; the tooltip names no server.

## Files

- Modify: `app/ui/src/workspace/{mcpWatch,mcpProblems}.ts`, `app/ui/src/workspace/ActivityBar.tsx`,
  `app/ui/src/extensions/ExtensionsView.tsx`, `app/ui/src/extensions/mcp/**`
- Create: `app/ui/src/workspace/mcpRecheck.ts` (lazy, 2 KiB),
  `app/ui/src/extensions/mcp/ProblemRows.tsx`
- Tests: new `app/ui/tests/p10-mcp/**`
- Changelog: `changelog.d/plugins-marker.fixed.md`

## Behaviour

- **The store** (`mcpWatch.ts`, P10-T02's move) keeps per session its rows, the time of the
  answer they came from and the session's folder; `setFromReady(key, cwd, rows)` does not overwrite
  rows
  from a later status answer; `setFromStatus(key, rows)`; `problems()` answers each problem
  server with its status, sessions and error; `subscribe`. The panel reads and writes this store;
  `useLive` keeps no copy of its own.
- **Asking again** (`mcpRecheck.ts`, loaded with the first problem): for every open session with a
  problem row, `agentMcpStatus(key)` `MCP_READY_RECHECK_MS` after its `ready` frame, after any
  reconnect or toggle in any view (the panel calls `recheckAll()`), when the window gains focus, and
  every `MCP_RECHECK_MS` while a problem remains; at most `MCP_RECHECK_SESSIONS` sessions an ask,
  the
  ones asked longest ago first; it stops once no problem remains. A closed session's rows go, and so
  do those of a session whose ask fails as unknown or whose key `agentList()` no longer holds
  (spec, Amendments from the design review, A35).
- **The marker** (`ActivityBar.tsx`): its accessible name and tooltip are "Plugins and MCP:
  `<name>` failed in 1 session" or "… needs sign-in in 2 sessions", up to `MCP_NAMES_SHOWN` names,
  then "and N more"; it clears in the update that leaves no problem.
- **Opening the view by the marker** selects the MCP tab (the marker's click sets a one-time
  request in the store that `ExtensionsView` reads when it becomes shown); opened any other way,
  the view keeps the tab the owner last picked. The MCP tab's name carries the count ("MCP, 1
  problem") (A36).
- **Problem rows** (`ProblemRows.tsx`) above the MCP list while a problem remains: "Problems in open
  sessions", each server with its status word (and shape, not colour alone), the session's folder,
  its error line, and "Reconnect" for that session; a server with no configured row in the folder
  shown says "Added by a plugin or the agent". The configured rows' badges read the store.
- Budgets: the first chunk grows by at most 100 B (the store's extra fields); `mcpRecheck` within
  2 KiB; `ExtensionsView` within 30 KiB.

## Interfaces

```ts
// workspace/mcpWatch.ts (moved by P10-T02, grown here)
export type ProblemServer = { name: string; status: "failed" | "needs-auth";
  sessions: { key: string; cwd: string; error: string | null }[] };
export function setFromReady(key: string, cwd: string, rows: LiveMcp[]): void;
export function setFromStatus(key: string, cwd: string, rows: LiveMcp[]): void;
export function dropSession(key: string): void;
export function problems(): ProblemServer[];
export function subscribe(cb: () => void): () => void;
// workspace/mcpRecheck.ts
export function startRecheck(now?: () => number): { recheckAll(): void; stop(): void };
export const MCP_RECHECK_MS = 30_000, MCP_READY_RECHECK_MS = 3_000;        // releaseLimits.ts
export const MCP_RECHECK_SESSIONS = 8, MCP_NAMES_SHOWN = 3;
```

## Tests

UI, `app/ui/tests/p10-mcp/`, fake timers and a mocked `agentMcpStatus`:
`a_reconnect_asks_every_problem_session`, `ready_frames_are_asked_again_after_three_seconds`
(2,999 and 3,000 ms), `problems_are_asked_every_thirty_seconds_and_stop`,
`asks_are_capped_at_eight_sessions` (8 and 9 sessions),
`an_older_ready_frame_does_not_overwrite_an_answer`,
`focus_asks_again`, `the_tooltip_names_the_servers` (3 and 4 names),
`the_marker_opens_the_mcp_tab`, `problems_list_servers_without_a_configured_row` (a plugin's
server from `mcp-frames.json`), `the_marker_clears_when_all_reconnect`,
`configured_rows_use_the_watcher_s_rows`, `the_recheck_chunk_loads_with_the_first_problem`,
`a_gone_session_clears_its_rows`, `the_mcp_tab_names_its_count`,
`opening_the_view_otherwise_keeps_the_tab`.

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T16)`.
- [ ] Implementer until green; the budgets; `cargo xtask check`; `feat(P10-T16)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.

## From P10-S1

P10-S1's rulings (spec, Amendments from P10-S1) hold over the passages above.

- **Reconnect everywhere (P5).** The agent never retries a failed server after the start, and a
  reconnect in one session leaves the others failed. "Reconnect" reconnects that server in every
  open session that lists it as a problem (at most `MCP_RECHECK_SESSIONS`, longest-asked first),
  then asks each; the recheck delays stand. Add `a_reconnect_reaches_every_problem_session`. Names
  read `plugin:<plugin>:<server>`. Fixture: `fixtures/release-1-1/mcp-frames.json`.

## Record

- **First chunk.** By the gate's measure (`xtask::budget`'s encoder), 167,494 B after P10-T02's
  wires and 167,851 B with this task (+357 B), within the 360 B allowance the controller set for
  this lane. The marker's sentence is built in the first chunk, since a frozen test reads it right
  after the first `ready` frame. `mcpRecheck` is about 1.5 KiB of 2 and `ExtensionsView`
  about 19.8 KiB of 30.
