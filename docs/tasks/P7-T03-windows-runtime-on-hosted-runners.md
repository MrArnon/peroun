---
id: P7-T03
title: "Windows runtime on hosted runners"
plan: plan-7-packaging-and-release
status: done
depends_on: [P7-T02]
test_commit: null
feat_commit: e424591
---

# P7-T03: Windows runtime on hosted runners

The first CI run on GitHub's hosted Windows runner failed in tests that pass elsewhere. Find out
whether each is a test problem or a real Windows bug, and fix it.

## Failing tests

- `peroun-pty::pty`: `resize_reported`, `echoes_uppercased`, `exit_code_reported` and
  `kill_stops_process`. Each times out after about 5 s.
- `peroun::agent_host_safety`: `session_vars_are_stripped_and_path_is_passed`.
- `peroun-paths`: `tests::current_reflects_the_process_environment`.

## What users see

The built-in terminal and "Open in terminal" probably do not work on Windows yet. The 0.4.1
changelog lists this under "Known limits".

## Done when

- All of the tests above pass on a hosted Windows runner.
- The temporary non-blocking setting on the Windows job in `.github/workflows/ci.yml` is removed.
- The check of the terminal by hand on Windows, which settles the "Known limits" line, moved to
  [P7-T04](P7-T04-manual-windows-terminal-check.md).

## Outcome

Both kinds of cause were found on the hosted Windows runner:

- The pty tests did not behave like a terminal. ConPTY asks for the cursor position (`ESC[6n`)
  and shows nothing until it is answered, and it does not take a bare line feed as Enter. The
  harness now answers the query and sends a carriage return. The app's terminal (xterm.js) does
  both already.
- `Env::current` kept Windows' own spelling of variable names (`Path`), so a lookup by name
  missed them. The names are now upper-cased on Windows.
- A child started with `PATH` set inherits the existing name `Path` on Windows; the agent host
  test now looks the name up in any case there.
- Once the tests passed, the coverage gate failed for `peroun-paths` on Windows: the Unix
  login-shell probe was compiled there but never run. It is now built only on Unix.

The terminal has not been checked by hand on Windows yet, so the 0.4.1 "Known limits" line stays.
That check is [P7-T04](P7-T04-manual-windows-terminal-check.md).
