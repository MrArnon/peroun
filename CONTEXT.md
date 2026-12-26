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
| Viewer | A read-only tab that shows one file: code, a table, an image, a PDF, Markdown, HTML, a notebook, a DOCX or a PPTX. Opened from a chat file link, the Changes view or File → Open File… |
| Viewer id | The opaque id the core gives a file it let a viewer open. Every later read names the id, never a path; at most 256 are open, and an id a tab reads is never evicted |
| Kind | What the core decides a file is, from its first bytes and its name: code, table, image, PDF, Markdown, HTML, notebook, DOCX, PPTX or other. It picks the view; other offers the default app |
| Change overlay | The code viewer's marks for a file's changes against the last commit: added, changed and removed lines, word marks and gutter shapes, with a diff inline or side by side |
| Table id | The id of a table the core holds open for the grid, read page by page, sorted and searched there; at most 16 are open, and the least recently used is closed first |
| Sandboxed frame | The frame in which HTML files and notebook HTML outputs are shown: no scripts, no navigation and nothing loaded from outside the document itself |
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
| Attachment | An image, file or folder added to a message from the attach dialog, a drop or a paste. Images go to the agent as image content; files and folders go as mentions after the text |
| Mention | `@<path>` in a message (`@"<path>"` when the path holds whitespace), naming a file or folder of the session's folder for the agent to read; the mention picker offers them while typing |
| Queued message | A message written while the agent works, held in Peroun and sent when the turn ends normally. The queue pauses after a stopped or failed turn and is lost on a reload |
| Checkpoint | The agent's own record of the files before each message, turned on for every session Peroun starts; rewind needs it |
| Rewind | Putting the session's files back to how they were before one of its messages, after a confirmation that lists them. The conversation stays as it is |
| Fork | A new session that continues the conversation from before one message, in a new tab with that message in its box to edit; the original session is left as it is |
| Background task | A shell command or subagent a session runs beside its turn, shown in the tasks strip and panel with its status, and stopped from there |
| Changes view | A tab that lists the files a session changed, or every change in its folder, and shows each diff against the last commit |
| Session marks | Peroun's own name, pin, archive and unread mark for a session, kept in the window's storage on this machine; the agent's history files are never written |
