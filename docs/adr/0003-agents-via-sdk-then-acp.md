# 0003: Drive Claude Code through its Agent SDK; other agents through ACP

- Status: accepted
- Date: 2026-12-21

## Context and problem

The chat view must behave like the agent's own UI: hooks fire, permission prompts and questions
reach the user, plan approval works, and the agent's configured provider is used. Later, other
agents (OpenAI Codex, Gemini CLI, GitHub Copilot and others) must fit the same UI.

## Options considered

- **Reimplement the agent loop against provider APIs.** Loses the agent's hooks, tools and
  settings; rejected.
- **Wrap the agent's terminal UI.** Always faithful, but no rich chat view. Kept as a per-session
  fallback.
- **The agent's own SDK.** For Claude Code, the Claude Agent SDK runs the installed `claude`
  program with the user's settings and exposes permission prompts to the host.
- **Agent Client Protocol (ACP).** An open protocol several agents speak, with sessions, prompt
  turns, tool calls and permission requests.

## Decision

A Node.js sidecar exposes one `AgentBackend` interface shaped after ACP's concepts. Claude Code
uses the Claude Agent SDK backend first, running the user's installed `claude`. A generic ACP
backend follows for other agents. Every session can also open in a real terminal. A spike verifies
hooks, permissions and provider routing before the chat view is built; if a hard gate fails, the
terminal view is used instead.

## Consequences

- The SDK is distributed under Anthropic's terms, not an allowlisted license; it is a named
  exception (see 0004).
- Agent history formats are internal; each agent gets its own session source.
