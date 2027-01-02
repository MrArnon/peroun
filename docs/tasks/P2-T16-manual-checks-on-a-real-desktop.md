---
id: P2-T16
title: "Manual checks on a real desktop"
plan: plan-2-chat-and-agents
status: todo
depends_on: [P2-T14]
test_commit: null
feat_commit: null
---

# P2-T16: Manual checks on a real desktop

Run with `npm run dev` from the repository root (it builds the sidecar and the key helper first).

- [ ] Two live sessions side by side in different repositories; one in a new worktree.
- [ ] A permission card, a question card and a plan card answered from the UI.
- [ ] The user's own prompt hook blocks a prompt and the chat shows the blocked prompt.
- [ ] Interrupt a running turn.
- [ ] A UI reload (Cmd+R) restores tabs, panes and pending cards.
- [ ] After quit and relaunch, past sessions are listed and "Continue in chat" resumes them.
- [ ] A profile with a saved key: the first start reads the key through the real keychain
  (`peroun-key`); note whether macOS asks for keychain access on each start and choose "Always
  Allow" once.
- [ ] Release build: chat, cards and diffs render under the content security policy.

Design pass (0.3.0):

- [ ] Windows and Linux: in a terminal tab, Ctrl+C interrupts the program, Ctrl+W/K/B reach the
  shell, and Ctrl+1–4 move focus to a pane; pressing it again moves to the pane's tabs.
- [ ] Windows and Linux: menu labels show their shortcuts, Alt plus the underlined letter opens a
  menu, and the window has no Edit menu on Windows.
- [ ] Bundled app on each system: the first notification asks for permission once; a session that
  finishes or needs input while Peroun is in the background posts one notification with only its
  title and state; the dock or taskbar badge counts sessions that need you (macOS, Linux).
- [ ] Window focus: switching to another app and back sets and clears the attention marks.
- [ ] macOS: About Peroun shows the version; Services is present.
- [ ] Forced colours (Windows high contrast): focus is visible on the sidebar resize handle.
- [ ] A screen reader announces "N need you" when a session starts waiting.

Usability pass (0.4.0), in the debug bundle (`cargo tauri build --debug`, then open
`target/debug/bundle/macos/Peroun.app`) unless the line says otherwise:

- [ ] Notifications and the dock badge show Peroun's name and icon, not the terminal's; the
  first notification asks for permission once.
- [ ] The app icon in the Dock is the lightning stroke across an open ring and stays sharp; About
  Peroun shows 0.4.1.
- [ ] New session → "Choose folder…" opens the system folder dialog; the chosen folder is
  selected and joins the recent list; Cancel changes nothing.
- [ ] A new empty folder: the session starts, the chat says "Created a git repository in
  <folder>" and `git status` there works; the home folder and `/tmp` are never initialised.
- [ ] A file link in chat to a document (for example a `.md` or `.png`) opens it in its default
  app; a script or a file with no extension is revealed in Finder or Explorer instead; the
  secondary action always reveals.
- [ ] macOS: a document given its own app through Finder's Get Info → "Open with" (not "Change
  All") is revealed, not opened.
- [ ] Before the first prompt, choose a model and an effort level in the composer; the first
  reply comes from that model and both pills still show the choice after it.

Feedback pass (0.4.2):

- [ ] A new session using the agent's own settings: before the first prompt the mode, model and
  effort pills show real values (the mode the settings give, or Manual); after the first reply they
  still match what ran.
- [ ] A long reply streams as it is written; while the agent thinks, the collapsed thinking
  disclosure shows a one-line live preview, and nothing shown earlier disappears when a tool call
  or a new paragraph starts.
- [ ] macOS, Windows and Linux webviews: drag a tab within its strip (the marker shows the
  insertion point), to another pane, and onto a pane's left or right edge to split; Escape during
  a drag cancels it.
- [ ] With a screen reader running, Alt+Shift+Left and Right on a focused tab move it one place,
  across to the next pane at a strip's end, and the move is announced.
- [ ] The context bar appears under the composer after the first reply, its tooltip gives the
  token count, and near the limit (80 % or more) it turns gold with a visible percentage.
- [ ] At first start every repository group is collapsed; a group you open stays open after a
  restart; "Other sessions" sits last.
- [ ] About Peroun shows 0.4.2.

Fix pass (0.5.1), on macOS, Windows and Linux:

- [ ] Settings → Notifications → "Send a test notification" in a release build: write down the
  result and whether the notification appeared. On macOS, when it says Sent and nothing appears,
  check the Peroun entry in System Settings → Notifications (allowed? banners or alerts?) and
  Focus.
- [ ] A session that needs you in a background tab while Peroun is in front: a notification
  arrives. The same with Peroun in the background.
- [ ] Resize the window by dragging, in dark mode, from small to large: no light band, no blank
  area, no page scroll; the window stops at 720×480.
- [ ] The "…" menu on the last row of each panel, by mouse and keyboard; VoiceOver (macOS) reads
  it as a menu of items.
- [ ] The available list with the real directories: scrolling, search, the marketplace filter,
  details, install.

Composer and sessions (0.6.0), on macOS, Windows and Linux, in a release build:

- [ ] Drop a file and an image from the system's file manager onto a message box, and onto the
  second pane's: only the box under the pointer shows the outline and gets the chips. Paste a
  screenshot.
- [ ] Rewind a real edit: the dialog lists the files, Cancel is the default, Escape cancels, and
  Rewind restores the files.
- [ ] Fork from a message and send the edited message in the new tab; a message sent while the
  agent works is queued and goes after the turn.
- [ ] The shell terminal opens in the session's folder, without the nested-session variables;
  `exit` shows that the process exited, on Windows too (see the
  [manual Windows terminal check](P7-T04-manual-windows-terminal-check.md)).
