---
id: P11-T06
title: "Sign in from the problem list, and a current list"
plan: plan-11-release-1-1-1
status: done
depends_on: [P11-T05]
test_commit: 97125445c285ab2e4637e2474f0dc6e5643f74a3
feat_commit: 9241519cde1604742bb9bc23684ad267a7649d9f
---

# P11-T06: Sign in from the problem list, and a current list

Lane C, after P11-T05. Spec: Goals 7 and 8; Sections 5 and 6; Decisions 14 to 16; the Amendments
from P11-S1 (E8's ruling holds over this file). The owner pressed "Reconnect" on four servers that
needed sign-in; it failed, and after signing in with `/mcp` in a terminal the rows stayed, under a
"Not checked yet" that contradicted them (spec, R4).

## Files

- Modify: `app/ui/src/extensions/mcp/{ProblemRows,McpList,McpPanel}.tsx`,
  `app/ui/src/extensions/mcp/mcp.css`, `app/ui/src/workspace/mcpRecheck.ts`
- Tests: new `app/ui/tests/p11-mcp/**`; 1.1.0's `app/ui/tests/{p10-mcp,extensions/mcp}/**`
  updated where they pin "Reconnect" on a needs-sign-in row or the "Not checked yet" line under
  problems (each named in the report)
- Changelog: `changelog.d/mcp-sign-in.fixed.md`

## Behaviour

The spec's Amendments from the design review (A6, A29, A39, A43, A51) are part of this file.

- **The rows** (`ProblemRows.tsx`): a `needsAuth` problem's button is "Sign in" (accessible name
  "Sign in to `<name>`"); a `failed` one keeps "Reconnect". "Sign in" calls `extMcpLogin(name,
  <first session's cwd>, cols, rows)` and opens the answer's tab focused with its title, through the
  panel's existing terminal opener (as `McpPanel.tsx`'s `signIn` does); a `hint` shows as the
  panel's notice. Busy while the call runs.
- **After the tab** (`via: "login"`): when its pty ends with 0, `reconnectEverywhere(name)`; with
  another code, the row's button becomes "Sign in through the agent", which calls `extMcpLogin`
  with `agent: true` and follows its answer as the agent's route. (`via: "agent"`): the tab's end
  and "Check now" run `reconnectEverywhere(name)`, and, with `AUTO_AUTH_RECONNECT` on, the next
  window focus after the tab was shown.
- **Reconnects for a current list** (`mcpRecheck.ts`): "Check now" (the panel calls
  `recheckAll`, which now also does this) and the end of a sign-in tab Peroun opened reconnect each
  `needsAuth` problem in its sessions; while such problems show, the list reads "Signed in
  elsewhere? Press Check now." `mcpRecheck.ts` exports `AUTO_AUTH_RECONNECT`, `false` until
  P11-S1 E8 rules that a reconnect never opens a browser, and `setAutoAuthReconnect(on)` as a test
  seam. With it on, the window's focus also reconnects (at most once per server and session per
  `MCP_AUTH_RETRY_MS`), and the periodic ask (`MCP_RECHECK_MS`) too (at most once per
  `MCP_AUTH_TICK_MS`, the first `MCP_AUTH_TICK_MS` after the problem first showed, only in the
  focused or last-focused window, and at most `MCP_AUTH_TICK_TRIES` unchanged tries until a focus
  or "Check now"), with one timestamp per server and session across every cause. At most
  `MCP_RECHECK_SESSIONS` sessions at once, oldest asked first, then asked as 1.1.0 asks; `failed`
  problems are reconnected only on the owner's press.
- **"Not checked yet"** (`McpList.tsx`): its line shows only while the watcher lists no problem;
  "No MCP servers in this folder." keeps its rule.
- No text names a brand; the agent's command only in code spans.

## Tests

UI tests, `app/ui/tests/p11-mcp/`, mocking `../../src/extensions/api` and `../../src/api` as
`app/ui/tests/p10-mcp/harness.ts` does; fake timers for the spacing:

- `needs_sign_in_rows_offer_sign_in`, `failed_rows_keep_reconnect`.
- `sign_in_opens_the_login_tab_in_the_first_session_folder`.
- `a_finished_login_reconnects_everywhere`: the tab ends with 0; every problem session of that
  server is reconnected; the row clears once the status answers `connected`.
- `a_failed_login_offers_the_agent`: the tab ends with 1; "Sign in through the agent";
  `sign_in_through_the_agent_forces_its_route` (`extMcpLogin` called with `agent: true`).
- `the_agent_route_shows_its_hint` (word for word) and reconnects when its tab ends.
- `failed_problems_are_not_reconnected_on_their_own`.
- `not_checked_yet_hides_under_problems` (and shows again once none remains).

With the default (`AUTO_AUTH_RECONNECT` off):

- `automatic_reconnects_are_off_by_default`: a focus and 5 minutes of periodic asks reconnect
  nothing.
- `the_list_says_press_check_now`, `check_now_reconnects_them`.
- `the_rows_clear_after_a_sign_in_elsewhere`: a server `needsAuth` in two sessions; the status
  answers `connected` only after a reconnect (as P10-S1 E4 recorded); one "Check now" clears both
  rows.

With `setAutoAuthReconnect(true)`:

- `focus_reconnects_needs_sign_in_problems`.
- `reconnects_are_capped_per_server_and_session`: two focuses 29 s apart reconnect once, 31 s
  apart twice; nine sessions reconnect eight at once.
- `the_tick_reconnects_at_most_every_two_minutes` (no focus for 5 minutes: the first periodic
  reconnect 120 s after the problem showed, then 120 s apart per server and session),
  `the_periodic_ask_reconnects_nothing_sooner` (the 30 s asks between them reconnect nothing).
- `the_tick_stops_after_five_tries`, `only_the_focused_window_ticks`, `one_spacing_across_causes`
  (a focus 10 s after a periodic reconnect reconnects nothing).

## Amendments from P11-S1

The spec's Amendments from P11-S1 hold over this file where they differ:

- **P12.** `AUTO_AUTH_RECONNECT` is `true`: P11-S1 E8 saw no opener on a reconnect of a server
  that still needs a sign-in (no `BROWSER`, `open`, `xdg-open` or `wslview` call), and a session
  connects only after a reconnect. The tests "With `setAutoAuthReconnect(true)`" are the default
  ones; the tests "With the default" run with `setAutoAuthReconnect(false)` and keep "Signed in
  elsewhere? Press Check now." for that setting.
- **P11.** "Sign in" on a plugin's server opens the agent's route (`via: "agent"`) with its hint.

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P11-T06)`.
- [ ] Implementer until green; `cd app/ui && npx vitest run && npx tsc --noEmit`, `cargo xtask
  check --fast`; the `mcpRecheck` and `ExtensionsView` budgets held; `feat(P11-T06)`.
- [ ] Reviewer: spec compliance, the test diff empty, the spacing and caps, the gate.
