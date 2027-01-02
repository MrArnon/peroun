# Peroun

[![CI](https://img.shields.io/github/actions/workflow/status/MrArnon/peroun/ci.yml?branch=main&label=CI)](https://github.com/MrArnon/peroun/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/MrArnon/peroun)](https://github.com/MrArnon/peroun/releases/latest)
[![License](https://img.shields.io/github/license/MrArnon/peroun)](LICENSE)
[![Platforms](https://img.shields.io/badge/platforms-macOS%20%7C%20Windows%20%7C%20Linux-3b4ea6)](#install)
[![Rust](https://img.shields.io/badge/Rust-1.100-b7410e?logo=rust)](rust-toolchain.toml)

Peroun is a light, fast desktop app for running many AI agent and model sessions side by side.
Every session from every project sits in one window, searchable and resumable. Each session can
run in its own git worktree, and Peroun tells you when one needs you. It is written in Rust, starts
fast and stays light. Everything stays on your machine.

![Two chat sessions side by side with the file tree and a background task running, light theme](docs/images/chat-light.png)

## Features

- **Every session in one place.** All your agent sessions from all your projects, grouped by
  project, with subagent sessions nested under their parent. Full-text search covers titles,
  prompts and file names. Sessions from temporary, removed or unopened folders wait in one
  collapsed "Other folders" group at the end, and any session can be hidden from the list without
  deleting it; "Show all" under the list, or "Show" in Settings, brings a hidden "Other folders"
  group back in one step. A machine with no agent history yet opens on the empty start.
- **Readable transcripts.** Every tool call starts as one folded row that opens to its details, or
  unfolded with "Show tool details unfolded" in Settings; one action unfolds or folds every tool
  detail of a turn. In the chat a file change shows its line counts ("+12 −3") and opens to its
  diff. File paths are links to the files, and so are file links in replies: labelled links,
  `file://` addresses and `~/` paths open in Peroun when the file is in a folder it knows.
- **Chat with live sessions.** Replies stream in; permission requests, questions and plans are
  answered from cards in the chat, and feedback typed on a plan goes back with "Send and keep
  planning" or Enter. Pick the model, effort and mode from the message box, even before the agent
  has started: your picks apply as soon as it is ready, before your first message, and the model
  list shows as soon as the agent answers. Slash commands are suggested as you type, matched by
  any part of their names or by their descriptions, and a context line shows how full the context
  window is. The message box keeps to one row even in four narrow panes.
- **Plan limits.** On a subscription, the chat shows the plan limit with the least left beside the
  message box, warns when one is nearly used or reached, and lists every limit with its reset
  time. They come from what the agent already reports after each reply, never from a request of
  Peroun's; usage-based access says "Usage-based: no plan limit". When a turn stops on a reached
  limit, "Continue at" sends the message box's text (or "Continue.") once, a minute after the
  limit resets; closing the tab cancels it.
- **Other agents.** Run any installed agent program that speaks the Agent Client Protocol in the
  same chat. Pick it in the new session dialog: one of the seven Peroun finds by their command,
  listed in Settings → Agents with the tool that installs each, or one you add with its own
  arguments. Peroun asks once before a program first runs. Its replies, tool calls with diffs,
  plans, permission requests, sign-in, modes, models and options show in the chat, and its own
  session list appears in the sidebar, ready to resume. Settings → Agents shows whether each agent
  is signed in and signs it in or out, through the agent's own method or in a terminal tab after
  Peroun shows the exact command.
- **Images, files and mentions.** Attach images, files and folders by dropping them on the
  message box, dragging them from the file tree, pasting a screenshot or picking them; a paste of
  text with an image keeps both. Type `@`, or hold Shift while you drag from the tree, to mention
  any file or folder of the session's folder. Images can be previewed before you send.
- **Queue, rewind and fork.** Keep writing while the agent works: messages queue up, can be
  edited or removed, and go out when the turn ends. From any message you sent, rewind the files to
  how they were before it, or fork the conversation into a new tab and send the message again
  differently.
- **Change review.** A Changes tab lists the files a session touched, or every change in its
  folder, with a diff against the last commit whose line colours span the longest line. Hidden and
  right-to-left characters show as visible marks.
- **Source control in Changes.** Stage, unstage and discard by file or by hunk; commit or amend,
  with "Stage all and commit" and "Commit and push"; switch and create branches, a remote's too;
  push, publish, pull and fetch with the commits ahead and behind. Git runs as it does in your
  terminal: your hooks run, a failing hook is named with its output, your own credential helpers
  sign in, and a push never forces. A discard sends the old version to the system's Trash first,
  and a step that takes longer than two seconds can be stopped.
- **Background tasks at a glance.** A bar above the message box shows each running helper agent,
  shell command, workflow and monitor with a live time, and how many finished; a click opens the
  tasks panel at that task, and the stop button beside a chip stops it.
- **File viewers.** Open a file from a chat link at its line, from the file tree or the Changes
  view, with File → Open File…, by dropping it on a pane or from another app, in a read-only tab:
  code with syntax colours, find and its changes against the last commit, inline or side by side
  (a new file shows as itself); CSV, TSV, `.xlsx`, Parquet, `.xls`, `.xlsb` and `.ods` tables in a
  grid you can sort and search, even with millions of rows; images, and PDF files with zoom, page
  jump, find and their outline; rendered Markdown, and HTML with the stylesheets, images and fonts
  beside it; notebooks with their outputs, widgets and terminal colours; DOCX pages and PPTX
  slides drawn with their layout. Nothing in a file runs or loads from outside. The system's quick
  preview is one key away on macOS, and on Linux where the desktop has one; Windows draws a still
  preview of other files.
- **Open in Peroun, or elsewhere.** Files open in Peroun first, and the ones it cannot show open in
  their own app. Right-click a chat link, or use the tree's menu or the viewer header, to open a
  file in its default app or, on macOS and Windows, with an app you choose, or to show it in its
  folder. Your file manager's "Open with" and the command line open files in Peroun too, and
  Peroun never makes itself a type's default app.
- **Review in the viewer.** Comment on any line or range of a file or its diff and send the
  comments, with the lines they name, into a session's message box for you to send. Accept each
  change as reviewed, or reject it back to the last commit, with an undo.
- **Filter and query tables.** Filter any table by column and by any cell's text, and run SQL on
  a file through your own installed query tool, locked to that one file. Formats that are hard to
  read safely open in a separate process whose memory is capped, so a broken file never takes
  the app down.
- **Edit in place.** Press Edit in a code, Markdown or HTML tab, or open a file from the file
  tree, quick open or a search result, and change it with multiple cursors, find and replace, the
  viewer's syntax colours and its changes against the last commit. ⌘S or Ctrl+S saves the whole
  file at once, in its own encoding and line ends, and never over a change made on disk since you
  opened it: the editor shows what changed and lets you choose. Save As writes the text to a new
  file and the tab follows it. Peroun asks before it closes or quits with unsaved text.
- **Files and folders.** Create, rename, move and delete files and folders from the file tree, by
  its menu, by keys, by a drag onto a folder or from a "Move to…" list. Nothing is ever replaced,
  open tabs and unsaved text follow a rename or a move, and a delete asks first and goes to the
  system's Trash.
- **Find and understand code.** A file tree with git marks, where a repository nested in the folder
  is marked from its own history; quick open by name (⌘P or Ctrl+P), and search in files with
  match case, whole word and regular expressions. The Changes view shows staged and not staged
  changes apart. Diagnostics, hover, go to definition and completion come from the language
  servers you installed, for Python, HTML, CSS, JavaScript, TypeScript, JSON, C#, Rust, C and
  C++, and start only in folders you turn them on for.
- **Sessions and keys.** Rename, pin, archive and mark sessions unread, and filter the list by
  what needs you, what runs, unread, pinned or archived. Cycle the mode with Shift+Tab, move
  between sessions with Ctrl+Tab and reopen a closed tab.
- **Terminals.** Open a terminal in a session's folder. Files dropped on it, from the tree or from
  your file manager, type their paths quoted for its shell, and a terminal moved to another pane
  keeps its screen and colours.
- **Side by side.** Up to four panes, each with its own tabs; drag the line between two panes, or
  use the arrow keys, to resize them, and the sizes stay with the layout. Drop a file from the tree
  on a pane to open it there. A session can run in its own git worktree, with branch names from
  your own rules.
- **Resume anything.** Continue a past session in chat, or in a built-in terminal.
- **Knows when you are needed.** Each session shows whether it needs you, has finished or has
  failed, and a system notification tells you while Peroun is in the background. Turn on "Also
  notify while Peroun is in front" to hear about sessions out of view, with a notice inside the
  window too. With "Also notify for agent sessions in terminals", an agent run in one of Peroun's
  terminal tabs marks the tab and notifies when it waits or finishes, through three hook entries
  (working, waiting and finished) Peroun shows you before it writes them. ⌘⇧J (Ctrl+Shift+J)
  goes to the next session that needs you, oldest first, then to finished ones you have not seen;
  the status bar's button cycles the same way. Each kind of notification ("Needs you",
  "Finished", "Failed") can play the system's own sound, where the system supports it.
- **Stays awake while sessions work.** While a chat turn runs, a terminal agent session works or a
  continue waits, Peroun keeps the computer from sleeping and lets the display sleep (turn "Let
  the display sleep" off to keep it on too); it lets go within seconds after the last one ends.
  An icon in the status bar says how many sessions work. A closed lid, a low battery or Sleep
  still put the computer to sleep, and the switch is in Settings → Sessions.
- **Long runs that survive.** Quitting while sessions work, wait on you or have a continue queued
  asks first, with "Keep working" as the default; a logout or a shutdown is never held. A session
  cut off by a quit or a crash is marked "Interrupted", and where it opens you can "Resume",
  "Resume and continue" or "Dismiss". A message you typed but did not send survives a restart,
  comes back when the session opens and shows a pencil on its row; "Forget unsent drafts" in
  Settings clears them.
- **Node.js guided.** When Node.js is missing, too old or out of security fixes, the start area
  and Settings → Agents say so, show the folders Peroun looked in and give this system's install
  line to copy; "Check again" finds a new install without a restart. Peroun downloads nothing.
- **Connection profiles.** Use your agent's own settings as they are, or a profile with an API
  key, a gateway or a cloud provider. Keys live in the system keychain. Settings → Connections
  shows whether the agent is signed in and signs it in or out on any agent version that offers its
  sign-in commands: the agent's own sign-in runs out of sight, you approve it in your browser, and
  the panel closes on its own once the agent reports you signed in. When the page shows a code
  instead, the panel says where it is and takes it ("Paste" fills the field, Enter sends it); when
  the sign-in has to run in a terminal tab, a guide beside it gives each step, the address to open
  and a field for the code. A "Subscription account (default agent)" or "Organization account,
  SSO (default agent)" connection keeps its own sign-in and starts nothing until you press "Sign
  in…", and one connection can be the default for new sessions. A first session that is not
  signed in offers the sign-in in place of an error.
- **Several agents' subscriptions side by side.** Sessions of different agents run at the same
  time, each signed in to its own subscription and each on its own, with nothing of one reaching
  another. An agent that keeps its sign-in in a folder Peroun gives it gets connections of its
  own, so it can have more than one account: a terminal tab with a guide signs each in, and
  Settings → Connections shows its status, signs it out and deletes it for good, never touching
  your own setup. Any other agent signs in its own way, in its own setup, through a terminal tab
  that runs its documented sign-in command; Peroun never reads or keeps that sign-in. Every "Sign
  in…" asks where to sign in: the default agent, one of its connections, another agent's
  connection or an agent's own sign-in, each saying which kind it is, and which agents are not
  offered and why. The connection form says the same for each agent.
- **Plugins and MCP servers.** Browse, install, turn on or off and update your agent's plugins
  and their marketplaces, for yourself everywhere or for one folder. Add MCP servers as a local
  program or a web address, check their status and sign in where a server asks. The marker on the
  Plugins and MCP icon names the servers that failed, opens their tab, and clears once they
  reconnect. A server that needs a sign-in offers "Sign in" in the MCP tab's problem list, which
  runs the agent's own sign-in for it and then reconnects it in every open session; a sign-in made
  anywhere else clears the list too. The values a server needs stay in the system keychain, and
  Peroun asks before it installs a plugin, adds a program to run or sets a health command.
- **Agent configuration.** See your agent's settings, hooks, instructions, helper agents,
  commands, skills and output styles at every level, for yourself everywhere or for one folder,
  with the level each value comes from. Change them through forms or in the editor: every change
  shows its diff first, keeps the rest of the file as it was and is backed up, and Peroun asks in
  a system dialog before a change that makes the agent run code. Turn a hook off and on again,
  test-run it with a sample input, and see in open sessions when a change needs a restart.
- **Everything your agent reads.** The same view shows the agents, commands, skills and hooks your
  plugins bring, a skill's other files, the files your instructions import and the keyboard
  settings, and other agents' configuration files, read-only with secrets hidden. Test-run hooks
  on Windows too, or with a live session's last input; move a key out of a settings file into a
  connection profile in the system keychain; bring back a deleted file; and see in open sessions
  when a change made outside Peroun needs a restart.
- **Your activity bar.** Right-click the activity bar, or press Shift+F10 on one of its buttons,
  and tick the buttons you want; the others hide, and their views stay reachable by keys and
  menus. A tick marks each button that shows. Everything shows at first, then the bar keeps your
  last choice in every window. Settings always stays, and Plugins and MCP comes back while it has
  a problem.
- **Settings in categories.** Settings is grouped into categories, Appearance to Agents, that fold
  and unfold like the session list's groups and start folded; "Fold all" folds them in one step,
  and every window remembers which are folded. A sign-in or a half-filled form in a folded
  category keeps going.
- **Local only.** Peroun makes no network calls of its own and collects no telemetry. It never
  downloads or updates a language server.
- Light and dark themes, keyboard shortcuts, macOS, Windows and Linux.

![The model menu open in the message box, light theme](docs/images/model-menu-light.png)

![Two chats beside each other, one with a plan limit nearly used and one with its weekly limit
reached, the plan limits listed, light theme](docs/images/plan-limits-light.png)

![The sign-in panel waiting for the browser, its code part open with the steps, the code field,
Paste and the printed address with Copy address, light theme](docs/images/sign-in-code-light.png)

![The MCP tab's problems in open sessions: Sign in on a server that needs a sign-in, Reconnect on
one that failed, light theme](docs/images/mcp-sign-in-light.png)

![Settings in folded categories, Chat and Notifications folded, Fold all on top, light
theme](docs/images/settings-folds-light.png)

![The status bar's keep-awake icon while two sessions work, light
theme](docs/images/keep-awake-light.png)

![A table in the file viewer, filtered by two columns, light theme](docs/images/viewer-light.png)

![The Changes view with the commit box, the branch menu open, two commits to push and one to
pull, and a commit hook's output, light theme](docs/images/source-control-light.png)

![A terminal tab moved to the second pane, its coloured prompt kept, light theme](docs/images/terminal-light.png)

## Prerequisites

- **Node.js 22 or later**, which runs Peroun's agent bridge. The Homebrew cask, Scoop and winget
  install it with Peroun, and the `.deb` and `.rpm` packages recommend it; if it is still missing,
  the first start guides you. Peroun looks for `node` on your `PATH`, on your login shell's
  `PATH`, and in the folders that common Node.js version managers use.
- **A supported AI agent command-line tool**, installed on this machine and signed in, by itself
  or from Settings → Connections, which runs its own sign-in. Peroun starts it for you and never
  stores your login; if it finds none, it tells you where it looked.
  Other agent programs that speak the Agent Client Protocol run too, each after you allow it once.

## Install

### macOS

macOS 14 or later, Apple silicon or Intel.

```sh
brew tap mrarnon/tap
brew trust mrarnon/tap
brew install --cask peroun
```

Homebrew asks you to trust a tap before it loads casks from it; the second line does that once.

Or download `Peroun_<version>_aarch64.dmg` (Apple silicon) or `Peroun_<version>_x64.dmg` (Intel)
from the [latest release](https://github.com/MrArnon/peroun/releases/latest) and drag Peroun to
Applications.

### Windows

Windows 10 or later, x64.

```powershell
scoop bucket add peroun https://github.com/MrArnon/scoop-bucket
scoop install peroun
```

Or download an installer from the
[latest release](https://github.com/MrArnon/peroun/releases/latest):
`Peroun_<version>_x64_en-US.msi` or `Peroun_<version>_x64-setup.exe`. A winget package is
planned. Windows on arm64 runs the x64 build under emulation.

### Windows limits

Peroun holds what an agent or a terminal tab starts in a Windows job object, so it ends with the
agent bridge or the tab, a window program too, such as a browser started when none was running.

- What an agent left running after it exited by itself ends with the agent bridge (at quit, or
  when the bridge crashes or restarts), not when its session closes.
- A program that asks to break away from the job, as some installers do, cannot leave it. Started
  by an agent's tool, it starts and stays in the job; started by a tab's shell, it fails with its
  own error and Peroun logs nothing. Start it from outside Peroun.
- A child that a tab's program starts in the microseconds before Peroun adds that program to the
  job is outside it and outlives the tab.
- When Windows does not let Peroun make or join a job, that agent bridge or tab ends its programs
  as 0.9.0 did. Language servers, CLI runs and git runs still end through `taskkill /T`.
- Hook test-runs in the agent configuration view are not available on Windows yet; the hooks
  still run in your sessions.

### Linux

Ubuntu 22.04 or later, or an equivalent distribution, x64 or arm64.

Debian and Ubuntu:

```sh
curl -LO https://github.com/MrArnon/peroun/releases/download/v1.2.0/Peroun_1.2.0_amd64.deb && sudo apt install ./Peroun_1.2.0_amd64.deb
```

Fedora, RHEL and openSUSE:

```sh
sudo dnf install https://github.com/MrArnon/peroun/releases/download/v1.2.0/Peroun-1.2.0-1.x86_64.rpm
```

AppImage, for any distribution (it needs FUSE 2: the `libfuse2` package on Ubuntu):

```sh
curl -LO https://github.com/MrArnon/peroun/releases/download/v1.2.0/Peroun_1.2.0_amd64.AppImage && chmod +x Peroun_1.2.0_amd64.AppImage && ./Peroun_1.2.0_amd64.AppImage
```

On arm64, use `Peroun_<version>_arm64.deb`, `Peroun-<version>-1.aarch64.rpm` or
`Peroun_<version>_aarch64.AppImage` from the
[latest release](https://github.com/MrArnon/peroun/releases/latest) in the same commands. An apt
repository is planned.

### Checking a download

Every release lists the SHA-256 checksum of each file in `SHA256SUMS`: with it beside the files,
`sha256sum -c SHA256SUMS --ignore-missing` checks them. Each file also has a build provenance
attestation: `gh attestation verify <file> --repo MrArnon/peroun` shows which run of the release
workflow built it, from which commit. It is not code signing and says nothing about the code's
safety.

### Not signed yet

The builds are not code-signed yet, so the first launch needs one extra step.

- **macOS:** right-click Peroun in Applications, choose Open, then Open again. On macOS 15 and
  later, open System Settings → Privacy & Security and choose Open Anyway. Or clear the download
  flag in a terminal:

  ```sh
  xattr -dr com.apple.quarantine /Applications/Peroun.app
  ```

- **Windows:** when SmartScreen says it protected your PC, choose More info, then Run anyway.

Signed builds are possible future work.

### Build from source

1. Install the prerequisites. `cargo xtask prereqs` lists anything missing, with the install
   command for your OS. You need Rust (via [rustup](https://rustup.rs)), Node.js 22+ and npm, and
   the [system dependencies](https://tauri.app/start/prerequisites/) for building a desktop
   app on your OS.
2. Install the JavaScript dependencies: `npm install`.
3. Start the app in development mode, from the repository root: `npm run dev`. It builds the agent
   bridge and the key helper first. `cargo` must be on your `PATH` (with Homebrew's rustup, add
   `$HOME/.cargo/bin` and `$(brew --prefix rustup)/bin`).
4. Or build the installers for your system:
   `npx tauri build --config app/src-tauri/tauri.release.conf.json`. They land in
   `target/release/bundle/`.

Contributors also run `cargo xtask hooks` and the full quality gate, `cargo xtask check`; see
[CONTRIBUTING.md](CONTRIBUTING.md).

![Two chat sessions side by side with the file tree and a background task running, dark theme](docs/images/chat-dark.png)

## FAQ

**Does Peroun send my code or sessions anywhere?**
No. Peroun reads the session files on your disk and makes no network calls of its own. A chat
session talks to your provider through the agent CLI, exactly as that CLI does in a terminal.

**Do I need a separate account or key?**
No. By default a session uses your agent's own settings and login. Connection profiles are
optional.

**Peroun says Node.js or the agent CLI was not found.**
Install them, then check that `node --version` and the agent's own `--version` work in a new terminal.
Peroun reads the `PATH` of your login shell, so a `PATH` set only in an interactive shell's
startup file can be missed; set it in your login profile instead.

**Why does my system warn me when I open it?**
The builds are not signed yet. See [Not signed yet](#not-signed-yet).

**How do I update?**
`brew upgrade --cask peroun`, `scoop update peroun`, or install the newer package from the
release page over the old one.

**Which agents are supported?**
Several: the one under Prerequisites, and any installed agent program that speaks the Agent Client
Protocol, after you allow it once. Peroun talks to every agent through one interface.

## Documentation

| Read this | For |
| --- | --- |
| [docs/README.md](docs/README.md) | Map of all documentation |
| [docs/architecture.md](docs/architecture.md) | How the parts fit together |
| [docs/tasks/README.md](docs/tasks/README.md) | Progress, one file per task |
| [CHANGELOG.md](CHANGELOG.md) | What changed in each release |
| [CONTRIBUTING.md](CONTRIBUTING.md) | How to contribute |
| [SECURITY.md](SECURITY.md) | Reporting a vulnerability |

## License

Licensed under the [Apache License, Version 2.0](LICENSE). See [NOTICE](NOTICE) and
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Peroun is an independent project, not affiliated with or endorsed by any AI provider.
