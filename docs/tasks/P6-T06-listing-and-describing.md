---
id: P6-T06
title: "Listing and describing"
plan: plan-6-other-providers
status: done
depends_on: [P6-T03]
test_commit: 45cdacc3eb4fd84222ac910c47b4b014ad257857
feat_commit: dd7fd43256b7e51a5c9e18c605cacc677d5bebd8
---

# P6-T06: Listing and describing

Lane A2, branched from lane A's reviewed P6-T03 commit. Plan:
`docs/plans/plan-6-other-providers.md`; spec Sections 8 and 9 and the Limits table. Two short-lived
uses of an agent program: reading the sessions it lists, for Peroun's history, and describing what
it offers, for Settings → Agents. Each starts the program, asks, and always stops it.

## Files

- Modify: `sidecar/src/acp/list.ts` (the stub)
- Tests: new `sidecar/tests/acp-list.test.ts`
- Changelog: none

## Behaviour

- **Both.** `openAgent(agent, cwd, process.env, deps)`, which takes a slot of the shared counter
  and reports the process to the core itself (P6-T03); when it throws `TEXT.tooManyAgents`, the
  call rejects with that line. Then `initialize` with `INITIALIZE_PARAMS` (`initialize` limit)
  and `checkVersion`; whatever happens (an answer, an error, a time-out, the process ending),
  `stop()` is awaited before the promise settles. Notifications are ignored; requests get "method
  not found". Every limit is `TIMEOUTS_MS`'s unless `deps.timeouts` replaces it (the tests).
- **`listSessions(agent, cwd)`.** Without `agentCapabilities.sessionCapabilities.list` it answers
  `{ supported: false, sessions: [], truncated: false, dropped: 0 }`. Else it sends `session/list`
  with `{}`, then with `{ cursor }` while the answer has a `nextCursor`, at most `MAX_LIST_PAGES`
  pages, all within the `list` limit (one clock for the whole listing, from the first
  `session/list`). Each entry keeps `sessionId` (matching `SESSION_ID`), `cwd` (at most
  `MAX_PATH_CHARS` characters; on Windows (`deps.platform`, default `process.platform`) a drive path
  matching `^[A-Za-z]:\\`, elsewhere a path starting with `/` and not `//`, so no share, device,
  `\\?\` or `\??\` path; spec Decision 64, the rule `is_plain_local_folder` also keeps), `title`
  (cleaned, cut to `MAX_LISTED_TITLE_CHARS`, `null` when absent or empty) and `updatedMs` (an ISO
  8601 `updatedAt` parsed to milliseconds, `null` when absent or not a date); an entry failing the
  id or folder rule is dropped and counted in `dropped`; a repeated id keeps its first entry, and
  each repeat is counted in `dropped`. At most `MAX_LISTED_SESSIONS` are kept;
  `truncated` is true when more pages or entries were left. An error answer or the time limit
  rejects with "Could not read the agent's sessions: <reason>" when no page was read, and answers
  what was read, `truncated: true`, after the first page.
- **`describe(agent, cwd)`.** Answers `AgentDescription` from the `initialize` answer:
  `protocolVersion`, `name` and `version` from `agentInfo` (cut to `MAX_INFO_CHARS`, `null` when
  absent), `loadSession`, `listSessions`, `resumeSession`, `closeSession` from the capabilities,
  `images` from `promptCapabilities.image` (all through `decodeAgentInfo` and
  `decodeCapabilities`), and `authMethods` through `decodeAuthMethods`, the decoders P6-T02 wrote
  in `acp/decode-common.ts`. It rejects with the refusal or the reason when `initialize` fails
  or passes the `initialize` limit.

## Interfaces

`listSessions` and `describe` as P6-T02 states them, with `ConnectionDeps` (its `timeouts`);
`Listing`, `ListedSession` and `AgentDescription` from `protocol.ts`; the limits and `TEXT` of
`acp/types.ts`; `acquireSlot` and `setProcessReporter` of `acp/processes.ts` (tests only); the
decoders of `acp/decode-common.ts`; `openAgent`, `INITIALIZE_PARAMS` and `checkVersion` of
P6-T03. The fake agent's scenarios used:
`initialize`, `sessions`, `delayMs`, `errors`, `exitOn`, `ignoreEof`, `log`.

## Tests

- `lists_every_page`: three pages with cursors give all their sessions in order; the log shows the
  cursors sent back unchanged.
- `pages_and_sessions_are_capped`: 21 pages read 20 with `truncated`; 5,001 sessions keep 5,000.
- `bad_ids_and_folders_are_dropped`: an id with a space, an id of 129 characters, a relative
  folder, `\\host\share\x`, `\\?\UNC\host\x`, `\\.\pipe\x`, `//host/x` and a repeated id
  are dropped, and `dropped` is 8; with `deps.platform` `"win32"`, `\alpha`, `\??\C:\x` and `/tmp/x`
  are dropped and `C:\alpha` kept; on other systems `C:\alpha` is dropped and `/tmp/x` kept.
- `listed_titles_are_capped`: a title of `MAX_LISTED_TITLE_CHARS` is kept whole, one more
  character is cut; a folder of `MAX_PATH_CHARS + 1` characters is dropped.
- `dates_are_parsed_or_null`: an ISO date with a zone, one without a time, garbage and none.
- `agents_that_do_not_list_say_so`: no capability → `supported: false` and no `session/list` in
  the log.
- `listing_has_a_time_limit`: with `timeouts: { list: 300 }`, a second page delayed 500 ms
  answers the first page with `truncated`; a first page delayed 500 ms rejects.
- `listing_shares_the_process_cap`: with 16 slots taken by `acquireSlot`, `listSessions` rejects
  with `TEXT.tooManyAgents` and spawns nothing; a recording reporter sees the listing's process
  start and end.
- `the_process_is_always_stopped`: after an answer, an error, a time-out and `exitOn: "initialize"`,
  no fake agent process remains (its logged pid is gone).
- `describe_reports_capabilities`: every field from a full `initialize` answer, and the `null`s
  and `false`s from an empty one.
- `describe_has_a_time_limit`: with `timeouts: { initialize: 300 }`, an `initialize` delayed
  500 ms rejects and the process is stopped.

## Steps

- [ ] Tests from the test author (blind), red.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commit `feat(P6-T06): …`; review; set this task `done`.
