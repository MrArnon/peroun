---
id: P6-T06
title: "Listing and describing"
plan: plan-6-other-providers
status: todo
depends_on: [P6-T03]
test_commit: null
feat_commit: null
---

# P6-T06: Listing and describing

Lane A2, after P6-T03 has merged. Plan: `docs/plans/plan-6-other-providers.md`; spec Sections 8
and 9 and the Limits table. Two short-lived uses of an agent program: reading the sessions it
lists, for Peroun's history, and describing what it offers, for Settings → Agents. Each starts the
program, asks, and always stops it.

## Files

- Modify: `sidecar/src/acp/list.ts` (the stub)
- Tests: new `sidecar/tests/acp-list.test.ts`
- Changelog: none

## Behaviour

- **Both.** `openAgent(agent, cwd, process.env, deps)`, `initialize` with `INITIALIZE_PARAMS`
  (`initialize` limit) and `checkVersion`; whatever happens (an answer, an error, a time-out, the
  process ending), `stop()` is awaited before the promise settles. Notifications are ignored;
  requests get "method not found".
- **`listSessions(agent, cwd)`.** Without `agentCapabilities.sessionCapabilities.list` it answers
  `{ supported: false, sessions: [], truncated: false, dropped: 0 }`. Else it sends `session/list`
  with `{}`, then with `{ cursor }` while the answer has a `nextCursor`, at most `MAX_LIST_PAGES`
  pages, all within `TIMEOUTS_MS.list` (one clock for the whole listing). Each entry keeps
  `sessionId` (matching `SESSION_ID`), `cwd` (an absolute path of at most `MAX_PATH_CHARS`
  characters, on the running system's rules), `title` (cut to `MAX_TITLE_CHARS`, cleaned, `null`
  when absent or empty) and `updatedMs` (an ISO 8601 `updatedAt` parsed to milliseconds, `null`
  when absent or not a date); an entry failing the id or folder rule is dropped and counted in
  `dropped`; a repeated id keeps its first entry. At most `MAX_LISTED_SESSIONS` are kept;
  `truncated` is true when more pages or entries were left. An error answer or the time limit
  rejects with "Could not read the agent's sessions: <reason>" when no page was read, and answers
  what was read, `truncated: true`, after the first page.
- **`describe(agent, cwd)`.** Answers `AgentDescription` from the `initialize` answer:
  `protocolVersion`, `name` and `version` from `agentInfo` (cut to `MAX_INFO_CHARS`, `null` when
  absent), `loadSession`, `listSessions`, `resumeSession`, `closeSession` from the capabilities,
  `images` from `promptCapabilities.image`, and `authMethods` (capped as P6-T05 caps them). It
  rejects with the refusal or the reason when `initialize` fails, within `TIMEOUTS_MS.list`.

## Interfaces

`listSessions` and `describe` as P6-T02 states them, with `ConnectionDeps`; `Listing`,
`ListedSession` and `AgentDescription` from `protocol.ts`. The fake agent's scenarios used:
`initialize`, `sessions`, `delayMs`, `errors`, `exitOn`, `ignoreEof`, `log`.

## Tests

- `lists_every_page`: three pages with cursors give all their sessions in order; the log shows the
  cursors sent back unchanged.
- `pages_and_sessions_are_capped`: 21 pages read 20 with `truncated`; 5,001 sessions keep 5,000.
- `bad_ids_and_folders_are_dropped`: an id with a space, an id of 129 characters, a relative
  folder and a repeated id are dropped and counted.
- `dates_are_parsed_or_null`: an ISO date with a zone, one without a time, garbage and none.
- `agents_that_do_not_list_say_so`: no capability → `supported: false` and no `session/list` in
  the log.
- `listing_has_a_time_limit`: a second page delayed past the limit answers the first page with
  `truncated`; a first page delayed past it rejects.
- `the_process_is_always_stopped`: after an answer, an error, a time-out and `exitOn: "initialize"`,
  no fake agent process remains (its logged pid is gone).
- `describe_reports_capabilities`: every field from a full `initialize` answer, and the `null`s
  and `false`s from an empty one.
- `describe_has_a_time_limit`: an `initialize` delayed past the limit rejects and the process is
  stopped.

## Steps

- [ ] Tests from the test author (blind), red.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commit `feat(P6-T06): …`; review; set this task `done`.
