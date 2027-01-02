# Changelog

All notable changes to Peroun are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). Entries are assembled from
[changelog.d/](changelog.d/) fragments at release.

## [Unreleased]

## [1.3.0] - 2027-01-02

### Added

- When a turn stops at a plan limit, "Continue at" sends the message box's text (or "Continue.")
  a minute after the limit resets, once; "Cancel" puts the text back.
- Unsent messages are kept per session for 7 days, marked with a pencil in the session lists;
  Settings → Sessions has "Forget unsent drafts".
- Settings → Notifications has "Play a sound" for Needs you, Finished and Failed, using the
  system's own notification sound where the system supports it.
- Peroun keeps the computer from idle sleep while sessions work and lets it sleep again about
  2 seconds after the last one ends, with a status-bar icon that shows it and a setting to let
  the display sleep.
- ⌘⇧J (Ctrl+Shift+J elsewhere) opens the next session that needs you, oldest first, then
  the finished ones; ⌘⌥⇧J walks back on macOS.
- The macOS, Windows and Scoop packages install Node.js with Peroun, and the Linux packages
  recommend Node.js 22 or later.
- Peroun finds Node.js in the usual version managers' folders, even when they are set up only for
  interactive shells, and checks its version against the end of its security fixes.
- When Node.js is missing or too old, the start area and Settings show how to install it, with
  a button to check again.
- Quitting while sessions work, wait on you or have a continue queued asks first, after any
  unsaved files; turn it off in Settings → Sessions ("Ask before quitting while sessions work").
- A session that a quit or a crash cut off shows where it opens, with Resume, Resume and continue
  and Dismiss, and its row in the list reads "Interrupted" until then.

### Changed

- The chat header leaves out the last folder of its path when it repeats the session name, and
  shows the full name and path on hover.
- A very long PDF keeps its scroll height within the window's layout limit.
- Parquet files are read with a newer Parquet library, behind checks rebuilt for it; files
  whose columns nest more than 32 groups deep are refused.
- Settings starts with every category folded; folds you set in 1.2.0 stay, and Settings remembers
  the ones you unfold.
- Terminal notices add a hook entry that tells Peroun when a terminal session starts working;
  a set of entries applied by an older version shows as changed until it is applied again.

### Fixed

- Installing with the package manager's cask no longer prints a deprecation warning.
- Screen readers name the session list's group toggles without reading out their arrow.
- A sign-in code typed into a terminal tab before the tab is shown is zeroed once written, and its
  echo is dropped from the tab's held output.
- Tool names in a narrow chat view keep their first letters instead of shrinking to nothing.
- The login shell is read once at start and reused, and cancelling a Git step no longer waits for
  a slow login shell.
- A second window that joins a sign-in already waiting shows the printed sign-in address
  and its Copy button, instead of only the waiting line.

## [1.2.0] - 2026-12-31

### Added

- The activity bar's right-click menu shows a tick beside each shown button.
- Settings are grouped into categories that fold and unfold, with "Fold all"; the folds are
  remembered.

### Fixed

- Opened from the Dock, Finder or a desktop launcher, Peroun now starts git, its commit hooks and
  terminal programs with the PATH your login shell sets, so a hook that calls a tool installed
  outside the system folders no longer fails with "command not found".
- A sign-in code written into a terminal tab is no longer kept in Peroun's own read of the tab's
  output.
- A terminal tab signed in elsewhere is stopped only after its login has had time to finish.
- Asking twice for the same sign-in opens one terminal tab, for connections and for MCP servers.
- A hidden sign-in runs one status check at a time and counts its waits from each answer; a
  login that ends during a check that read signed out is checked once more.
- The terminal sign-in guide announces when the sign-in in the terminal ends without signing in.
- A refused "Show all" in the session list no longer shows its alert again after a later hide.
- After a code that could not be sent, the focus returns to the code field.
- After you sign in from a terminal tab, Peroun keeps checking the tab for up to a minute, so a
  late code prompt still ends; "Start again" is disabled from then on.
- A file link in a tool row now follows the tool's name instead of being drawn over it.
- A long tool name ends with an ellipsis before the row's status icon, and line counts such as
  "+182 −3" stay whole.
- A truncated tool name shows its full name when you point at it.

## [1.1.1] - 2026-12-30

### Added

- Hide activity bar buttons from a right-click checklist; Settings always stays, and Plugins
  and MCP shows while it has a problem.

