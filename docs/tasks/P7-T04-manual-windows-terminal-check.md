---
id: P7-T04
title: "Manual Windows terminal check"
plan: plan-7-packaging-and-release
status: todo
depends_on: [P7-T03]
test_commit: null
feat_commit: null
---

# P7-T04: Manual Windows terminal check

P7-T03 made the terminal tests pass on GitHub's hosted Windows runner. Nobody has yet used the
terminal by hand on Windows. This check needs a person at a Windows machine, with a build of the
app and a signed-in agent CLI.

## Checks

- [ ] Typing: open a terminal tab; the prompt appears, and typed text shows as typed, including
  Backspace and the arrow keys.
- [ ] Enter: a command runs when Enter is pressed, and its output appears below it.
- [ ] Resize: resizing the window or the pane reflows the output, and a full-screen program (for
  example the agent CLI) redraws at the new size.
- [ ] Exit: `exit`, and closing the tab, end the process; the tab shows that the process exited.
- [ ] Exit code: in a terminal tab whose program exits by itself, for example the shell after
  `exit 3`, the tab shows "[process exited]" at once, and still shows it after a UI reload
  (Ctrl+R), which reads the exit code the core kept. The tab does not print the code itself. Two
  hub tests that check the reported exit code are skipped on Windows, because their line program
  never exits under the hosted runner's pseudo console, so this check stands in for them.
- [ ] Resume: "Open in terminal" on an indexed session starts `claude --resume` in the session's
  folder, and the conversation continues.

## Done when

- Every check above passes on Windows, or each failure has its own task.
- The 0.4.1 "Known limits" Windows line is settled: a `changelog.d/` fragment for the next
  release says the terminal now works on Windows, or names what still does not.
