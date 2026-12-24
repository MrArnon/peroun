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
- [ ] Resume: "Open in terminal" on an indexed session starts `claude --resume` in the session's
  folder, and the conversation continues.

## Done when

- Every check above passes on Windows, or each failure has its own task.
- The 0.4.1 "Known limits" Windows line is settled: a `changelog.d/` fragment for the next
  release says the terminal now works on Windows, or names what still does not.