### Changed

- Signing in to an account closes on its own once you approve it in the browser; "Open the page
  again" starts a fresh sign-in page.
- When the sign-in page shows a code, paste it into the sign-in panel; the panel checks its shape
  and sends it only when you press Enter.
- A sign-in that moves to a terminal tab now shows a guide beside it with each step, the printed
  address and a field for the code.
- While a connection signs in, each of its rows and cards reads "Signing in…" instead of starting
  a second sign-in.
- Account connection kinds now say they sign in to the default agent, and saving one starts
  nothing.

### Fixed

- A new machine with no sessions yet shows its empty start, not "projects directory not
  found" in the status bar.
- An MCP server that needs a sign-in offers "Sign in" in the problem list instead of a
  "Reconnect" that could not work, and "Sign in through the agent" when its login ends without one.
- The problem list clears after a sign-in made anywhere: Peroun reconnects such servers on
  "Check now", when its window gets the focus and every two minutes for a while, and "Not checked
  yet" no longer shows under problem rows.
- After "Hide all" on Other folders, "Show all" under the session list and "Show" in Settings
  bring the whole group back in one step.
- Signing in to the default agent works on any version that offers its sign-in commands, and
  ends on its own once the agent reports it is signed in, also when it was signed in elsewhere.
- A second "Sign in…" for the same connection follows the sign-in already waiting instead of
  starting another one.
- A new account connection reads "Not signed in" without starting the agent.

## [1.1.0] - 2026-12-30

### Added

- Settings → Connections shows whether the default agent is signed in, with its kind, and signs
  it in or out from a panel, without a terminal: pick the account, finish in the browser, and the
  panel closes. The start card offers the same panel, and a first session that is not signed in
  shows the choices right away, then sends the first message once signed in.
- A new connection kind, "Subscription account" or "Organization account (SSO)", for owners whose
  own settings send every run elsewhere, keeps its own sign-in in its own private folder and
  starts with none of your own agent settings.
- One connection can be the default: Connections marks it, "Make default" changes it, and New
  session starts on it.
- Settings → Agents shows each agent's sign-in state and signs in or out of it, through the
  agent's own method or a terminal tab, after Peroun shows the exact command.
- A session that asks to sign in offers "Sign in in a terminal" for agents that sign in that
  way, and starts again when it finishes.
- Create, rename, move and delete files and folders from the file tree: by its menu, by keys,
  by a drag onto a folder or from a "Move to…" list. Nothing is replaced, `.git` folders and agent
  configuration files are left alone, open tabs and unsaved text follow a rename or a move, and a
  deletion goes to the system's Trash.
- Save As writes the editor's text where the system's save dialog answers, and the tab follows it.
- The chat view shows the plan limit with the least left next to the message box, warns in
  words and colour when it is nearly used or reached, and opens a list of every limit (5-hour,
  weekly, per-model and extra usage) with its reset time; Settings → Connections shows each
  connection's last values, or "Usage-based: no plan limit". They come from what the agent
  already reports after each reply, with no request of Peroun's own.
- Slash commands also match by their descriptions: a command whose description holds every word
  typed is listed after the name matches.
- The Changes view commits (with amend, "Stage all and commit" and "Commit and push"), switches
  and creates branches, including a remote's, and pushes, publishes, pulls and fetches; hooks run
  as git runs them and a push never forces.
- A step that runs longer than two seconds can be stopped; a failure names its hook, and a needed
  sign-in or a diverged branch says what to do and offers a terminal.
- The Changes view stages, unstages and discards files, lists and hunks, by button, menu or key;
  a discarded version goes to the system's Trash first.
- A conflict can be marked as resolved, and a failed step shows git's output a click away.
- Each running task chip has a stop button beside it.
- Dropping files on a terminal inserts their paths, quoted for its shell.
- A name holding a control character is refused instead of reaching the terminal.
- A file dropped on a split lands where it was dropped on high-density displays.
- An agent running in one of Peroun's terminal tabs can tell Peroun it waits or has finished: a
  small helper, run by two hook entries in the agent's user settings, sends one short line over a
  channel only the user can reach, and never prints or holds up the agent.
- The two hook entries are shown before they are written, and turning them off takes out only
  Peroun's own entries, also after an update moved the helper.
- Settings → Notifications can also notify for agent sessions in terminals: the switch shows the
  two hook entries, the file they go in and its backup before anything is written, and a second
  switch lets other terminals notify too.
