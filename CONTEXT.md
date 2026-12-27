# Vocabulary

Use these terms consistently in code, docs, commit messages and the UI.

| Term | Meaning |
| --- | --- |
| Agent | A program that works on code on the user's behalf, usually a command-line tool. Peroun drives agents; it is not one |
| Provider | The company or service behind an agent's model: a model vendor, a cloud platform or a gateway |
| Agent backend | Peroun's adapter for one kind of agent, behind the common `AgentBackend` interface |
| Default agent | The agent Peroun drives through its SDK backend, as before Plan 6. A session without an agent id is the default agent's, and only it uses connection profiles |
| Agent program | A program the owner installed that speaks the Agent Client Protocol over its standard input and output. Peroun starts one process per session (at most 16 programs at once, listings and checks included), only after consent, and never ships, downloads or updates one |
| Agent table | The core's built-in rows of known agent programs (`peroun-agents`): each row's command, the programs looked for on the login shell's `PATH`, its fixed arguments, the tool that installs it and its licence. A row joins only after a probe shows it answers the protocol and opens a session or asks to sign in |
| Custom agent | An agent the owner adds in Settings → Agents: a name, a program picked in the core's own file dialog and at most 32 arguments, confirmed word for word in a native dialog. Its id is `custom-<n>`, never reused; removing it removes its listed sessions |
| Consent (agents) | The owner's "Start" in a native dialog before a program's first start by a session, a "Check" or a refresh. Kept in `agents.json` by the program's canonical path until "Forget"; another path asks again. The webview cannot answer it |
| Launch | What the core hands the sidecar to start an agent program: its absolute path in the form the owner picked, its arguments and its display name. The core resolves it from an agent id; nothing from the webview, a file or an agent becomes a program or an argument |
| Session | One conversation with an agent, with its own history file. Identified by the agent's session id |
| Subagent transcript | The history of a helper agent that a session started. Shown nested under its parent session, never as a session of its own |
| Session source | One way an agent's sessions reach the session index, behind `SessionSource`: the default agent's history files on disk, or another agent's listed sessions |
| Listed session | A session an agent program reported through the protocol's session list, kept in the index as `acp:<agent>:<id>` with its folder, title and last activity. Only its title is searched; opening it offers "Resume", which starts the agent and replays it into the chat |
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
| Edit mode | A viewer tab's mode for changing a code, Markdown or HTML file in place: Edit (⌘E, Ctrl+E) enters it, and the file tree, quick open, search results and go to definition open files in it. Still one tab per file; Done returns to the viewer once the file is saved |
| Base hash | The SHA-256 of the bytes an editor loaded, kept with their size and modified time. A save sends it, and the core writes only while the file on disk still has it |
| Write rule | The core's checks before a save: a granted id whose file is still a regular file in its root, inside a known folder or picked in the core's own dialog, with no `.git` in its path, not a read-only grant, text read without loss and within the text limit, and writable; then the new bytes replace the file atomically from a temporary file beside it |
| Conflict | A save's answer when the file on disk no longer has the base hash, or is gone. Nothing is written; the editor offers Show changes, Reload or Keep mine, and for a gone file Copy text |
| Unsaved editor | An editor whose text differs from its file on disk. Its file is marked "not saved", its text is parked across a remount, and the close and quit guards ask before it is dropped |
| Language row | One row of the language table: a group, its file extensions and language ids, the programs to look for with their arguments, the root markers, the install hint and the settings it answers |
| Language server | A program the owner installed that gives diagnostics, hover, go to definition and completion over the language server protocol. Peroun finds it on the login shell's `PATH`, runs one per group and project root, reads only bounded answers and never downloads or updates it |
| Consent (language features) | The owner's "Turn on" for one known folder, asked before any language server starts there, since a server may run the project's own tools. Kept in the core's settings until "Turn off"; "Not now" lasts until the window closes |
| Read-only grant | A file a language server's definition named outside every known folder, granted for reading only, with the file itself as its root, in a list of its own of at most 512. It opens, but never saves and never reaches a sibling |
| Task file | A Markdown file in `docs/tasks/` describing one unit of work and tracking its status |
| Spike | A throwaway experiment that answers a question; its result goes in `docs/spikes/` |
| Quality gate | `cargo xtask check`: every formatter, linter, test and policy check |
| Blind test | A test written from the task description by someone who has not seen the implementation |
| Private word list | A file outside the repository, named by `PEROUN_PRIVATE_WORDS`, of names that must never appear in the repository. The gate's `references` step reports each file and line holding one, never the word |
| Job object | A Windows object that holds a process tree. Peroun gives each sidecar and each terminal tab one that permits no breakaway and ends every process in it when it is terminated or its last handle closes, at the latest when the app exits. `peroun-winproc`, the only crate allowed `unsafe` code, wraps it |
| Release dry run | A push to a `release-dry/**` branch: the release workflow builds every row and checks each file's name and size, and publishes and uploads nothing |
| Provenance attestation | The release workflow's signed statement, for each release file and `SHA256SUMS`, of the run and the commit that built it; `gh attestation verify` checks it. It is not code signing |
| apt repository | Peroun's flat apt repository: `Packages`, `Packages.gz` and a `Release` that `cargo xtask apt-repo` writes, signed by hand and kept as assets of the release tagged `apt`. Each entry points at the `.deb` on its version's own release; only the newest version is listed |
| Owner-run step | A release step that needs the owner's own account, key, certificate or token (winget, apt signing, code signing, `gh attestation verify`). `docs/publishing.md` gives its commands; no agent runs it |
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
| Configuration view | The activity bar's "Agent configuration": for "Everywhere" or one known folder, the default agent's settings, hooks and Markdown items (instructions, memory, agents, commands, skills, output styles) at every level, with the level each value comes from. Other agents keep their own configuration |
| Config level | Where a setting or item lives, highest first: managed, command line, local, project, user. Managed and command line are read-only; local and project exist only with a folder |
| Provenance (config) | Which level sets which key, as the agent's own merge engine answers it through the sidecar for a folder (for "Everywhere", an empty scratch folder in the app's cache folder). The view names winners and overridden values from it |
| Config write rule | The core's checks before a config write: a canonical path inside the agent's config directory, a known folder's `.claude/` folder or its top instruction files, never managed and never through `.git`; the file read again and its hash compared; every shape check and the no-bypass rule run again on the bytes; then a backup and an atomic replace. One config write at a time |
| Preview (config) | A change the core has checked and holds under an id for a short time: the masked diff, the problems, the code changes to confirm and the open sessions it reaches. Only "Save" with that id writes it |
| Code key | A setting or Markdown line that makes the agent run code or skip prompts, such as a hook command, the status line, a loader variable in `env`, an allow rule, a shell line in a command or skill. Adding or changing one asks the native code confirmation |
| Guard (config) | A setting that holds the agent back, such as a deny rule or `disableAllHooks: true`. Removing or loosening one, or letting a higher level's `false` outrank a lower `true`, is a lost guard and asks the native code confirmation |
| Code confirmation | The native dialog the core shows before a write that adds a code key or loses a guard: each change in full, as written, with its place; "Cancel" first. The webview cannot answer it, and a change too long for it is refused |
| Config backup | A copy of a config file's bytes kept in Peroun's data folder before every replace, delete and restore: the newest 10 per file, 64 MiB in all. "Backups…" lists them and a restore is a reviewed save |
| Turned-off hook | A hook removed from its settings file by a reviewed save, with Peroun's record of it (its level, folder, event, matcher and exact JSON) in `agent-config.json`. Listed as "Off"; turning it on puts it back at the end of its group, after the code confirmation |
| Test-run | Running one command hook now with a sample input, after a native confirmation every time: in an empty scratch folder, with a cleaned environment, for at most 60 s, keeping 64 KiB of each output. It is not a sandbox. Not available on Windows yet |
| Restart notice | The line an open default-agent session gets in its chat after a config write that reaches it: what changed, and whether it applies now, to new sessions only, or after "Restart session" from the session menu |
