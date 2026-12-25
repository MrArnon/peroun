# Vocabulary

Use these terms consistently in code, docs, commit messages and the UI.

| Term | Meaning |
| --- | --- |
| Agent | A program that works on code on the user's behalf, usually a command-line tool. Peroun drives agents; it is not one |
| Provider | The company or service behind an agent's model: a model vendor, a cloud platform or a gateway |
| Agent backend | Peroun's adapter for one kind of agent, behind the common `AgentBackend` interface |
| Session | One conversation with an agent, with its own history file. Identified by the agent's session id |
| Subagent transcript | The history of a helper agent that a session started. Shown nested under its parent session, never as a session of its own |
| Session source | Peroun's reader for one agent's session history on disk |
| Session index | Peroun's local SQLite database of session metadata and search text, rebuilt from the session sources |
| Transcript | The readable rendering of a session's history |
| Connection profile | How a session reaches its provider: inherit the agent's own settings, an API key, a cloud platform or a gateway |
| Worktree | A separate git checkout of the same repository, used so parallel sessions don't touch each other's files |
| Viewer | A read-only renderer for a document type (tables, PDF, HTML, Office files, images, notebooks) |
| Task file | A Markdown file in `docs/tasks/` describing one unit of work and tracking its status |
| Spike | A throwaway experiment that answers a question; its result goes in `docs/spikes/` |
| Quality gate | `cargo xtask check`: every formatter, linter, test and policy check |
| Blind test | A test written from the task description by someone who has not seen the implementation |
| Plugin | A package of skills, helper agents, commands, hooks and MCP servers that an agent loads. Peroun lists, installs, turns on and off, updates and uninstalls plugins through the agent's own command-line tool |
| Marketplace | A list of plugins, from a git repository, a folder, a file or a web address, that plugins are installed from |
| MCP server | A program or web service that gives an agent extra tools over the Model Context Protocol, run as a local program or reached at an address |
| Scope | Where a plugin or MCP server is set up and who it applies to: user (you, in every folder), project (everyone in a folder, saved in the folder), local (you, in one folder) or managed (set by your organisation, read-only) |
| Health command | An optional program of the user's own, picked per MCP server, that Peroun runs to check the server: exit 0 means healthy |
| Keychain helper | `peroun-mcp-env`, the small program the agent starts in place of a server, or runs for its headers, so a server's saved values reach it from the OS keychain and never sit in the agent's configuration |
