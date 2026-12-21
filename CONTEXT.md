# Vocabulary

Use these terms consistently in code, docs, commit messages and the UI.

| Term | Meaning |
| --- | --- |
| Agent | A program that works on code on the user's behalf, such as Claude Code. Simargl drives agents; it is not one |
| Provider | The company or service behind an agent's model (Anthropic, OpenAI, Google, GitHub) |
| Agent backend | Simargl's adapter for one kind of agent, behind the common `AgentBackend` interface |
| Session | One conversation with an agent, with its own history file. Identified by the agent's session id |
| Subagent transcript | The history of a helper agent that a session started. Shown nested under its parent session, never as a session of its own |
| Session source | Simargl's reader for one agent's session history on disk |
| Session index | Simargl's local SQLite database of session metadata and search text, rebuilt from the session sources |
| Transcript | The readable rendering of a session's history |
| Connection profile | How a session reaches its provider: inherit the agent's own settings, an API key, a cloud platform or a gateway |
| Worktree | A separate git checkout of the same repository, used so parallel sessions don't touch each other's files |
| Viewer | A read-only renderer for a document type (tables, PDF, HTML, Office files, images, notebooks) |
| Task file | A Markdown file in `docs/tasks/` describing one unit of work and tracking its status |
| Spike | A throwaway experiment that answers a question; its result goes in `docs/spikes/` |
| Quality gate | `cargo xtask check`: every formatter, linter, test and policy check |
| Blind test | A test written from the task description by someone who has not seen the implementation |