- A terminal tab whose agent waits or has finished is marked "Needs you" or "Finished", counted in
  the status bar, and raises a notice with the tab's title and state only; Show opens the tab.
- Settings, Chat: "Show tool details unfolded" opens every tool row; each turn with tool rows has
  "Unfold all tool details".

### Changed

- Once a default connection is kept, the connections file takes a new shape that 1.0 releases
  cannot read, so going back to a 1.0 release lists no connections.
- Sessions from temporary, removed or unopened folders share one collapsed "Other folders" group
  at the end of the session list, each showing its folder's name; a session stays in the group of
  the folder it started in.
- Hide a session from the list from its menu, or the whole "Other folders" group with "Hide all";
  "Show hidden sessions" at the end of the list shows them again. Nothing is deleted.
- Peroun's own agent tests run under a temporary home, so they no longer add to your history.

### Fixed

- Added and removed lines in a diff are coloured across their whole length at any window size.
- The Changes view's diff starts at the left when the file, the side or its width changes.
- File links in replies open: labelled Markdown links, `file://` addresses and `~/` paths, in
  any folder Peroun knows, with the path in the tooltip; a link outside them says so.
- The message box row fits narrow panes: below 300 px the mode pill shows its icon, the effort
  levels move into the model menu and the row stays on one line; the box also measures its height
  when its width changes or its tab is shown.
- The model list shows as soon as the agent answers, with a model or effort picked before then
  shown as pending until the agent applies it.
- Pasting text together with an image keeps the text, unless it is only the files' names.
- The plan card says how to send feedback: its button reads "Send and keep planning" once you
  type, and Enter sends.
- The Plugins and MCP marker names the servers that failed or need sign-in, opens the MCP servers
  tab, and clears once they connect again.
- The MCP servers tab lists problems in open sessions first, including servers a plugin or the
  agent added, and Reconnect reaches every session that has the problem.
- A merged release now becomes the latest release by itself, so the release badge and the latest
  download page follow the newest version.
- A terminal moved to another split or tab keeps its screen and shows its colours while it loads.

### Security

- On Linux, a message on the session bus can no longer stop Peroun's notifications or use up its memory.

## [1.0.0] - 2026-12-29

### Added

- Files from other apps or the command line open in Peroun, which never becomes a type's default.
- A setting "Also notify while Peroun is in front", off by default, also notifies for sessions
  out of view while Peroun is in front and shows a notice inside the window with a "Show" button.
- The test notification counts down five seconds, with Cancel, so you can switch to another app
  first.
- A right-click on a chat file link opens it in Peroun, in the default app or, on macOS and
  Windows, with an app you choose; it can also show the file in its folder or copy its path. The
  file tree and the viewer header offer "Open with…" too.
- The line between two panes drags to resize them, or moves with the arrow keys; the sizes are
  saved with the layout.
- A bar above the message box shows a session's running background tasks and agents as chips
  with live times ("Subagent: reviewer · 1 min 12 s"), how many finished, and a toggle for the
  tasks panel; a chip opens the panel at its task.
- Workflows and monitors show as kinds of their own, a new kind of task keeps its type word, and
  housekeeping tasks no longer count; the panel lists them under "Housekeeping".
- Drag a file or folder from the file tree to a message box to attach it, or hold Shift to insert
  it as an @mention; drop a file on a pane to open it there.
- Each change in the code viewer can be accepted or rejected, with an undo.
- Files dropped on a pane open in a viewer tab.
- HTML files show with the stylesheets, images and fonts beside them.
- Parquet, legacy `.xls`, `.xlsb` and `.ods` files open as tables, read in a separate process.
- Notebooks show widgets from their saved state and keep the colours of tracebacks and output.
- PDFs show their outline, and text that needs the standard character maps.
- Comments on lines in the code viewer go into a session's message box with the lines they name.
- Slide decks show their slides drawn with their layout on every system.
- Windows shows a still preview of files Peroun cannot show itself; on Linux the desktop's
  previewer opens from the viewer.
- Tables can be filtered by column and by any cell's text.
- Tables can be queried with SQL through your installed query tool, which runs locked to the one file.

### Changed

- The context bar shows "Context N%" beside its track, and its tooltip names the tokens used of
  the context window.
- The editor's find and replace bar matches the rest of the app: match case, whole word and
  regular expression toggles, the match count, previous and next buttons, and a replace row while
  editing.