- [ ] ⌃Tab or Ctrl+Tab, ⌘⇧T or Ctrl+Shift+T, ⌘L or Ctrl+L, and ⌃\` or Ctrl+\`, with focus in a
  chat and in a terminal.
- [ ] Shift+Tab with the setting on and off, and with VoiceOver, Narrator or Orca running.
- [ ] The Changes view in a real repository: the list, a diff, Refresh, and the tab after
  Restart session.
- [ ] Rename and pin a session, then restart Peroun: the name and the pin stay.
- [ ] About Peroun shows 0.6.0.

Mode colours (0.6.1), on macOS, Windows and Linux:

- [ ] Switch modes with the pill and with Shift+Tab, in both themes: the box and the pill change
  colour at once.
- [ ] With high contrast (Windows) or increased contrast (macOS) on, the message box still has a
  visible edge, and a focused box is told from one at rest.
- [ ] A screen reader announces the mode by name only, not by colour.

Viewer webview probe (P4-S1, before the Plan 4 lanes), in a release build on each system; the
fixtures are in `fixtures/viewers/` and `node fixtures/viewers/recording-server.mjs 47801 <log>`
records any request a hostile fixture makes (the log must stay empty). P4-S1 ran these headlessly
in stand-in engines only (`docs/spikes/s6-viewer-probe.md`); the rows below are the real webviews:

- [ ] macOS, Windows and Linux: `hostile.html` in the HTML viewer and as the notebook's HTML
  output (`zeta.ipynb`): the recording log stays empty, Peroun does not navigate, the styled
  paragraph and the `data:` image show.
- [ ] macOS, Windows and Linux: `iota.pdf` renders with selectable text; `kappa-jbig2.pdf` and
  `lambda-jpx.pdf` show their images; `mu-hostile.pdf` records nothing. In the web inspector,
  note whether the PDF worker loaded or the library fell back to its in-page worker ("Setting up
  fake worker" in the console), and whether the worker's requests carry a CSP (Tauri sends the
  CSP only with HTML, so the probe expects none).
- [ ] macOS, Windows and Linux: open a 1, 16 and 64 MB file through `viewer_bytes` (an image or
  a PDF made for the check); write down the time until it shows and the webview process's peak
  memory (Activity Monitor, Task Manager or `ps`).
- [ ] macOS, Windows and Linux: each `nu.*` image opens in the image viewer, or says "This image
  type cannot be shown here"; write down which types each system shows (the probe's Chromium
  showed all but TIFF and HEIC, its WebKit all eleven). `hostile.svg` shows as an image and
  records nothing.
- [ ] macOS, Windows and Linux: a 1 MB TypeScript file in the code viewer highlights (the probe
  took 0.1 s off the main thread); with the worker blocked or broken the lines stay plain.
- [ ] macOS: Quick preview of `eta.docx`, `theta.pptx`, `gamma.xlsx` and `iota.pdf`: the panel
  shows each; write down whether it comes to the front; closing the panel ends the child; a second
  preview while one is open replaces it; quitting Peroun closes an open panel.

Viewers (0.7.0), on macOS, Windows and Linux, in a release build; the fixtures are in
`fixtures/viewers/`:

- [ ] A chat file link opens the viewer at its line; ⌘-click or Ctrl-click opens the default app;
  with Settings → Sessions → "Open file links in Peroun" off, a plain click opens the default app.
- [ ] Open each fixture kind: code, CSV, `.xlsx`, an image, PDF, Markdown, HTML, a notebook, DOCX
  and PPTX. A `.parquet`, `.xls`, `.xlsb` or `.ods` file offers the default app.
- [ ] Let the agent edit a file open in a viewer: the view reloads with its changes and keeps its
  line; a viewer in a hidden tab reloads when its tab is shown.
- [ ] Switch the code viewer's modes: changes in place, Show diff inline and side by side, Hide
  removed lines, Previous and Next change.
- [ ] Sort and find in a CSV of a million rows or more, while it counts and after; select a cell
  and Copy row.
- [ ] Zoom an image and a PDF; in the PDF, jump to a page and find, by the Find button and by ⌘F
  or Ctrl+F.
- [ ] `hostile.html` in the HTML viewer, with `node fixtures/viewers/recording-server.mjs 47801
  <log>` running and the system's own webview: the log stays empty and Peroun does not navigate.
- [ ] macOS: Quick preview from the header and with ⌘Y; a second preview replaces the first.
- [ ] File → Open File…, and ⌘O or Ctrl+O: the picked file opens in the focused pane.
- [ ] The system's screen reader on the table grid (a cell is read with its row and column, and
  the cell bar) and on the code view (lines, and the find count).
- [ ] `nu.tiff` and `nu.heic`: write down where each shows and where it says "This image type
  cannot be shown here".
- [ ] A PDF of more than 15,000 pages: scroll from the top to the end and back with momentum; the
  view does not jump, stall or flash an empty page.
- [ ] Open 256 files in viewer tabs: the next open says "Too many files are open; close some
  tabs"; close one and it opens. Reload the UI (Cmd+R or Ctrl+R): the viewer tabs close, and 256
  files open again without that line.
- [ ] About Peroun shows 0.7.0.

Editor probe (P5-S1, before the Plan 5 lanes), in a release build on each system unless a row
names one; the fixtures are in `fixtures/editor/`. P5-S1 ran the stand-ins headlessly
(`docs/spikes/s7-editor-probe.md`); these rows are the real webviews and windows:

- [ ] Edit menu Undo and Redo in an editor reach its history: one step each, and one step per ⌘Z
  or Ctrl+Z press, never two (macOS's menu item and the editor's key both see the press).
- [ ] Composition: a Japanese input method types and commits in the editor, the candidate window
  sits at the cursor, and Escape cancels it; dead keys (macOS Option+E then E, a Linux compose
  key, a Windows US-International ´ then e) type é. On macOS Option+I then I types î.
- [ ] The system's screen reader on the editor (a text box named "<name> editor"; lines and the
  selection are read) and on the file tree (a tree; folders read as expanded or collapsed).
- [ ] A file of 10 MiB, one of 10 MiB in one line and one of ten 1 MB lines: each opens for
  editing without a stall; scrolling and typing at the end stay smooth, wrapped and not.
- [ ] macOS: ⌘Q and the app menu's Quit with unsaved text ask first; the Dock's Quit and logging
  out end the app without asking (the known limit). The window's close button asks first.
- [ ] Windows and Linux: File → Quit, Alt+F4 and the window's close button with unsaved text ask
  first.
- [ ] Reload the UI (Cmd+R or Ctrl+R) with unsaved text, then quit: the app exits at once.
- [ ] macOS with two input sources: Ctrl+Space switches the input source; completion still opens
  as one types.
- [ ] Linux (GNOME, KDE and a window manager that moves windows with Alt and the mouse):
  Alt-click adds a cursor or is taken by the window manager; write down which; Ctrl+Alt with the
  up and down arrows adds cursors from the keyboard.
- [ ] Windows: Ctrl+Alt with an arrow adds a cursor and does not rotate the screen.
- [ ] Windows: saving a file another program holds open without delete sharing says "The file is
  in use by another program" after the retries; a file with the read-only attribute says "The file
  is read-only"; saving one name of a hard-linked file replaces that name and leaves the other with
  the old bytes (write down what happens).
- [ ] Each language server of Settings → Language servers (installed by `cargo xtask lsp
  --install`) starts after "Turn on", underlines the sample's error and goes to its definition;
  after quitting, no server process is left.

Editor (0.8.0), on macOS, Windows and Linux, in a release build; the fixtures are in
`fixtures/editor/`:

- [ ] Edit and save a file while an agent edits another file in the same folder: both changes
  stay, the status strip says "The agent is working in this folder" during the turn, and the
  file tree and the Changes view show both after the turn.
- [ ] Let the agent change the file being edited: without unsaved text the editor reloads, keeps
  the line and says "Reloaded: the file changed on disk"; with unsaved text nothing reloads, the
  bar offers "Show changes", "Reload" and "Keep mine", and each does what it says.
- [ ] ⌘S or Ctrl+S saves once per press, from the key and from File → Save; File → Save All
  (⌥⌘S on macOS) saves every editor; ⌘W or Ctrl+W on a tab with unsaved text asks "Save changes
  to <name>?"; closing the window and ⌘Q (Alt+F4 on Windows and Linux) with unsaved text in
  three files ask once for all of them; Cancel keeps everything open.
- [ ] Composition: a Japanese input method types and commits in the editor and in quick open,
  where Enter during composition does not open a file; dead keys type é and î.
- [ ] Edit → Undo and Edit → Redo from the menu reach the editor's history, one step each.
- [ ] The system's screen reader on the editor (its name, lines, the selection, the status
  strip), the file tree (a tree; folders expanded or collapsed; the git mark and "not saved" in
  each name) and quick open (a combobox; the match count is read).
- [ ] Windows: save over a file another program holds open: after the retries the editor says
  "The file is in use by another program" and the file keeps its old bytes; close the other
  program and save again.
- [ ] A file with CRLF line ends saves with CRLF (the status strip says "CRLF"); a file with mixed
  line ends asks "This file mixes line ends. Save with LF or CRLF?" at its first save and writes
  the choice.
- [ ] Each installed language server (`cargo xtask lsp --install all` puts them in
  `target/lsp-servers/`): on the first file of a folder the consent bar names the program; after
  "Turn on" the sample shows its diagnostic with an underline and a gutter mark, a hover with
  Markdown, completion as one types, and go to definition, also into a library file outside the
  folder, which opens read-only; "Not now" starts nothing until the window closes; Settings →
  Language servers → "Turn off" stops the folder's servers.
- [ ] Settings → Language servers → "Choose program…" opens the system's file dialog; the chosen
  program shows with its path and starts for that language; "Use the default" clears it.
- [ ] The first notification and the dock or taskbar badge still arrive now that their code loads
  on first use; ⌘Q right after start, with nothing unsaved, quits at once.
- [ ] A fresh start in the release build requests none of the editor's chunks until a tab enters
  edit mode or the Files, Search or quick open views are opened (the web inspector's network
  list).
- [ ] Every row of "Editor probe (P5-S1)" above, again on 0.8.0.
- [ ] About Peroun shows 0.8.0.

Other providers probe (P6-S1, before the Plan 6 lanes), in a release build on each system unless a
row names one. P6-S1 ran the stand-ins headlessly (`docs/spikes/s8-acp-probe.md`); these rows need
the real app, its native dialogs and the owner's accounts:

- [ ] The consent dialog on macOS, Windows and Linux: the wording word for word as the spec's
  Section 2 says, with the "Program:" line and, for a chosen program, the "Started as:" line;
  write down which button has the focus; Tab reaches both buttons, Enter and Escape answer as
  their buttons say, and nothing in the webview can answer it.
- [ ] The custom agent dialog shows the command line word for word (an empty argument and one
  with a space in double quotes) and, for an argument that looks like a secret, the warning.
- [ ] "Choose program…" and "Add agent…" open the system's own file dialog; cancelling changes
  nothing.
- [ ] A real turn by the owner with each table program installed on the owner's machine, on the
  owner's accounts: sign in through the sign-in card or the agent's own command, then a prompt
  with an image, a tool call with a diff, a permission, an interrupt, a mode and a model switch,
  the Options menu; then "Read sessions" and resume one. After quitting, no agent process is
  left. Write down which programs ran.
- [ ] Windows: an agent installed with `npm` (a `.cmd`) starts, answers and ends with its session;
  Task Manager shows no `node` of it left; one under a folder whose name holds `&` is refused with
  the line about choosing its `.exe`.
- [ ] Peroun started from Finder or the Dock, the Start menu and a Linux desktop launcher (not
  from a terminal) runs an agent that needs a variable exported only in the shell profile, and the
  agent sees it.
- [ ] Two sessions of `opencode acp` at once (P6-S1 saw it listen on `127.0.0.1:4096`): write down
  whether the second opens and runs.

Other agents (0.9.0), on macOS, Windows and Linux, in a release build, with the table programs
the owner installed and signed in to on the owner's own accounts; write down which programs ran:

- [ ] Each installed table program's first start shows the consent dialog with its command, the
  "Program:" line and, for a chosen program, "Started as:"; "Cancel" starts nothing and says "The
  agent was not started"; "Start" starts it, and a second start of the same program asks nothing.
- [ ] A session of each: a prompt streams its reply and thoughts, the status strip and the tab's
  tooltip name the agent's command, and the sidebar row carries its badge.
- [ ] A tool call with a diff shows its file link and diff; a plan shows its entries with their
  statuses as text.
- [ ] A permission answered with "Allow once", "Allow always" and "Deny", each in its own turn,
  does what it says; a request without a one-time option shows no "Allow once".
- [ ] Interrupt a running turn: the turn ends as stopped; an agent that does not stop within 10 s
  is ended with "The agent did not stop; it was ended".
- [ ] Change the mode from the composer (and with Shift+Tab) and the model or another option from
  the options menu: the next turn uses them and the menus show the agent's current values.
- [ ] Close the tab: no process of the agent is left (the system's process list: `ps`, or Task
  Manager on Windows; the agent's command and any `node` it started).
- [ ] An agent that asks to sign in: through "Sign in" on the sign-in card, the agent's own page
  opens and the session goes on after it; for a method that runs in a terminal, run the agent's
  own command in a terminal, then "Try again".
- [ ] Settings → Agents → "Read sessions" for an agent that lists them: its sessions appear in the
  sidebar under their folders with its badge and are found by title; "Resume" on one starts the
  agent and replays it into the chat; "Resume" again focuses that tab.
- [ ] "Add agent…" with an argument that holds a space: the dialog shows it in double quotes, the
  agent starts with it as one argument, and Edit then Save keeps it; write down what Edit makes of
  an argument that holds a double quote (the known limit: it is rebuilt from the shown line).
- [ ] Two agents running in two tabs, then quit Peroun: no process of either is left.
- [ ] Every row of "Other providers probe (P6-S1)" above, again on 0.9.0: the consent dialog's
  wording, focus and keys, the custom agent and file dialogs, the `.cmd` agent on Windows, the
  launcher-started environment and two `opencode acp` sessions at once.
- [ ] About Peroun shows 0.9.0.

Process trees and release files (0.10.0), in a release build. On Windows, with Task Manager's
Details tab open:

- [ ] Quit Peroun with a terminal tab running `ping -t 127.0.0.1` and an agent session mid-turn:
  Task Manager shows neither the ping nor any process of the agent left.
- [ ] A tab whose shell ran `start /b ping -t 127.0.0.1` and then `exit`, then closed: the ping is
  gone.
- [ ] An agent that exits by itself and leaves a child running: the child is gone at quit.
- [ ] A program a tab starts in a window (for example `notepad`) ends with the tab.
- [ ] In a tab running Git Bash, `git status` and `node -v` work while the tab's job exists.
- [ ] An agent's shell tool (Git Bash on Windows) runs a command while the sidecar's job exists.

Anywhere:

- [ ] `gh attestation verify <file> --repo MrArnon/peroun` on a downloaded release file names the
  release workflow run that built it.
- [ ] The arm64 `.deb` installs on an arm64 Linux machine and Peroun starts.
- [ ] Once the owner has published the apt repository, its README lines install Peroun on Debian
  or Ubuntu, and `apt policy peroun` shows the newest version.

Agent configuration probe (P8-S1, before the Plan 8 lanes), in a release build on each system
unless a row names one. P8-S1 ran the agent headlessly with a temporary home and a fake model
service (`docs/spikes/s9-config-probe.md`); these rows need the real app, its native dialogs and
the owner's own configuration:

- [ ] The native code confirmation on macOS, Windows and Linux, for each of: a settings save that
  adds a hook command, an `env` loader variable (`NODE_OPTIONS`), an allow rule, a removed deny
  rule, a secret-looking value, and a hook test-run: the wording word for word, the exact text
  never masked, which button has the focus, Tab reaches both buttons, Enter and Escape answer as
  the spec says.
- [ ] A code change of `MAX_CONFIRM_CHARS` characters in `MAX_CONFIRM_LINES` lines: each system's
  dialog shows it whole (write down any system that cuts it or adds a scroll bar).
- [ ] The folder dialog for an extra folder (`permissions.additionalDirectories`): it opens on
  each system, Cancel adds nothing, a chosen folder appears in the form.
- [ ] A real hook test-run by the owner: a hook of the owner's own on a real event, its output,
  exit code and time as the panel shows them; on Windows, the shell it ran through (or the line
  "Test runs are not available on Windows yet" if P8-S1's runner test has not reported).
- [ ] "Restart session" on a real session after a change: a deny rule added (applies before the
  restart), a `CLAUDE.md` edit (applies after it), a `model` change (the notice says new sessions
  use it; the restarted session keeps its model).
- [ ] A settings file kept in a dotfiles folder and linked into the config directory: it shows
  read-only with the line that it links outside the agent's folders.

Agent configuration follow-up probe (P8-S2, before the Plan 8b lanes), in a release build of
0.12.0 on each system unless a row names one. P8-S2 ran the agent headlessly with a temporary home
and the fake model service (`docs/spikes/s11-config-follow-up-probe.md`); these rows need the real
app, its native dialogs and real programs:

- [ ] Windows: a test-run of a hook with no `shell` (Git's `bash.exe`) and of one with `shell:
  "powershell"` (`pwsh.exe`): the native confirmation's "Shell:" line names each program by its
  full path, the result names it by its label, and `exit 2` answers that the agent would block.
- [ ] macOS or Linux with a real `pwsh` installed by the owner: a `shell: "powershell"` hook's
  test-run runs `pwsh` with `-NoProfile -NonInteractive -ExecutionPolicy Bypass -Command`; without
  `pwsh` or `powershell` the panel says the shell was not found.
- [ ] "Move to a connection profile" on an `ANTHROPIC_API_KEY` entry: the profile appears in
  Connection profiles, a session started with it works, the settings file and its backups no
  longer hold the key.
- [ ] With a session open in a project, `CLAUDE.md` edited in another editor: within about 15 s
  the session's chat shows the outside-change notice naming instructions; a `keybindings.json`
  change shows none (it applies at once).
- [ ] The "Other agents" tab on a machine where some of those agents are installed and configured:
  their files listed with sizes, a selected file's text masked, sign-in files never listed.

Agent configuration (0.11.0), in a release build on macOS, Windows and Linux, on a real project
with the owner's own configuration. The read-only rows come first; every change is undone before
the next system:

- [ ] "Agent configuration" in the activity bar with the project chosen: the Settings tab lists
  the five levels with their files, the winning value of each setting at the level that sets it,
  and the environment values that look secret shown hidden; "Everywhere" shows the managed and
  user levels only.
- [ ] The Hooks and Files tabs list the owner's hooks by event and level and every instructions,
  agent, command, skill and output style file at its level; a managed item is read-only.
- [ ] One form change (for example a permission rule at the project level): "Review" shows the
  diff and what it reaches, "Save" writes it, the file keeps its other text and order, and
  "Backups" then "Review restore" brings the old file back.
- [ ] "Add hook" at the project level: the native confirmation's wording word for word, the
  command shown whole, which button has the focus, Tab reaches both, Enter and Escape answer as
  the spec says; "Cancel" writes nothing.
- [ ] That hook turned off and on again: off, it leaves the settings file and shows as off; on,
  it is back in its group with its matcher.
- [ ] "Test run" on that hook with its sample: the native confirmation, then the exit code, the
  time, both outputs and what the agent would do; a command that sleeps past its `timeout` shows
  "Stopped at the time limit". On Windows the panel says "Test runs are not available on Windows
  yet".
- [ ] A `CLAUDE.md` edited in an editor tab: the save opens the review with the diff, "Save"
  writes it and "Cancel" leaves the file as it was.
- [ ] With a session open in the project, a saved change shows the restart notice in its chat;
  "Restart session" (from the notice, and from the session menu) restarts it and the change
  applies.
- [ ] A settings file kept in a dotfiles folder and linked into the config directory: shown
  read-only, its forms and hooks offer no change.
- [ ] Every row of "Agent configuration probe (P8-S1)" above, again on 0.11.0.
- [ ] About Peroun shows 0.11.0.

Agent configuration follow-up (0.12.0), in a release build on macOS, Windows and Linux, on a real
project with the owner's own configuration and plugins. The read-only rows come first; every
change is undone before the next system:

- [ ] Plugin rows with the owner's real plugins, read-only checks first: the Files tab lists each
  loaded plugin's agents, commands and skills after the levels' rows, marked "From plugin `<id>`"
  under the names the agent offers (`<plugin>:<name>`), with no Delete or Backups; the Hooks tab
  lists its hooks in their events with no switch, Edit, Remove or Test run; a plugin item opens in
  the editor read-only with "Part of plugin `<id>`"; a plugin turned off in the Plugins view
  leaves the tab after Refresh. Write down any plugin whose items are missing or named otherwise
  than the agent offers them.
- [ ] A skill with other files: its row expands to them, a script opens in the editor, and a saved
  change shows the review, writes with a backup and asks no native confirmation.
- [ ] An instruction file with imports: its row expands to them with their `@…` specs; a missing
  one says "Not found; the agent skips it", a repeated one "Already imported", and one outside the
  agent's folders says "Outside the agent's folders; open it from the file tree" and does not open
  from the view.
- [ ] The Other agents tab on a machine where some of those agents are installed and configured:
  each agent by its program, its files with sizes or "Not present", a selected file's text with
  its secret-looking values hidden, no sign-in file listed; afterwards every listed file has the
  size and modification time it had before (nothing written).
- [ ] Windows: a hook's test-run through `bash.exe` and one with `shell: "powershell"` through
  `pwsh.exe`: the native confirmation's "Shell:" line names each program by its full path, the
  result names it by its label, `exit 2` answers that the agent would block, and no scratch
  folder is left under the app's cache folder.
- [ ] A session sample from a real session: with a session open in the project that has run a
  tool, the test-run panel's "Sample" offers it beside "Recorded"; choosing it fills the sample
  with that call's input, `cwd` and `transcript_path` still in the scratch folder, and the run
  answers as the hook did in the session.
- [ ] A key moved to a profile: "Move to a connection profile" on an `ANTHROPIC_API_KEY` entry at
  the user level, a profile name, "Review" with the warning, "Save": the profile appears in
  Connection profiles, a session started with that profile works, and neither the settings file
  nor its backups hold the key.
- [ ] An outside edit: with a session open in the project, `CLAUDE.md` changed and saved in another
  editor: within about 15 s the session's chat shows one outside-change notice naming
  instructions, and a session open in another folder shows none; a change saved from Peroun shows
  only its own notice.
- [ ] A deleted file restored after a restart: a project command deleted from the Files tab, Peroun
  quit and started again, "Deleted files…" lists it with its backup, and "Review restore" then
  "Save" brings it back.
- [ ] Every row of "Agent configuration follow-up probe (P8-S2)" above, again on 0.12.0.
- [ ] About Peroun shows 0.12.0.

Release 1.0 (1.0.0): one list for everything since 0.12.0, since Plan 4b and Plan 9 release
together. In a release build on macOS, Windows and Linux unless a row names one system, on a real
project with the owner's own files, sessions and plugins. The first part is Plan 4b's rows, the
second Plan 9's, and "About Peroun shows 1.0.0" ends it once. Read-only rows come first in each
part; every change is undone before the next system.

Viewers follow-up (1.0.0). P4-S2 ran its checks headlessly
(`docs/spikes/s10-viewers-follow-up-probe.md`) and the lanes with synthetic files; these rows need
a real desktop and window. P4-S2's four E10 rows and the two carried from Plan 4b's merge (the
query tool's lockdown run and the early tab drag) are among them:

- [ ] Comments from a real diff: in a code file an agent just changed, a comment on one line, one
  on a range (Shift+click in the gutter) and one on removed lines, in the file view, the inline
  diff and the side-by-side diff. "Send to session ▾" lists the open sessions working in that
  folder, the tab's own first; choosing one puts the review text into its message box (after a
  blank line when it holds text) and focuses it, and nothing is sent. Send it by hand: the agent
  reads the `@path#L12-14` ranges and the quoted lines. With no session in the folder the menu
  says "No open session works in this folder" and Copy puts the same text on the clipboard;
  closing a tab with comments asks "Discard 3 comments?" with Cancel focused.
