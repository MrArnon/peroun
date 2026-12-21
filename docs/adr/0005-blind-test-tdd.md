# 0005: Blind-test TDD

- Status: accepted
- Date: 2026-12-21

## Context and problem

Most of Simargl is written with AI agents. Tests written by whoever wrote the code tend to confirm
the code rather than the intended behaviour.

## Decision

Every task with behaviour is built test-first, in separate roles:

1. A test author writes tests from the task file only, in a sparse checkout without implementation
   sources, and commits them.
2. The tests are confirmed to fail.
3. An implementer makes them pass without editing them.
4. A reviewer checks behaviour against the task and that the tests are unchanged since the test
   commit.

Spikes (throwaway experiments) are exempt; their results are recorded in `docs/spikes/`.

## Consequences

- Task files must state behaviour and interfaces precisely enough to test without the code.
- A wrong test is raised and fixed in its own change, never adjusted to fit an implementation.
