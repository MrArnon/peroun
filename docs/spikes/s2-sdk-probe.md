# Spike S2: Claude Agent SDK probe

- Date: 2026-12-21
- SDK: `@anthropic-ai/claude-agent-sdk` 0.3.353, driving the installed `claude` 2.1.353 through
  `pathToClaudeCodeExecutable`, with `settingSources: ["user", "project", "local"]` and model `haiku`
- Question: can a chat view built on the SDK keep the agent's provider routing, hooks and
  permission prompts intact?
- **Decision: go.** Every hard gate passed. Plan 2 builds the chat view on the SDK, with a
  terminal fallback per session.

## Results

| Check | Gate | Result | Evidence |
| --- | --- | --- | --- |
| Provider routing | hard | pass | The session's `ANTHROPIC_BASE_URL` host equals the one in the user's settings |
| User-level `UserPromptSubmit` hook | hard | pass | The user's own health-gate hook blocked a prompt inside an SDK session |
| Project-level `UserPromptSubmit` hook | hard | pass | A scratch project's hook blocked a prompt; no assistant reply |
| `PreToolUse` deny | hard | pass | A scratch project's hook denied `git commit`; no commit was made |
| Permission prompt | hard | pass | `canUseTool` received `Write` before the file was written |
| AskUserQuestion | soft | pass | Arrives through `canUseTool`; answering with `updatedInput.answers` works |
| Plan approval | soft | pass | `ExitPlanMode` arrives through `canUseTool` with input keys `plan`, `planFilePath` |
| Interrupt | soft | pass | `interrupt()` ended a running `sleep 30` 632 ms later |
| Init message | soft | pass | Lists MCP servers with status, skills (35, including user skills), `apiKeySource` |
| `listSessions` / `getSessionMessages` | soft | pass | 162 sessions with `sessionId, summary, lastModified, fileSize, customTitle, firstPrompt, gitBranch, cwd, tag, createdAt, archived` |
| `resume` | soft | pass | A resumed session remembered the file it created |
| `--settings` outranks user settings | soft | pass | With `env.ANTHROPIC_BASE_URL` pointing at a local test server, the CLI called that server |
| `apiKeyHelper` from `--settings` | soft | pass | The helper ran (marker file written) |
| CLI output shapes | soft | pass | Saved locally; see below |

## Findings that shape Plan 2 and Plan 3

1. **The user's settings apply in full**, including `permissions.defaultMode`. With a default of
   `plan`, SDK sessions start in plan mode and write plan files to `~/.claude/plans`, like the CLI.
   Simargl must show the session's permission mode and never assume `default`.
2. **A blocked prompt** comes back as a `result` message with subtype `success`, `num_turns: 0`
   and `result` text `UserPromptSubmit operation blocked by hook: <reason>`, preceded by
   `system/hook_started` and `system/hook_response` messages. The chat view must render this as a
   blocked prompt, not as an empty answer.
3. **A denied tool call** comes back as a tool result `PreToolUse:<Tool> hook error: <reason>`.
4. **Folder trust matters.** In a folder the user has not trusted, the CLI does not start stdio MCP
   servers and reports them as "Not checked". A health gate can then block every prompt. Simargl
   must show when a session's folder is untrusted and how to trust it.
5. **Subagent transcripts are not returned** by `getSessionMessages`. Simargl's own index is the
   source for nested subagent transcripts.
6. **SDK sessions are ordinary sessions**: they are written to the agent's projects directory and
   appear in the session index like CLI sessions.
7. **Connection profiles work as designed**: `--settings` overrides the user's `env`, and an
   `apiKeyHelper` passed there is used.
8. **CLI for the plugin manager**: `claude plugin list --json --available` prints JSON over 1 MB
   (read it as a stream or with a large buffer); `claude plugin marketplace list` and
   `claude mcp list` print text; `claude mcp list` takes about 4.5 s because it health-checks every
   server, so it must not block the UI.

## Not covered

- The user's own commit guard hook was not exercised: the user's health gate blocked the prompt
  first (untrusted scratch folder). The project-level `PreToolUse` check covers the same mechanism.