- A file that was never committed shows as itself in the code viewer and the editor, without
  change marks or "Show diff", and says "Not committed yet".
- Every tool step in the chat starts folded, file changes included; a file change shows its
  line counts ("+12 −3", "12 lines") and opens to its diff.
- Permission requests still show the change they ask about.

### Fixed

- Buttons and fields that kept the system's own look, such as the past session view's buttons, now
  match the rest of the app.
- The message box keeps one row of controls at any width: long pill values cut with an ellipsis,
  and in a narrow chat the effort pill drops its "effort" word.
- A file of a repository nested inside an opened folder is compared with its own repository's last
  commit, so its changes show and can be rejected, instead of "No changes against the last commit".
- Repositories inside an open folder show their own changes in the file tree when expanded, instead
  of every file marked untracked; up to 16 are checked per tree.
- Notifications go out by default only while Peroun is in the background, where macOS shows their
  banners; the test result says when macOS may have kept a banner in its notification list.
- In a new session the mode, model and effort can be picked at once; picks made before the
  agent is ready apply when it is, and a message sent meanwhile waits for them.
- Styles apply again in the editor, find bar, tasks panel, documents, terminal and HTML previews.
- The Search panel's "Files to include" field is one line again, with an example as its placeholder.
- Slash commands match each part of a name, so a plugin command or skill is found by its own name;
  prefix matches list first, and a long list shows how many more there are.

## [0.12.0] - 2026-12-28

### Added

- Deleted configuration files can be restored from their backups after a restart.
- The agent's key can be moved from a settings file into a connection profile kept in the system keychain.
- The configuration view shows other agents' configuration files, read-only, with secret values hidden.
- Open sessions say when the agent's configuration was changed outside Peroun and needs a restart.
- The configuration view lists the agents, commands, skills and hooks your plugins bring.
- A hook's test-run can use an open session's last input as its sample.
- The configuration view lists a skill's other files, the files an instruction file imports,
  and the keyboard settings.
- Hooks can be test-run on Windows, through the shell the agent uses.

### Changed

- The native confirmations show the Arabic letter mark (U+061C), a hidden direction control, as
  `<U+061C>`, like the other direction controls.
- Previews made without git show the same hunk headers as git.

### Fixed

- A level the configuration view shows read-only can no longer be written from a form, a hook
  switch or the editor.

## [0.11.0] - 2026-12-27

### Added

- Peroun keeps the last ten versions of every agent configuration file it saves, and can restore them.
- Edit the agent's permissions, environment, model, status line and output style per level, and
  review every change as a diff before it is saved.
- Add, edit, turn off and test-run the agent's hooks, with sample input, from Agent configuration.
  Test-runs are not available on Windows yet.
- Open sessions say when a change to the agent's configuration needs a restart.
- Agent configuration: every level of the agent's settings, hooks, instructions, agents, commands,
  skills and output styles in one view, with the level each value comes from.
- Restart session in the session menu closes an open session and resumes it, so it reads the
  agent's configuration again.

### Changed

- Turning a plugin on now asks first, showing the exact change, because a plugin can run code
  when the agent starts.

### Security

- The desktop bus library on Linux is on a release that ignores unknown message header fields,
  where an older one could stop answering; the plugins' older copy has no fix yet.

## [0.10.0] - 2026-12-27

### Added

- Linux arm64 builds: `.deb`, `.rpm` and AppImage.
- Every release file comes with a build provenance attestation:
  `gh attestation verify <file> --repo MrArnon/peroun` shows which workflow run built it.

### Fixed

