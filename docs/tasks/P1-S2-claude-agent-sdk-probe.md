---
id: P1-S2
title: "Claude Agent SDK probe"
plan: plan-1-foundation
status: done
depends_on: [P1-S1]
test_commit: null
feat_commit: c5298d3
---

# P1-S2: Claude Agent SDK probe

`spike/sdk-probe/probe.mjs` runs each check against the managed `claude`
(`pathToClaudeCodeExecutable` = `which claude`, `settingSources: ['user','project','local']`) in
scratch directories, prints `PASS|FAIL <check> <detail>`, never prints secrets.

- [x] Routing: a session runs `echo "$ANTHROPIC_BASE_URL"`; equals the value in
  `~/.claude/settings.json` `env` (compared in-script; print only the host).
- [x] UserPromptSubmit block: scratch project hook blocks prompts containing `BLOCKME`; prompt is
  blocked; record how it appears in the stream.
- [x] PreToolUse deny: scratch repo in a folder covered by a user hook that denies commits (`git init`,
  remote `git@example.invalid:none/none.git`, one staged file); Claude runs
  `git commit -m probe`; PASS if denied. Delete the scratch repo afterwards.
- [x] Permission: default mode, Claude writes `probe.txt`; `canUseTool` receives `Write`.
- [x] AskUserQuestion via `canUseTool`, answered programmatically; Claude echoes the answer.
- [x] Plan mode: record how ExitPlanMode reaches the caller; approve it.
- [x] `interrupt()` stops `sleep 30` within 3 s.
- [x] Init message lists MCP servers with status and the user's own git-workflow skill.
- [x] `listSessions` includes a known CLI session; `getSessionMessages`; subagent transcripts
  included or not; `resume` continues the probe session.
- [x] Profile precedence: `--settings '{"env":{"ANTHROPIC_BASE_URL":"http://127.0.0.1:9"}}'` makes
  `claude -p hi` fail against port 9; an `apiKeyHelper` in the same JSON is invoked (marker file,
  dummy key).
- [x] CLI shapes: save outputs of `claude plugin list --json --available`,
  `claude plugin marketplace list`, `claude mcp list`, `claude mcp get <one>` (env values redacted);
  time `claude mcp list`.
- [x] Decision in `docs/spikes/s2-sdk-probe.md`. **Hard gates:** routing, UserPromptSubmit block,
  PreToolUse deny, permission. Any hard-gate FAIL → Plan 2 uses terminal panes instead of the chat
  view. Other FAILs → that feature hands the session to its terminal fallback.