- [ ] A reject and its undo on a file the agent just wrote, with three changes or more: Accept on
  one shows "2 of 5 accepted" (or its counts) and "Undo accept"; Reject on the middle one takes
  only that change back to the last commit (`git diff` shows the others unchanged), keeps the
  file's encoding and line ends, and the view reloads with "Change rejected"; Undo brings the
  file back byte for byte. Reject is off with its line while an agent turn runs in that folder
  and while the tab has unsaved edits; a reject in a configuration file asks the configuration
  view's native confirmation when the change needs one.
- [ ] A filter and a query on a large CSV (a million rows or more) with the owner's installed
  query tool: "Filter" opens the filter row, two conditions show "1,234 of 12,345 rows" (with the
  file's counts), sort and find work inside the filtered rows, and the row numbers are the file's.
  Settings → Viewers names the tool, its version and its path; "SQL" opens the bar with "Runs
  your query tool, `duckdb`, on this file", Run shows the result and "cut at 10,000" past that,
  Stop ends a long query, a line starting with a dot is refused, and "Back to the file" brings the
  grid back. On a machine without the tool, Settings says "No query tool found" and the table has
  no SQL bar.
- [ ] Choosing the query tool in Settings with the system's file dialog (P4-S2 E10): the dialog
  lets an executable be picked (and on macOS a program inside a folder such as
  `/opt/homebrew/bin`); write down the path it answers; "Use found" goes back to the tool on the
  login shell's `PATH`.
- [ ] macOS: the query tool's lockdown with the real program, which P4-T25 could not run (carried
  from the merge). Put the tool's 2.0.1 release (`duckdb-cli-osx-arm64.tar.gz`) in
  `/tmp/peroun-t25-tool/bin/` and check its SHA-256 against the
  [spike's downloads](../spikes/s10-viewers-follow-up-probe.md#downloads); build the test with
  `cargo test -p peroun --test viewer_query --no-run`, which prints the test program's path; then
  run, with that path in place of `<test program>`:

  ```sh
  mkdir -p /tmp/peroun-t25-home
  env -i PATH=/usr/bin:/bin HOME=/tmp/peroun-t25-home TMPDIR=/tmp/peroun-t25-home \
    PEROUN_QUERY_TOOL=/tmp/peroun-t25-tool/bin/duckdb \
    <test program> --ignored --exact real_query_tool_lockdown
  ```

  It passes; write down its output.
- [ ] A Parquet, an `.xls`, an `.xlsb` and an `.ods` file of the owner's: each opens as a table
  with "Read in a separate process", its sheets switch, sort, find and the filter row work, and
  the Parquet file takes SQL. The system's process list shows one `peroun-reader` per open file
  and none five minutes after the tabs close; a fifth such file open at once closes the oldest
  reader, whose tab says "Closed to make room; Reload".
- [ ] An HTML page with its stylesheet, images and a font beside it: it shows with them and "N
  files loaded"; "Without its files" shows it as 0.12.0 did and "With its files" turns them back
  on; its own inline styles apply; a reference outside the folder is listed as not loaded in the
  tooltip, and no script runs.
- [ ] A real deck as slides: each slide drawn to scale with its text, pictures, tables and
  background, compared with the deck in its own program; "Slides" and "Outline" switch, "Fit
  slide" shows one whole, and a chart shows as "Chart not shown".
- [ ] A notebook with widgets and a coloured traceback: the widgets as still controls with "Saved
  state; not interactive", and the traceback's and stream output's colours readable in light and
  dark.
- [ ] A PDF with an outline and one with Japanese text: "Outline" opens the tree, a click or Enter
  moves to the item's page, and an item that links outside the document is inert with its address
  as a tooltip; the Japanese text renders.
- [ ] Windows, with the system's own preview handlers and an office suite installed: "Show a
  preview from the system" on a word-processor document, a deck, a PDF and a video draws a still
  image with "A still preview drawn by the system"; a type with no thumbnail handler and a `.lnk`
  shortcut say "The system has no preview for this file". Write down which show, which stay
  without a preview, and whether any needs the network or a cloud file's download; a file kept
  only in the cloud gets no preview and is not downloaded.
- [ ] Linux, on a desktop with the file manager's previewer installed: the bus lists
  `org.gnome.NautilusPreviewer` (`gdbus call --session --dest org.freedesktop.DBus --object-path
  /org/freedesktop/DBus --method org.freedesktop.DBus.ListActivatableNames`), and the header's
  "Quick preview" opens a file whose name holds a space and `#`; write down whether the window
  comes to the front and whether a second preview replaces it. On a desktop without the previewer
  the button is absent.
- [ ] Dropping files from the system's file manager: one file, three files, eleven files and a
  folder onto a pane, and onto each pane of a split: the pane shows "Drop to open", each file opens
  in a tab of that pane, eleven show "10 of 11 files opened", and a folder says "Folders open from
  the sidebar"; the same files dropped on a message box attach as before. A dropped HTML file shows
  without the files beside it (a dropped file is its own root). Write down what the webview
  reports for each drop (paths, position) and whether a folder arrives as a path.
- [ ] Drag a tab to another pane at once after launch, before the first drag's code has loaded
  (carried from the merge): the drag is ignored and nothing breaks, and the next drag moves the
  tab.

Plan 9's rows, from P9-S1 E9 (`docs/spikes/s12-release-1-0-probe.md`) and the lanes' reports:

- [ ] A new session in a folder whose start hooks take seconds (a `SessionStart` hook that sleeps
  6 s, and one that sleeps 40 s): the mode, model and effort pills show at once ("Model (last
  known list)" in the model's tooltip, "Default" on the mode pill), "Starting the agent…" shows
  after a second, a mode, model and effort picked before the agent answers show at once with
  "Applies when the agent is ready" and apply when it does, and a message sent right after a mode
  pick runs in that mode (the chat's first turn shows the picked mode).
- [ ] The same with a tool server that never answers: the pills answer at once, and the first turn
  waits about 30 s; write down what the chat shows meanwhile.
- [ ] Slash commands of the owner's plugins: `/` then a plugin command's own name, a part of it and
  a skill's name each list it; Tab accepts the full `<plugin>:<name>`.
- [ ] Two panes of different widths with a pill's menu open: both message boxes have one toolbar
  row, a long pill value ends in an ellipsis with the full name in its tooltip, and the menu shows
  whole.
- [ ] The editor's text and find bar in the real app, in light and dark: text right of the gutter;
  the find bar in the app's look with its two rows in edit mode, the Aa, ab and .* toggles, the
  previous and next buttons and the count ("3 of 12"); Mod+F, Enter, Shift+Enter, Escape.
- [ ] Styles made at run time apply in the real app: the tasks panel, a DOCX file and a terminal
  tab look as in the demo; buttons and fields across the app (the past session view's "Open in
  terminal" and "Continue in chat" among them) have the app's border and shape, in light and dark,
  and none keeps the system's own look.
- [ ] The tasks bar with a real subagent, a background shell command, a monitor and a workflow:
  each a chip of its kind, times ticking, "N finished" after one ends, the panel opening at the
  chip's row; in light and dark, chips cut with an ellipsis and never wrap in a narrow pane, and a
  focused row shows the focus ring.
- [ ] macOS: a PDF and a spreadsheet from Finder's "Open With" → Peroun, with Peroun closed and
  running; `open -a Peroun <file>` with Peroun closed (cold launch) and running (warm: the system
  sends an open event, no second launch); several files at once; a name with a space and a
  non-ASCII letter. Each opens in the focused pane as its own root; a folder gives the notice.
  With Peroun running and minimized, the window comes forward with the file open. Write down any
  launch argument that starts with `-psn_`.
- [ ] Windows and Linux: a second launch with a file argument (`Peroun.exe <file>`, the desktop
  file's "Open with"), with Peroun running: the file opens in the running window.
- [ ] After installing on Windows (both installers) and Linux (deb, rpm, AppImage): a `.json` and a
  `.pdf` file keep their default app; Peroun is listed under "Open with" (Windows, the MSI install
  too, where only the type's "Open with" list names it) and "Open with other application"
  (Linux); after uninstalling on Windows, Peroun leaves "Open with" and the defaults are
  unchanged.
- [ ] "Open with…" from a chat link, the tree and the viewer header on macOS (the picker starts in
  Applications and lists applications as files; a chosen app opens the file) and Windows (the
  system's dialog in front of Peroun and modal); a program or a shortcut is refused with "Peroun
  does not open programs; use Show in folder"; Cancel does nothing.
- [ ] The link menu from the keyboard: on a focused chat file link, the context-menu key and
  Shift+F10 each open the menu once, below the link, as a right-click opens it at the pointer;
  Escape closes it and focus goes back to the link.
- [ ] Notifications: with Peroun behind, a session that needs you shows a banner (macOS, Windows,
  Linux); with Peroun in front and the in-front switch off, nothing from the system and no notice;
  with it on, the in-window notice at the top right with "Show", in light and dark (and on Windows
  and Linux the system's too); the test button's countdown, switching to another app before it
  ends, shows a banner; the result line reads "Handed to the system" on macOS.
- [ ] Dividers in a narrow window: two to four panes, a drag stops at the minimum, also across an
  editor or a PDF and HTML viewer, keys move the line, a focused divider's line widens, the hover
  colour shows, double-click makes two panes equal, the sizes come back after a restart.
- [ ] Tree drags on macOS and Windows: the label beside the pointer says what the drop does; a file
  onto a message box attaches it, with Shift inserts the mention, onto a pane opens it there, also
  onto a pane showing a PDF or an HTML file; a folder onto a pane says "Folders do not open here";
  Escape cancels; a drag over an HTML preview or a notebook output still ends where released.
- [ ] Nested repositories: a folder of repositories that is itself a repository shows each nested
  repository's own marks when expanded, its row the branch icon, and a file in it compares with its
  own repository ("Not committed yet" for a new file).
- [ ] About Peroun shows 1.0.0.

Release 1.1 (1.1.0): one list for everything since 1.0.0, from P10-S1 E9
(`docs/spikes/s13-release-1-1-probe.md`) and the lanes' reports. In a release build on macOS,
Windows and Linux unless a row names one system, on a real project with the owner's own files,
sessions, hooks, plugins and sign-ins. The rows for every system come first, then each system's
own; read-only rows first in each part; every change is undone before the next system, and
"About Peroun shows 1.1.0" ends the list once.

On every system:

- [ ] Commit and push from the Changes view with the owner's own hooks and credential helper (the
  macOS keychain, the Windows credential manager, the desktop's keyring on Linux): a failing hook
  is named with its output, a passing commit lands, the push asks nothing and succeeds; a push to
  a remote that needs a sign-in shows the sign-in line and "Open a terminal here"; a pull that
  fast-forwards, and one that cannot says so; switching branches, a remote's branch too, and over
  local changes git's own lines; "Commit and push" and Amend once each.
- [ ] A slow `pre-commit` hook (one that sleeps 60 s): "Committing…" and "Stop" show after two
  seconds, Stop ends git, the hook and the hook's child, and no `index.lock` stays. A commit that
  git signs with a key asking a passphrase fails with "Git could not sign the commit; sign from a
  terminal".
- [ ] Stage, unstage and discard by file, by list and by hunk on a real change, by button, menu
  and key; a hunk discarded after the file changed on disk answers that it changed and does
  nothing.
- [ ] A discard and a delete: the native question first ("Cancel" first), then the item in the
  system's Trash, dragged back by hand on macOS (no "Put Back") and put back from the Trash on
  Windows and Linux; a link deleted from the tree is a link in the Trash, its target untouched; a
  folder with many items says how many it holds.
- [ ] New file, new folder, rename (F2), a case-only rename, a move by a drag onto a folder and by
  "Move to…" from the tree; a name that is there already, a `.git` folder and the agent's own
  configuration files are refused; the session's own folder is never moved or deleted, and a
  nested repository never deleted.
- [ ] A rename and a move of a file open with unsaved text: the tab follows with its text and
  undo; Save As (⇧⌘S or Ctrl+Shift+S, and File → Save As…) over an existing file asks to replace
  in the system's dialog, and the tab follows the new file.
- [ ] A terminal moved between panes and between tabs keeps its screen and its colours, types at
  once and fits the new pane; the same after a theme switch, and after moving it back more than
  ten seconds later.
- [ ] A file dropped from the system's file manager on a terminal in each shell (zsh or bash and
  fish; PowerShell and cmd tabs on Windows) types the quoted path where the pointer is, a name
  with a space and a non-ASCII letter included; a tree row dragged on a terminal reads "Insert
  path"; a drop on a pane beside it opens there; a drop of more than 20 files names the rest. On
  a 2× display too, and a file dropped on a message box of the second pane: write down which box
  takes it.
- [ ] Sign in and out of another agent from Settings → Agents, and a terminal sign-in after the
  native question shows its command word for word; Cancel starts nothing.
- [ ] The default agent: Settings → Connections shows "Use my settings"' state; "Sign in…" with
  each choice (subscription, the developer console, an organization's sign-in) opens the system's
  browser at the sign-in page and the connection works after it; "Sign out" signs it out. A
  "Subscription account" connection signs in by itself and the owner's own sign-in stays as it
  was; deleting it signs it out and its folder goes to the Trash; "Make default" moves the mark
  and New session starts on it. A first run with nobody signed in offers the sign-in in place of
  the error and sends the first message after it.
- [ ] Plan limits on a real subscription after a reply: the line beside the message box shows
  the limit with the least left and its reset, the list shows every window, a warning in words and
  colour near a limit; a connection with a key reads "Usage-based: no plan limit"; Connections
  shows each connection's last values.
- [ ] The plugins marker with a plugin's server that fails in two sessions: the tooltip names it
  with "failed in 2 sessions", a click opens the MCP tab with "Problems in open sessions", and
  after a reconnect it clears for every open session.
- [ ] An agent in a terminal tab, with "Also notify for agent sessions in terminals" on (the
  entries, the file and its backup shown before anything is written): waiting for a permission and
  finishing a turn mark the tab "Needs you" or "Finished", count in the status bar and notify,
  with Peroun in front and behind; Show opens the tab; turning the switch off removes only
  Peroun's two entries; "Also from other terminals" for a terminal outside Peroun.
- [ ] Four panes at 900×700: the pills and the message box fit one row, also in a tab filled
  while it was in the background; a paste of text and an image from a browser inserts both.
- [ ] The plan card: typed feedback goes with "Send and keep planning" and with Enter, and Enter
  while an input method composes does not send.
- [ ] "Show tool details unfolded" in Settings, and "Unfold all tool details" on a running turn
  with the button focused while rows arrive; a running task chip's stop button stops a real
  subagent.
- [ ] Slash commands of the owner's plugins found by a word of their descriptions; the model list
  shows as soon as the agent answers in a folder whose start hooks take seconds.
- [ ] A reply's file links: a labelled Markdown link to a file in another known folder, a bare
  `file://` address and a `~/` path each open the file, with the link menu; one outside every
  folder stays text with "(outside your folders)".
- [ ] The owner's own session list: sessions from temporary, removed and unopened folders sit in
  the collapsed "Other folders" group with their folders' names, a session started in a subfolder
  stays with its project, "Hide from the list", "Hide all" and "Show hidden sessions" work and
  nothing is deleted.

macOS:

- [ ] A delete and a discard go to the Trash with no automation prompt and no sound from the file
  manager; a folder on an external disk under `/Volumes/` that was removed lands in "Other
  folders".
- [ ] An account connection's sign-in makes its own keychain entry, named for its folder, and the
  owner's own entry keeps its date; sign out removes only the connection's.

Windows:

- [ ] A rename of a file another program holds open says it is in use; reserved names (`con`,
  `nul.txt`) and a short name that reaches a `.git` folder are refused.
- [ ] A drop on a cmd tab of a name holding `%` or `!` is refused with its line; a drop on a
  PowerShell tab of a name with a typographic quote is quoted.
- [ ] File links with `file:///C:/…` and forward slashes open; write down what a link written
  with backslashes does.
- [ ] Stop on a long push ends git and everything it started (the job object).

Linux:

- [ ] A delete on a second disk whose top folder the user cannot write goes to the home Trash (a
  link there is refused and stays); the file manager's restore puts items back.
- [ ] Terminal notifications with the helper reaching the core's socket, also with `TMPDIR` set
  differently in the shell that runs the agent: write down whether the notice arrives.

Last, once:

- [ ] About Peroun shows 1.1.0, and the release badge reads 1.1.0 once merged.

Release 1.1.1 (1.1.1): one list for everything since 1.1.0, from P11-S1
(`docs/spikes/s15-release-1-1-1-probe.md`, E3, E8, E9) and the lanes' reports. In a release build
on macOS, Windows and Linux unless a row names one system, with the owner's own default agent and
sign-ins; read-only rows first; every change is undone before the next system, and "About Peroun
shows 1.1.1" ends the list once.

On every system:

- [ ] "Use my settings" reads "Signed in" or "Not signed in" (never "Unknown") with the installed
  agent, also on the first launch after the agent updated itself.
- [ ] A real sign-in of the default agent from Settings: the browser's page says it is done, and
  Peroun's dialog closes on its own and the row reads "Signed in" with its kind.
- [ ] The code path with a real code: open "The page shows a code instead?", open the printed
  address, approve, press the page's Copy, then Paste in Peroun: the sign-in finishes; Paste in
  each system's webview either reads the clipboard or puts the focus in the field with its line.
- [ ] A second "Sign in…" (Settings and a session's card) while one waits shows the first, and no
  second page opens; "Start again" opens a new page and the old one no longer works.
- [ ] The terminal route: the guide shows beside the sign-in tab, quotes the agent's lines, names
  the printed address; a code pasted through the guide signs in; signing in elsewhere (Settings'
  own sign-in) closes the guide and ends the tab's waiting login.
- [ ] An MCP server's "Sign in" from its problem row: the agent's own login opens in a tab, and
  once it ends the row clears in every open session; a plugin's server opens the agent with the
  `/mcp` hint; a reconnect on focus never opens a browser page.
- [ ] The activity bar's right click and Shift+F10 open the checklist; a choice survives a restart
  and follows another window.
- [ ] "Open the page again" on a waiting sign-in opens a new page in the browser and reads "A new
  sign-in page opened; use that one."; the earlier page no longer signs in. A code the agent
  refuses shows the alert with "Start again", and "Start again" opens a new page.
- [ ] The guide in a window narrower than 1,100 px sits at the bottom right and leaves the
  terminal's "Paste code here if prompted >" line clear; in a wide window at the top right, a long
  code pasted at the terminal's own prompt stays readable. After the guide's "Start again", the
  ended sign-in tab closes and only the new one stays.
- [ ] "Subscription account (default agent)" and "Organization account, SSO (default agent)" in
  the connection form, with the hint naming the default agent's command; saving one starts no
  agent program (the system's process list shows none) and its row reads "Not signed in".
- [ ] A needs-sign-in server signed in with `/mcp` in a terminal tab instead: the problem row
  clears in Peroun after the window gets the focus again or "Check now", with no page opened;
  "Not checked yet" never shows under problem rows.
- [ ] The owner's own session list: "Hide all" on Other folders, then "Show all" under the list
  brings the whole group back collapsed with the focus on its heading; again with Settings'
  "Other folders" row and "Show"; a second window follows each.
- [ ] The activity bar: Settings' item is disabled with "Settings always stays"; Plugins and MCP
  unticked comes back with its marker while a server has a problem and hides again after the
  reconnect. Shift+F10 on a button, then untick that same button: write down where the focus goes.
- [ ] Where a fresh user account is at hand, with the agent installed and never run: the status
  bar reads "0 sessions" alone, the list shows "No sessions yet", and the first session started
  from a terminal shows up once indexed.

macOS:

- [ ] A sign-in whose save to the keychain waits on a system question (a locked keychain, or the
  question after the agent updated itself): write down what the dialog and the terminal show, and
  whether Peroun's dialog says the agent's "Couldn't log in:" line when it gives up.

Windows:

- [ ] A sign-in tab under the console host: the guide shows the address the tab prints, and a
  code sent from the guide reaches the agent's prompt as one line and signs in (the core's line
  end through the console).
- [ ] An account connection's sign-in keeps its credential in the connection's own folder, and
  the owner's own sign-in stays as it was.
- [ ] Signing in elsewhere while a sign-in tab waits, once with a `claude.exe` and once with a
  `claude.cmd` install: the tab's program exits, and no "Terminate batch job" question stays.
- [ ] With no browser open, Settings' "Sign in…": the browser stays open after Peroun's dialog
  closes.

Linux:

- [ ] A sign-in tab: the guide shows the address the tab prints, and a code sent from the guide
  signs in; an account connection's sign-in keeps its credential in its own folder
  (`.credentials.json`), and the owner's own sign-in stays as it was.
- [ ] With no browser open, Settings' "Sign in…": the browser stays open after Peroun's dialog
  closes.

Last, once:

- [ ] About Peroun shows 1.1.1, and the release badge reads 1.1.1 once merged.

Release 1.2.0 (1.2.0): one list for everything since 1.1.1, from the lanes' reports and P12-T05's
headless checks. In a release build on macOS, Windows and Linux, with the owner's own default
agent and sign-ins; read-only rows first; every change is undone before the next system, and
"About Peroun shows 1.2.0" ends the list once.

On every system:

- [ ] The activity bar's checklist (a right click on the bar, or Shift+F10 on a button): a tick
  beside each shown button, none beside a hidden one, the labels lined up; the tick still shows on
  the focused item and on the disabled Settings item, in light and dark.
- [ ] Settings in categories: fold and unfold a category by its heading, with the mouse and with
  Enter and Space; the focus stays on the heading. "Fold all" folds every category and reads
  "Unfold all"; a second window follows; after a restart the same categories are folded.
- [ ] A screen reader on a category's heading announces its name without the chevron, and its
  state (expanded or collapsed) when it is toggled; in a sign-in tab's guide it reads the ended
  line when the tab's program ends.
- [ ] A terminal sign-in of a connection signed in elsewhere first: the sign-in tab's program
  exits within a minute, and the guide closes.
- [ ] A code sent from the guide into a sign-in tab, then "Close": the row closes cleanly, with
  no error and no tab left waiting.
- [ ] Two windows pressing "Sign in" on the same MCP server's problem row at once: one sign-in tab
  opens, not two.
- [ ] A sign-in from Settings → Connections left waiting while Connections is folded and unfolded:
  the panel still waits, and finishing it signs in.

On macOS and Linux:

- [ ] Peroun opened from the Dock (macOS) or a desktop launcher (Linux), never from a terminal: in
  a repository whose pre-commit hook calls a tool installed only in a folder the login shell adds
  to PATH (a package manager's bin folder), a commit from Source Control runs the hook and
  succeeds; a terminal tab started from Peroun finds the same tool. Opened from a terminal, the
  terminal's PATH is kept.

Last, once:

- [ ] About Peroun shows 1.2.0, and the release badge reads 1.2.0 once merged.

Release 1.3.0 (1.3.0): one list for everything since 1.2.0, from the lanes' reports. In a release
build on macOS, Windows and Linux, with the owner's own default agent; read-only rows first; every
change is undone before the next system, and "About Peroun shows 1.3.0" ends the list once.

On every system:

- [ ] Tool rows in a narrow chat view (about 120 px): each name shows at least its first letters,
  the counts' tooltip holds them.
- [ ] Keep-awake through a long turn (at least twice the system's idle sleep time), "Keep the
  computer awake while sessions work" on and "Let the display sleep" on: the computer stays
  awake while the display may sleep; with "Let the display sleep" off (macOS and Windows), the
  display stays on too. The status bar's indicator names the working sessions and opens Settings
  at Sessions.
- [ ] The hold released within about 2 s after the turn ends: `pmset -g assertions` (macOS),
  `powercfg /requests` (Windows, in an administrator's terminal) and `systemd-inhibit --list`
  (Linux) list Peroun's hold (on macOS, `caffeinate`'s `PreventUserIdleSystemSleep`
  assertion) while the turn runs and not after.
- [ ] A closed lid still sleeps while a session works (unless a Mac is on power with an external
  display).
- [ ] The Node panel on a machine without Node.js: the start area and Settings → Agents show it,
  with the folders looked in and this system's install line; after installing Node.js, "Check
  again" closes it and a chat starts without a restart.
- [ ] Quitting with a working session (⌘Q or Ctrl+Q, the window's close, the menu's Quit): the
  dialog lists it, "Keep working" keeps Peroun open, "Quit" quits; with "Ask before quitting
  while sessions work" off, it quits at once.
- [ ] A crash during a turn (kill Peroun's process): after the restart the session's history row
  reads "Interrupted", and where it opens "Interrupted: Peroun stopped unexpectedly" with Resume,
  "Resume and continue" and Dismiss.
- [ ] A continue at a real reset: a turn that ends on a reached plan limit offers "Continue at";
  pressed, the message box's text goes out once at that time.
- [ ] A draft after a restart: an unsent message typed in a session is back in its box after
  Peroun quits and starts again, and its row shows the pencil.
- [ ] ⌘⇧J (macOS) or Ctrl+Shift+J goes to the next session that needs you, oldest first; on macOS
  ⌘⌥⇧J goes back.
- [ ] Each sound tick in Settings → Notifications ("Needs you", "Finished", "Failed"): on, its
  notification plays the system's sound; off, it is silent.
- [ ] A late second window's sign-in address: with a native sign-in already printing its address
  in one window, a second window's code part shows the same address.
- [ ] Logging out and shutting down with a working session: neither is held by Peroun (on Linux
  a desktop that closes windows at logout may be held; record it as a known limit if so).

On macOS:

- [ ] The Homebrew cask installs Node.js when it is missing.

On Windows:

- [ ] A Scoop and a winget install pull in Node.js.
- [ ] Ctrl+Shift+J with the webview's developer tools off (the app gets the key) and on.

On Linux:

- [ ] A `.deb` and an `.rpm` install recommend Node.js 22 or later.
- [ ] `kill -9` of Peroun while it holds, then `systemd-inhibit --list` lists no hold of
  Peroun's.

Last, once:

- [ ] About Peroun shows 1.3.0, and the release badge reads 1.3.0 once merged.

Release 1.3.1 (1.3.1): one list for everything since 1.3.0, from the task's manual checks. In a
release build on macOS and Linux, then Windows, with the owner's own default agent and a test
account the owner chooses for the two agent connections; every change is undone before the next
system, and "About Peroun shows 1.3.1" ends the list once.

On macOS and Linux:

- [ ] Add a `codex-acp` connection (with `codex` installed) and a `kimi` one, with a test account
  the owner chooses.
- [ ] Sign in to each through the guide; the status then reads signed in.
- [ ] A chat session on each runs in its connection's folder, and the owner's own agent setup is
  untouched.
- [ ] Sign out of each.
- [ ] Delete each: the folder is gone, and not in the Trash.
- [ ] No new keychain item for either agent; the sign-in file is in the connection's folder
  instead.

On Windows:

- [ ] The "Agent" select offers only own sign-ins, `codex-acp` and `kimi` among them.
- [ ] A stored folder connection shows the line "Connections for this agent are not available on
  this system" and deletes with no run.

On every system:

- [ ] The start area after "Check again" with Node.js installed.
- [ ] A resume refused while offline keeps the interrupted line.

Last, once:

- [ ] About Peroun shows 1.3.1.