- The app's page icon is Peroun's mark.
- On Windows, quitting Peroun, or the agent sidecar ending, now ends the programs the agents
  started, also those an agent left behind when it exited on its own; ending agents at quit no
  longer waits for a slow lookup. When Windows does not let Peroun group them, they end as in 0.9.0.
  See [Windows limits](README.md#windows-limits).
- On Windows, closing a terminal tab ends the programs started in it, also those its shell left
  running after it exited; a program in the tab that asks to break away from it fails to start.
  When Windows does not let Peroun group a tab's programs, the tab ends them as 0.9.0 did.
  See [Windows limits](README.md#windows-limits).

## [0.9.0] - 2026-12-27

### Added

- Sessions can run any installed agent program that speaks the Agent Client Protocol: choose it in
  the new session dialog; its listed sessions appear in the sidebar and resume.
- Other agents' plans, sign-in, modes, models and options show in the chat.
- Settings → Agents lists the agent programs Peroun found, with the tool that installs each, and adds
  your own.

## [0.8.0] - 2026-12-26

### Added

- Text files open for editing with the viewer's colours, their changes against the last commit,
  find and replace, and safe saves: a save never overwrites changes made on disk since the file
  was opened.
- A Files view shows a folder as a tree with git marks; files open for editing from it.
- Quick Open finds a file by name, and Search in Files finds text in a folder's files.
- Diagnostics, hover, go to definition and completion from language servers you have installed,
  once you turn them on for a folder.
- The Changes view shows staged and not staged changes apart.
- Closing a tab, a pane or the app with unsaved changes asks first; ⌘S, Save All and Quick
  Open are in the File menu.

## [0.7.0] - 2026-12-26

### Added

- The code viewer shows a file's changes against the last commit in place, and as a diff inline or
  side by side.
- Code files show with syntax colours, line numbers, find and go to line.
- Images and PDF files show in the viewer, with zoom, and for PDF page jump and find.
- Markdown and HTML files show rendered, with their source a click away; HTML never runs scripts
  or loads anything.
Notebooks show their cells and outputs, without running anything.
DOCX files show as pages and PPTX files as a slide outline.
- On macOS, the viewer can show a file in the system's quick preview (⌘Y).
Tables (CSV, TSV and spreadsheets) show in a grid with sorting and find.
- A viewer tab shows code, tables, images, PDF, Markdown, HTML, notebooks, DOCX and PPTX files
  read-only, opened from chat links, the Changes view or File → Open File….

### Changed

- Chat file links open in Peroun's viewer at their line; ⌘-click or Ctrl-click, or the setting,
  opens the default app as before.

## [0.6.1] - 2026-12-25

### Added

- The message box and the mode pill show the session's mode in colour: blue for Plan, orange for
  Auto, the text colour for Accept edits, red when the agent reports bypass.

## [0.6.0] - 2026-12-25

### Added

- Paste, drop or attach images and files in the message box. Each shows as a chip; images open a preview.
- A Changes view lists the files a session changed and shows each diff against the last commit.
- Type @ in the message box to mention a file or folder of the session's folder.
- Messages sent while the agent works wait in a queue you can edit; the next one goes when the
  agent is ready.
- From any of your messages: rewind files to before it, fork the conversation there, or both.
  Rewinding asks first and lists the files.
- New keys: next and previous session, reopen a closed tab, focus the message box, new terminal.
  Renamed sessions keep their names in tabs, and sessions that finish out of view are marked unread.
- Rename, pin, archive and mark sessions unread from a row's menu, and filter the list by status.
- Shift+Tab in the message box switches to the next mode; Settings can turn it off.
- A tasks panel shows a session's background commands and subagents, with Stop and Move to
  background.
- Open a shell terminal in a session's folder from its header.

### Changed

- Sessions Peroun starts keep the agent's file checkpoints on, so their files can be rewound; a
  setting your organisation manages can still turn them off.

## [0.5.1] - 2026-12-25

### Fixed

- The … menus in Plugins, Marketplaces and MCP servers open as a proper list of items, are never
  cut off by the list, and open upward near the bottom of the window.
- The available plugins list is compact and quick with thousands of plugins: one line per name
  with Install beside it, a two-line description, a marketplace filter, search over names, ids,
  marketplaces and descriptions, and details for each plugin.
- Long paths, URLs and words wrap inside question, permission, plan and tool cards instead of
  running past them; wide code blocks and tables scroll inside the card.
- Notifications arrive when a session needs you, finishes or fails while it is out of view, also
  when Peroun is in front but the session's tab is hidden. Settings shows when one could not be
  shown, and a Send a test notification button says whether the system took it.
- The window no longer scrolls as a page: after a resize, or with a menu open near the bottom, the
  app always fills the window and only its panels scroll. The window keeps a minimum size of
  720×480.
- Buttons and menus in Plugins, Marketplaces and MCP servers share one size and spacing, and a
  long plugin or server name is cut short so its switch and … stay on the same line.

## [0.5.0] - 2026-12-25

### Added

- A small keychain helper, `peroun-mcp-env`, ships beside the app and in the portable zip. Peroun
  copies it to a folder only you can reach, and the agent starts MCP servers through it, so a
  server's saved values reach it from the keychain and never sit in a file.
- The MCP servers tab lists each folder's servers with a status shape and text, merges the last
  check with live status from open sessions, and checks only when you press Check now or turn on
  automatic checks.
- Server details show environment and header names, never their values; reconnect a server in an
  open session, turn it off or on in a folder, add a health command, or remove the server.
- Add a server as a local program or a web address, or paste its JSON; values go to the system
  keychain. Sign in opens a terminal running the agent's own sign-in.
- The Plugins tab lists installed plugins with their state, scope and problems, turns them on and
  off, updates and uninstalls them (a plugin shared by a folder can be turned off just for you),
  and shows each one's context cost and parts. Available plugins load only when you ask, and can
  be installed for you or for a folder.
- After a plugin change, open sessions can be reloaded from the same place; a reload that would
  cost an uncached request asks first.
- The Marketplaces tab adds, updates and removes plugin marketplaces.
- A "Plugins and MCP" item in the activity bar opens a sidebar view with a folder selector and
  Plugins, MCP servers and Marketplaces tabs. Its marker counts the servers that failed or need
  sign-in in open sessions, and the view's code loads only when it is first opened.
- Terminal tabs opened for an install or a sign-in carry a title that says what they are for.

### Security

- The confirmations before plugin or server code runs, and before a secret is kept in clear, are
  system dialogs that the core shows and reads itself, so the window cannot answer them. ADR 0012
  records this and why MCP server values live in the keychain.
- Peroun runs the agent's command-line tool with no shell, a time and an output limit, and
  checks names and sources before anything starts.
- MCP servers are added, removed and checked through the agent's command-line tool. Saved values
  stay in the system keychain, a server that keeps a secret in its command, address or arguments
  asks before it is stored in clear, and checks run only when you start them or turn on the
  interval. A health command whose arguments look like a secret says so before it is kept, and
  its arguments reach the panel redacted.
- A settings file Peroun cannot read is set aside as `extensions.json.corrupt-<time>` before
  anything replaces it, so the map from servers to saved values is never lost. Saved values are
  deleted only when a remove succeeds, the agent says the server does not exist, or a new add
  replaces them; a server missing from a list keeps its values.
- Open sessions report their MCP servers' live status, reconnect a server, turn one off or on in
  their folder and reload plugins; a server's configuration never leaves the agent process, and
  every status error is cleaned and redacted before it is shown.
- MCP server lists and details show environment and header names only, and hide passwords,
  tokens and query values in addresses, arguments and status text.
- Secrets entered for an MCP server stay in the system keychain; the agent's configuration holds
  only a reference to them.
- Installing a plugin or removing a marketplace first asks in a system dialog where Cancel is the
  default; removing a marketplace lists every plugin it would uninstall, in every scope and folder.
- Plugin and marketplace lists from the agent's command-line tool are read tolerantly: a field a
  newer version adds or changes degrades one row, never the list, and every text is cleaned and
  cut to a length bound.

## [0.4.2] - 2026-12-24

### Added

- A slim bar under the composer shows how full the context window is, with the token count in its
  tooltip.
- Drag tabs to reorder them, move them to another pane, or drop them on a pane's edge to split;
  Alt+Shift+Left and Right do the same from the keyboard.
- The composer shows the session's mode, model and effort as soon as it opens, and each can be
  changed before the first message.

### Changed

- Pills show the exact model, effort and mode instead of Default; the app's own text names no
  particular agent, provider or cloud.
- Repository groups in the sidebar start collapsed; a group you open stays open. Settings →
  Sessions can turn this off.
- Settings shows a short hint instead of an empty hidden-repositories list.
- Sessions without a folder are grouped as Other sessions at the end of the sidebar, and sessions
  with no messages are left out of the list (search still finds them).

### Fixed

- Replies stream as they are written again, thinking included.
- On Windows, Peroun finds the environment variables it reads, such as the one that moves the
  agent's settings folder, in any letter case, as Windows does.

## [0.4.1] - 2026-12-24

### Added

- Each GitHub release carries installers for macOS (Apple silicon and Intel `.dmg`), Windows
  (`.msi`, setup `.exe` and a portable `.zip`) and Linux (`.deb`, `.rpm` and AppImage), with a
  `SHA256SUMS` file. On macOS install with `brew install --cask mrarnon/tap/peroun`; on Windows
  with `scoop bucket add peroun https://github.com/MrArnon/scoop-bucket` and
  `scoop install peroun`. The builds are not signed yet; the README gives the first-launch steps.
- The app ships its agent bridge, so chat sessions need only Node.js 22 or later and an installed,
  signed-in agent CLI.
- When Node.js or the agent CLI is not on the `PATH`, Peroun also looks in the folders that common
  Node.js version managers use.
- THIRD_PARTY_NOTICES.md lists every shipped dependency with its license and copyright lines, and
  ships inside the app.

### Changed

- A new abstract brand mark and app icon: a lightning stroke across an open ring, in lightning gold
  on storm indigo. It replaces the six-petal rosette.

### Known limits

- The terminal, including "Open in terminal", is not verified on Windows yet and may not work.

### Fixed

- Settings → Connections → "New profile" now clears the form, shows a "New profile" heading and
  puts the cursor in the Name field. Before, it seemed to do nothing while the new-profile form was
  already open.

## [0.4.0] - 2026-12-23

### Added

- Chat diffs mark added and removed lines on green and red tints, highlight changed words inside
  a line and show a gutter bar per changed line.
- File paths in chat are links: in tool rows, diff headers and messages, including `path:line`.
  Only files inside the session's folder are linked.
- A click opens only document types, such as text, data and source files, images, PDF and office
  documents without macros. Everything else, including scripts, apps, installers, web pages,
  shortcuts, folders and executable files, is shown in its folder instead of being opened. A
  second button next to each link always shows the file in its folder.
- When a session starts in a folder that is not in a git repository, Peroun now runs `git init`
  there first and the chat says so. This is on by default. Your git settings decide the default
  branch, and nothing is added or committed.
- It never touches your home folder, the top of a drive, temporary folders, or the operating
  system's own folders such as `/usr`, `/etc`, `/Library` and `/Applications` or the system and
  program files folders, nor any folder that contains one of them. When git is missing or fails,
  the session starts as usual and the chat says why.
- To turn it off, clear Settings → Sessions → "Create a git repository when a folder has none".
- Every row in Live has a small remove button that stays visible however narrow the sidebar is.
- Closed sessions leave Live on their own after an hour. Settings → Sessions → "Remove closed
  sessions from Live after" offers 15 minutes, 1 hour, 4 hours or Never. A session that failed
  stays until you have looked at it, and running sessions are never removed.
- "Clear closed" in the Live heading removes all closed sessions at once, except failed ones you
  have not seen yet. A chat that is still open keeps its Restart button.
- A model picker beside the mode pill lists the models the agent offers for the session, marks
  the current one and switches the running session. An effort picker appears for models that
  have effort levels. Listing the models sends nothing to the model.
- Connection profiles have a Default model; leave it blank for the provider's default. The Opus,
  Sonnet and Haiku mapping is under Advanced, shown for gateway connections. Profiles saved by
  0.3.0 keep their mapping.
- New session: "Choose folder…" opens the system folder dialog.
- The folder list drops missing and temporary folders.
- Repository groups in the session history can be collapsed, and they stay as you left them.
- A group's menu has "Hide this repository". Settings → Sessions lists hidden repositories, each
  with a Show button. Search still finds sessions in hidden repositories and marks them Hidden.
- Slash commands are suggested as soon as a session opens, before the first message, with each
  command's description and the arguments it takes. Listing them sends nothing to the model.

### Changed

- New colours: storm indigo for links, focus and the accent, lightning gold for "Needs you", oak
  green for "Finished" and fire red for "Failed", on ash and stone surfaces. Every state keeps
  its icon and word, and all text meets the AA contrast level in light and dark themes.
- A new brand mark, a six-petal thunder rosette in a circle, appears in the empty start screen
  and is the source of the new app icon.
- The mode pill in the composer offers Auto, Plan, Accept edits and Manual, with Don't ask under
  More, and shows the mode the agent reports. It is now the only place that shows the mode.
- New and resumed sessions start in Auto, or in the mode chosen in Settings → Sessions → "Default
  mode for new sessions". When the agent cannot start in that mode, the pill says so and why.

## [0.3.0] - 2026-12-23

### Added

- Each session shows when it needs you, has finished or has failed: a marker with an icon and a
  label on its tab and in Live sessions, "N need you" in the status bar (click it to show the
  first), and the count of sessions that need you on the dock or taskbar icon where the system
  has a badge.
- While Peroun is in the background, a system notification names the session and says whether it
  needs your input, finished or failed; it never shows what was said. Turn it off in Settings →
  Notifications.
- Keyboard shortcuts: ⌘N / Ctrl+N new session, ⌘K / Ctrl+K search, ⌘\ / Ctrl+\ split,
  ⌘W / Ctrl+W close tab, ⌘1–⌘4 / Ctrl+1–4 focus a pane and ⌘B / Ctrl+B toggle the sidebar.
  They work while you type, and the app menu lists them; ⌘W closes the tab, never the window.
  On Windows and Linux a terminal keeps the other Ctrl keys for its programs, so only Ctrl+1–4
  work there: press the pane's shortcut again to move to its tabs, where the rest work.
- On Windows and Linux, Alt with a menu's underlined letter opens it; on macOS the app menu has
  About Peroun and Services.
- The message box grows with what you type, up to 40 % of the pane, and its toolbar holds a
  permission mode menu and a send button that turns into Stop while the agent works.

### Changed

- The window has an activity bar with Sessions and Settings, a resizable sidebar that
  remembers its width, and a status bar with the focused session's mode and profile.
- Profiles and the theme switch moved to Settings, under Connections and Appearance.
- Live sessions show each session's state as a word beside its dot, and history rows show how
  long ago each session changed and its branch on a second line.
- The chat reads as a centred column: your messages sit in bubbles, the agent's replies use
  Markdown typography, and its reasoning stays behind a collapsed "Thinking" button.
- Tool calls show as compact rows with an icon, a one-line summary and a running, done or failed
  mark, expanding to their input and output; runs of file reads and searches fold into one row
  such as "Read 3 files".
- Diffs show the file path, with line numbers when a whole file is written; permission, question
  and plan cards have a coloured edge and one highlighted main button.
- The chat header shows the repository and leaves out the profile when it uses your own settings.
- The interface uses shared design tokens and built-in icons, and honours reduced motion.
- The New session dialog and the profile form group their fields under headings, explain each
  field, and point out a missing required field next to it when you try to continue.
- Transcripts open as ordinary tabs, several at a time; picking one that is already open
  focuses it.
- Tabs show an icon for their kind, truncate long titles, and mark chats with new activity
  with a dot until you look at them.
- Splitting adds an empty pane next to the focused one that offers to start a session, open a
  recent one or move the current tab in; closing a pane's last tab closes the pane.
- With no sessions open, the window offers to start one or reopen one of the five most recent.

### Fixed

- Hook output no longer shows as raw JSON in the chat: hooks that ran fold into one line you
  can expand, a hook's message for you stays visible, and a failed hook shows a warning.

## [0.2.0] - 2026-12-22

### Added

- Chat with live agent sessions: streaming replies, collapsible tool calls, inline diffs for edits,
  slash command suggestions and an Interrupt button.
- Permission, question and plan cards answered from the chat; prompts blocked by your hooks are
  shown with the hook's reason and can be edited and resent.
- Live sessions in the sidebar with their status, a New session dialog, and "Continue in chat" from
  any past session.
- Up to four panes side by side; tabs, panes and pending cards come back after a window reload.
- Optional git worktree per session, with branch naming rules from your own settings file.
- Connection profiles: use your Claude settings as they are (the default), or an Anthropic API key,
  a gateway, Amazon Bedrock or Google Vertex AI. Keys stay in the system keychain.
- Light and dark themes: the app follows your system theme by default, and a Theme switch in
  the status bar picks System, Light or Dark.

### Changed

- The app opens its session index in the background, so the window is usable at once; a second
  launch focuses the running window.
- Terminals keep keystroke order under load and reattach after a window reload.
- `npm run dev` also builds the agent sidecar and the key helper.

### Security

- A session using a connection profile never sends credentials or provider settings from your own
  environment or settings files to the profile's endpoint, and skips the agent's non-essential
  network traffic (see ADR 0009).
- Tool permissions are never granted unless you choose an allow option; anything unrecognised is
  denied.
- The agent process tree is stopped when a session closes or the app quits.

## [0.1.0] - 2026-12-21

### Added

- One window listing every Claude Code session from every repository, with subagent sessions nested.
- Full-text search across session titles, prompts and file names.
- Readable transcripts with collapsible tool calls; links and images stay inert.
- Resume any session in a built-in terminal.
- Live updates while agents write to their sessions.
