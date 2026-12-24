---
id: P7-T03
title: "Windows runtime on hosted runners"
plan: plan-7-packaging-and-release
status: todo
depends_on: [P7-T02]
test_commit: null
feat_commit: null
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
- The terminal is checked by hand on Windows, and the "Known limits" line is removed or updated.
