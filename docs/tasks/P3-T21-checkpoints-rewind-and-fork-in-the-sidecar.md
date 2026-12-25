---
id: P3-T21
title: "Checkpoints, rewind and fork in the sidecar"
plan: plan-3c-composer-and-sessions
status: done
depends_on: [P3-T20]
test_commit: 866875b8bb35e82fb02e5faed5433207a8d99ebb
feat_commit: 6b15c2b616af055b3a563429d3e7c32660ef3b28
---

# P3-T21: Checkpoints, rewind and fork in the sidecar

Lane A, second. Every session keeps file checkpoints; the sidecar can rewind files to a user
message and fork the saved conversation before one.

## Files

- Modify: `sidecar/src/server.ts`, `sidecar/src/claude/backend.ts`
- Create: `sidecar/src/claude/checkpoints.ts`
- Tests: `sidecar/tests/rewind-fork.test.ts`; fixtures read from `fixtures/sdk/rewind/` and
  `fixtures/sdk/messages/` (P3-S2)
- Changelog: none (P3-T32 describes the feature)

## Shapes

From P3-S2 K3 and K4 (`docs/spikes/s5-composer-probe.md`; fixtures `fixtures/sdk/rewind/` and
`fixtures/sdk/messages/session-messages.json`, mapped in `fixtures/sdk/EXPECTED.md`):

- `rewindFiles(id, { dryRun: true })` answers `{ canRewind, filesChanged, insertions, deletions }`
  with absolute canonical paths, files created after the message included; with nothing to change,
  `canRewind: true` and an empty list. A real run answers `{ canRewind: true, skippedLinks }` and no
  list. An unknown id: a dry run answers `{ canRewind: false, error: "No file checkpoint found for
  this message." }`, a real run rejects with that text.
- Checkpoints survive `close()` and a `resume` of the same session.
- `getSessionMessages` answers user and assistant entries in conversation order; tool results are
  `user` entries whose content holds a `tool_result` block. The entry before a prompt is the
  previous turn's last assistant entry. `forkSession` keeps entries up to and including
  `upToMessageId`, under new ids, without checkpoints; an unknown point or session rejects with
  text naming ids and the folder.

## Behaviour

- `session/start` adds `enableFileCheckpointing: true` to the query options.
- The backend tracks the agent's session id from each `ready` event and the start `cwd`.
- **Rewind:** `session/rewindFiles { sessionKey, uuid, dryRun }` (`uuid` a message id as P3-T20
  checks; `dryRun` a boolean, required) calls the query's `rewindFiles(uuid, { dryRun })` and
  answers a `RewindResult`:
  - `canRewind` as given; `error` cleaned with `cleanLine(…, 300)`, or `null`;
  - `filesChanged`: each path cleaned with `cleanLine(…, 1024)`, empty ones dropped, at most 200;
  - `insertions`, `deletions`: the numbers given, else 0;
  - `skipped`: on a dry run `skippedForFailedBackup`, on a real run `skippedLinks`, else 0.
  A query without `rewindFiles` answers `METHOD_NOT_FOUND` "this agent cannot rewind files"; an
  SDK error answers `BACKEND_ERROR` "Could not rewind files" (no SDK text), or `session is closed`.
- **Fork:** `session/fork { sessionKey, uuid }`:
  1. No session id yet → `BACKEND_ERROR` "The session has not started yet".
  2. `getSessionMessages(id, { dir: cwd })`; the index of the entry with `type: "user"`, this
     `uuid` and no `tool_result` block in its content; none → `BACKEND_ERROR` "This message is not
     in the saved conversation yet".
  3. Index 0 → `{ agentSessionId: null }` (nothing before it).
  4. Else `forkSession(id, { dir: cwd, upToMessageId: <uuid of the entry just before> })` →
     `{ agentSessionId: <its sessionId> }`. A fork id that is not a session id
     (`^[0-9a-f-]{36}$`) or an SDK error → `BACKEND_ERROR` "Could not fork the session".
- `getSessionMessages` and `forkSession` are the SDK's top-level functions, passed into
  `createClaudeBackend` so tests inject fakes.

## Interfaces

```ts
// sidecar/src/claude/checkpoints.ts
export type SessionEntry = { type: string; uuid: string; message?: unknown };
export type SessionFns = {
  getSessionMessages(id: string, o: { dir: string }): Promise<SessionEntry[]>;
  forkSession(id: string, o: { dir: string; upToMessageId: string }): Promise<{ sessionId: string }>;
};
export const MAX_REWIND_FILES = 200;
export function toRewindResult(raw: unknown, dryRun: boolean): RewindResult;
export function forkPoint(messages: SessionEntry[], uuid: string):
  { found: false } | { found: true; upTo: string | null };
// backend.ts: createClaudeBackend(queryFn, versionFn, readSettings, processEnv, platform,
//   sessions: SessionFns = { getSessionMessages, forkSession })   // the SDK's own by default
```

## Tests

`sidecar/tests/rewind-fork.test.ts`, with a fake query (`rewindFiles` recorded) and fake
`SessionFns`:

- `checkpoints_are_on`: the start options hold `enableFileCheckpointing: true`.
- `dry_run_is_passed_and_mapped`: the fixture dry-run result → the call had `{ dryRun: true }`;
  the answer matches `fixtures/sdk/EXPECTED.md`; `skipped` from `skippedForFailedBackup`.
- `real_run_counts_skipped_links`: a real result with `skippedLinks: 2` → `skipped: 2`.
- `rewind_text_is_cleaned_and_bounded`: `error` with ANSI and 2,000 characters, and 250 paths of
  which one holds U+202E and one is empty → cleaned, `error` within 300 bytes, 200 paths.
- `rewind_params_are_checked`: a bad `uuid`, a missing or string `dryRun` → `-32602`.
- `rewind_errors_hide_sdk_text`: `rewindFiles` throws "token fake-token-1234" → "Could not rewind
  files"; no `rewindFiles` on the query → `-32601`.
- `fork_before_the_message`: messages `[user u1, assistant a1, user u2, assistant a2]`, fork at
  `u2` → `forkSession` called with `upToMessageId: "a1"` and the start `cwd` as `dir`; the answer
  holds the fork's id.
- `fork_of_the_first_message_is_empty`: fork at `u1` → `{ agentSessionId: null }`, no fork call.
- `fork_needs_a_known_message`: an id not in the list, an assistant entry's id, or a tool result's
  id (`fixtures/sdk/messages/session-messages.json`, as `EXPECTED.md` lists) → "This message is not
  in the saved conversation yet".
- `fork_before_ready_is_refused`: no `ready` yet → "The session has not started yet".
- `fork_errors_hide_sdk_text`: `forkSession` throws, or answers `"../x"` → "Could not fork the
  session".
- `fork_point_helper`: `forkPoint` on the cases above.

## Steps

- [ ] Write the tests above in a sparse worktree without implementation sources.
- [ ] Run `npm run --workspace sidecar test:run -- rewind-fork`; they fail. Commit
  `test(P3-T21): …`.
- [ ] `checkpoints.ts`; the backend's option, id tracking, `rewindFiles` and `fork`; the two
  server methods.
- [ ] The tests pass; `npm run --workspace sidecar typecheck`; `cargo xtask check --fast`.
- [ ] `feat(P3-T21): …`.
