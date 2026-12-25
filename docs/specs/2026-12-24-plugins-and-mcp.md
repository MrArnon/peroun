# Plugins and MCP manager (Plan 3)

Status: approved by the owner on 2026-12-24, with every recommended answer in
[Questions for the owner](#questions-for-the-owner) accepted (questions 1 to 10). The
calls the drafter made are marked **Call** and collected in [Calls](#calls). The probe's findings
changed some passages afterwards; see [Amendments from P3-S1](#amendments-from-p3-s1).

## Intent

Today a user who wants to add a plugin, check why an MCP server is failing or sign in to one has to
leave Peroun for a terminal and the agent's own panels. The approved design (Plugins & MCP goal,
`docs/specs/2026-12-21-design.md`) puts that work in Peroun: one place to see what extends the
agent, whether it is healthy, and to change it, for every folder the user works in.

The owner asked for a layout like the panels of the agent's editor extension: a list where each row
has a status dot, an on/off switch and actions; a details view; a short add form; health. Peroun
keeps its own code, words and look, and names no product.

Fast and lightweight stays first. The manager is a lazy chunk: the first window paints exactly as
it does today.

## Goals

1. **Plugins:** see installed plugins per scope with state, version, problems and context cost;
   install, enable, disable, update and uninstall them; browse what the user's marketplaces offer.
2. **Marketplaces:** list, add (one source field), update and remove.
3. **MCP servers:** list per scope with a health badge; details; add with a short form or pasted
   JSON; remove; sign in through the agent's own login in a terminal tab; check health on demand
   and, if the user wants, on an interval; an optional health command of the user's own.
4. **Live status:** for every open session, which of its servers are connected, failed or waiting
   for sign-in, with reconnect for that session and "Turn off in this folder", which is persistent
   for the folder and applied through an open session there; apply plugin changes to open
   sessions when the user asks.
5. **Secrets stay in the keychain:** MCP environment values and headers that the user enters in
   Peroun are stored only in the OS keychain and reach the server through a Peroun helper.
6. **Light:** no change to the first paint; initial JavaScript grows by at most 1 KiB gzip.

## Non-goals

- Editing plugin options (`userConfig`) or a bundled server's settings. The details view offers
  "Configure in a terminal", which opens the agent's own panel.
- Moving secrets that already sit in the agent's config files into the keychain (a later task).
- Writing plugins or marketplaces; publishing; rating or reviews.
- Other agents' extension systems (Plan 6 adds them behind the same interface).
- Settings, hooks, agents and skills management (P8-T01).
- A per-chat MCP indicator in the chat header (question 7).

## Anti-goals

- Peroun opening a network connection of its own. The agent's command-line tool may reach the
  network, and only after a user action: adding or updating a marketplace, installing or updating
  a plugin, checking MCP health, "Show available plugins" (it refreshes the plugin directories),
  and opening a server's details (it contacts a remote server).
- A secret value in a file Peroun writes, in an argument list, in a log line, or crossing IPC
  from the core to the webview.
- A plugin installed, or a program set to run, without the user's explicit consent in the core.
- Rewriting the agent's config files directly, or corrupting them with concurrent writes.
- Text from the agent, its tools, a plugin manifest or an MCP server interpreted as markup,
  links or commands.
- A heavier start, or a manager that freezes the window while a slow command runs.

## Approaches considered

### A. Drive the agent's own command-line tool from the Rust core (recommended)

A new crate `peroun-cli` runs the agent's `plugin` and `mcp` subcommands as argument lists, with
time and size limits, and parses their output tolerantly. The host runs these as background jobs,
one write at a time. The sidecar adds live MCP status and plugin reload for open sessions through
the Agent SDK. This is the architecture the approved design names.

- For: the agent stays the only writer of its own config; side effects (cloning marketplaces,
  dependency installs, caches, managed-policy checks) happen as in a terminal; works for every
  session, including terminal ones.
- Against: text output needs a tolerant parser that a CLI upgrade can break; `mcp list` takes about
  4.5 s (spike S2) because it checks every server; each action spawns a process.

### B. Read and write the agent's config files directly

Parse and edit the agent's user config, `settings.json` `enabledPlugins`, `.mcp.json` and the
marketplace registry.

- For: instant lists, no process spawn, structured data.
- Against: couples Peroun to private formats that change between releases; races with the agent
  writing the same files; skips the agent's side effects and policy checks; one bug corrupts the
  user's whole configuration. Rejected.

### C. A hidden management session through the Agent SDK

Keep one background SDK session per folder and use `mcpServerStatus()`, `reloadPlugins()` and
`setMcpServers()`.

- For: real connection status with tool lists; structured types.
- Against: the SDK has no install, uninstall, marketplace or persistent add and remove; a hidden
  session starts every MCP server and plugin hook and runs in the user's provider context; it
  costs a process per folder. Rejected as the primary path. Its useful part, status from sessions
  that are already open, is kept in A.

**Recommendation: A**, with live status taken from the sessions the user already has open.

## Design

### Architecture

```text
Webview (lazy chunk "ExtensionsView")          Rust core                         Agent CLI
┌──────────────────────────────┐  invoke   ┌──────────────────────────────┐ argv ┌──────────┐
│ Plugins │ MCP servers │      │ ────────► │ extensions::commands         │ ───► │ plugin … │
│ Marketplaces                 │           │  scope check · consent       │      │ mcp …    │
│ list · details · add form    │ ◄──────── │  job queue (1 writer)        │ ◄─── │ stdout   │
└──────────────┬───────────────┘ ext-job   │ peroun-cli: run · parse ·    │      └──────────┘
               │                           │  clean · redact              │
               │ agent_mcp_* / agent-event │ keychain: peroun-secrets     │
               ▼                           └──────────────────────────────┘
        Sidecar (Agent SDK): mcpServerStatus · reconnect · toggle · reloadPlugins per open session
```

- **`peroun-cli` (new crate).** Typed commands that render to exact argument lists, a runner
  (no shell, stdin closed, time and output limits, environment scrubbed), a text cleaner, and
  tolerant parsers for plugins, marketplaces and MCP servers. It never keeps a secret value: the
  MCP parsers keep environment and header names only.
- **Host (`app/src-tauri/src/extensions/`).** Tauri commands, a job queue (one write at a time,
  reads in parallel, `mcp list` coalesced), scope checks for folders, native consent for actions
  that make code run, the health scheduler, the user's health commands, and the login terminal.
- **Keychain helper (`peroun-mcp-env`).** A second small binary beside `peroun-key`: `run` starts a
  stdio server with its saved environment, `headers` prints saved headers for the agent's
  `headersHelper`.
- **Sidecar.** Four new methods for open sessions: MCP status, reconnect, turn off or on, and
  plugin reload. The server's configuration is never forwarded.
- **UI (`app/ui/src/extensions/`).** One lazy module for the whole manager, opened from a new
  activity bar item.

### Where it lives

**Call:** a new activity bar item, "Plugins and MCP", between Sessions and the Settings item. It
opens a sidebar view, like Sessions and Settings. Details open in the same sidebar as a drill-down
with a Back button, the way the extension's panel shows details in place. The workspace and its
panes are not touched, so the manager can stay open beside any chat. See question 1.

The view has, from the top:

- a **Folder** selector: "Everywhere" (user scope) and the folders Peroun knows (known
  repositories and the folders of open sessions). Project and local entries of the chosen folder
  join the lists; installs and adds offer project and local scopes only when a folder is chosen;
- three tabs: **Plugins**, **MCP servers**, **Marketplaces**;
- per tab: a search box, a refresh button, and a status line ("Checked 2 min ago", "Checking…",
  or the last error).

### Plugins tab

```text
Plugins and MCP                                   ⟳
Folder [ Everywhere                 ▾ ]
[ Plugins ] [ MCP servers ] [ Marketplaces ]
Search plugins…
Installed · 4
 ●  commit-tools  1.2.0   You        [ on ]  ⋯
    Commit and review helpers
 ●  doc-helper    1.0.0   Project    [ on ]  ⋯
    ▲ Update to 2.0.0
 ○  old-tool      0.3.1   You        [off ]  ⋯
 ✕  broken-one    —       Local      [ on ]  ⋯
    Did not load: a dependency is missing
 ■  org-tool      4.1.0   Managed    (locked)   set by your organisation
Available · 118                [ Refresh available plugins ]  This contacts the plugin directories.
    formatter     from example-market               [ Install ▾ ]
    Runs formatters after edits
```

- **Row:** a status shape with text for screen readers (● on, ○ off, ✕ problem, ▲ update, ■ managed;
  colour is never the only signal), name, version, scope badge, a switch (`role="switch"`), and a "More
  actions" menu: Details, Update, Uninstall. Managed rows have no switch and no menu actions.
- **Install** opens a menu of scopes: "For you, everywhere" (user), "For everyone in this folder"
  (project, shared through the folder's settings), "For you, in this folder" (local). Project and
  local are disabled with a hint when the folder is "Everywhere".
- **Uninstall** of a plugin the folder enables for everyone asks: "Turn off for me" (disable at
  local scope) or "Remove for everyone" (uninstall at project scope).
- A plugin whose install runs a command of the marketplace's own comes back with "This plugin runs
  an install command. Install it in a terminal to review that command first." and an "Install in a
  terminal" button. Peroun never accepts that command on the user's behalf (no `--yes`).
- The available list loads only when the user presses "Show available plugins" (then "Refresh
  available plugins"), shown next to the note "This contacts the plugin directories.". It is
  virtualised (the existing virtual list), searchable by name and description.

Details (drill-down):

```text
← Plugins
commit-tools                                     [ on ]
from example-market · 1.2.0 · installed for you, everywhere
Commit and review helpers.
Context cost   about 1,200 tokens every turn
Adds           3 skills · 1 agent · 2 hooks · 1 MCP server
               skill  commit      ~300 tokens
               hook   PreToolUse
Problems       none
Homepage       https://example.invalid/commit-tools        (plain text)
[ Update ]  [ Uninstall… ]  [ Configure in a terminal ]
```

**Call:** context cost and components come from the agent's `plugin details`; when it gives none
(for example before install), the row says "Shown after install". Descriptions are plain text, not
Markdown, and web addresses are selectable text, not links: Peroun opens no web pages.

### Applying plugin changes to open sessions

A finished install, enable, disable, update or uninstall shows: "Open sessions keep their plugins
until they reload. [Reload open sessions]". Reload calls the SDK's `reloadPlugins` per session
with `holdOnCacheImpact` and `refuseIfBusy`. A session whose reload was held says "Reloading would
cost one uncached request" with "Reload anyway"; a busy session says "busy, try when idle". Never
automatic. See question 8.

### MCP servers tab

```text
Folder [ api-service                ▾ ]
[ Add server ]                             [ Check now ]
Checked 1 min ago · Automatic checks: off
 ●  search-api   http · api.example.invalid     You      ⋯
    Connected · in 2 open sessions
 ✕  local-db     program · db-tool              Project  ⋯
    Failed: could not start
 !  tracker      http · tracker.example.invalid You      ⋯
    Needs sign-in                              [ Sign in ]
 ◌  files        program · fs-server            Local    ⋯
    Not checked: this folder is not trusted yet
 ⊘  plugin:x:y   from plugin x                  Plugin   (read-only)
```

- **Row:** status shape and text (Connected, Failed, Needs sign-in, Needs approval, Starting, Off,
  Not checked, Unknown; Needs approval is a server the folder shares that waits for the user's
  approval, with the hint "Approve it in a terminal session in this folder"), name, transport and a
  redacted target (program name or host), scope badge, a line merging the last check with live
  status from open sessions, and "More actions": Details, Sign in, Remove. Servers from plugins and
  from managed settings are read-only.
- **No switch on MCP rows.** **Call:** the agent's command-line tool has no on/off for a server;
  the agent keeps one per folder, which only an open session can change. The details view offers
  "Turn off in this folder" (or "Turn on in this folder"), persistent for that folder, through an
  open session in it; with none it is disabled with "Open a session in this folder to turn it
  off". No session is started for it. See question 6.
- **Check now** runs the agent's `mcp list`, which starts local servers and contacts remote ones.
  It never runs on its own: the tab shows the notice "Checking starts every configured local
  server" beside the Check now button, and a check runs on Check now, or on the interval only
  while the tab is visible. **Call:** the interval is Off by default, with 5, 15 and 60 minutes;
  turning it on is the user's consent to timed checks. See question 2.
- **Sign in** opens a terminal tab titled "Sign in: tracker" running the agent's own login for that
  server in the chosen folder. Tokens stay where the agent keeps them; Peroun never reads them.

Details. Opening them shows "Details check this server: a local server is started, a remote one is
contacted." and then reads the server, because the agent's read checks it. Before the first Check
now of a folder in an app run the tab lists no servers: the agent lists them only by checking.

```text
← MCP servers
tracker
http · https://tracker.example.invalid/mcp?…        (query and user info hidden)
Scope           yours, every folder
Status          Needs sign-in                        [ Sign in in a terminal ]
Headers         Authorization   •••• in the keychain
Health command  /Users/me/bin/check-tracker --quick  [ Change… ] [ Remove ]
                last run: healthy, 1 min ago
This folder     [ Turn off in this folder ]          (needs an open session here)
Open sessions   api-service     Connected   [ Reconnect ]
                web-app         Failed      [ Reconnect ]
[ Remove server… ]
```

Values of environment variables and headers are never shown. A name is followed by "•••• in the
keychain" for values Peroun saved, and "•••• in the agent's config file" for values written there
by other tools.

### Add server form

```text
Add an MCP server                               [ Paste JSON ]
Name       [ tracker              ]
Kind       (•) Local program   ( ) Web address (HTTP)   ( ) Web address (SSE)
Program    [ npx                  ]
Arguments  [ -y                   ]   one per line
           [ example-server       ]
Environment  NAME [ API_TOKEN ]  value [ •••••••• ]   [ + Add ]
           Values are kept in the system keychain.
Save for   (•) You, everywhere  ( ) Everyone in this folder  ( ) You, in this folder
[ Add server ]  [ Cancel ]
```

- For web addresses the form shows **URL** and **Headers** in place of Program, Arguments and
  Environment.
- **Arguments** are one per line, so no shell quoting is needed. **Call.**
- **Paste JSON** takes one server entry as the agent's `add-json` accepts it. The core parses it,
  moves every `env` and `headers` value into the keychain, and adds it the same way as the form.
- Every environment and header value is a secret. **Call:** there is no "not secret" toggle; a
  harmless value in the keychain costs nothing.

### Marketplaces tab

```text
Add a marketplace
Source  [ owner/repo, a git URL, a folder, or an https URL ]  [ Add ]
        Adding downloads the marketplace with the agent's tools.
 example-market   GitHub · owner/repo        12 plugins   ⟳  ⋯
 local-dev        Folder · ~/dev/market       3 plugins   ⟳  ⋯
[ Update all ]
```

Remove asks first, in a native dialog the core shows, and lists every installed plugin the agent
will remove with it, in every scope and folder.

### Health

Each server's badge comes from, newest first: live status from an open session, the last
`mcp list`, the user's health command. The row line shows where it came from ("in 2 open
sessions", "checked 1 min ago", "health command: failed").

A **health command** is optional, per server: a program the user picks with the system file
dialog, which the core opens itself, and arguments typed in the form. It runs with the server's
folder as working folder, stdin closed and a 10 s limit. Exit 0 means healthy; the first line of
its output is shown as plain text, at most 200 characters.

The activity bar item gets a small problem marker ("Plugins and MCP, 1 problem") when an open
session reports a server failed or needing sign-in. **Call.**

### Live status from open sessions

The sidecar answers `session/mcpStatus` with each server's name, status, source, scope, error
(cleaned, at most 500 characters), tool count and server version, never its configuration, which
holds URLs, headers and environment. `session/mcpReconnect`, `session/mcpToggle` and
`session/reloadPlugins` call the SDK's methods. The manager asks each open session for status when
the MCP tab is shown and after any MCP change; the `ready` event of a new session also updates it.

### Secrets for MCP servers

```text
Form (webview) ── values, once, write-only ──► core ── keychain entry "mcp-<random id>"
                                                │      {"env": {...}, "headers": {...}}
                                                ▼
agent config (via `mcp add-json`, no values):
  local program:  command = <peroun-mcp-env>, args = ["run", "mcp-<id>", "--", "npx", "-y", …]
  web address:    url = …, headersHelper = "\"<peroun-mcp-env>\" headers mcp-<id>"
```

- `peroun-mcp-env run <id> -- <program> [args]` reads the entry and starts the program with those
  variables added (exec on Unix; spawn and wait on Windows, forwarding the exit code).
- `peroun-mcp-env headers <id>` prints the headers as JSON for the agent's `headersHelper`.
- Removing a server through Peroun deletes its keychain entry.
- Values cross IPC once, from the webview to the core, at save time, and never back: the same rule
  as connection profile keys (P2-T13).
- The lists show the real program, not the helper: the parser recognises Peroun's own wrapper.
- **Consequence:** a server added through Peroun needs Peroun's helper on disk to start, in a
  terminal session too. See question 4.
- The probe (P3-S1) confirmed that the agent accepts `headersHelper` for `http` and `sse` servers
  and runs it in checks and sessions. The agent never shows it, so Peroun keeps its own record of
  which entry belongs to which server (Call 12).

## Security

1. **Untrusted text.** Everything from the agent CLI, the SDK, plugin manifests, marketplaces,
   MCP servers and health commands is untrusted. The core (or the sidecar) strips ANSI sequences,
   control and bidirectional formatting characters, and bounds every string before it crosses IPC;
   the UI renders it as React text only. No Markdown, no links, no HTML. Free text from the agent
   CLI and the SDK (status details, error lines, messages, live status errors, health command
   lines) is also redacted by the core with the rules of point 2, whole, before it is cut to its
   length bound and crosses IPC.
2. **No secret leaves the keychain.** MCP parsers keep names, never values. `Debug` and serde of
   every parsed type are tested not to contain a value from the fixtures. URLs of any scheme lose
   their user info, query values and fragment (in what is shown); every argument after a
   secret-looking flag up to the next flag, header-shaped values, the word after `Bearer` or
   `Basic`, and token-shaped arguments are masked; text with unbalanced quotes is masked from the
   quote or the flag on. Lists show the real program behind Peroun's wrapper. Nothing is logged with
   a value or a path the user did not type.
3. **No secret in argv.** `add-json` receives JSON without `env` or `headers`, on stdin (its `-`
   form), so the JSON never appears in an argument list. An address or argument that holds a secret
   (user info, a secret-named query parameter, a secret-named `NAME=value`, a secret flag's value)
   needs a native confirmation in the core first: "This looks like a secret. It will be stored in
   clear in the agent's configuration and passed on the server's command line each time it starts.",
   in a native dialog with "Cancel" first (the default on macOS) and "Add anyway", so only an
   explicit click adds it and Escape cancels, because the agent writes URLs and arguments to its
   config in clear. A plain query, a fragment or a long name asks nothing. Servers that take a
   secret only as an argument cannot keep it out of the agent's config: the wrapper starts them
   without a shell, so a variable in an argument is never expanded. Validation rejects names and ids
   that start with `-` or hold control characters, so nothing becomes an option.
4. **No shell.** Every command is an argument list. The environment is the user's own, less the
   nested-session markers (ADR 0009), with `NO_COLOR=1`, `TERM=dumb` and
   `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1`, so management commands make no update checks or
   reports of their own.
5. **Consent in the core.** Installing a plugin, adding or replacing a local-program server and
   setting a health command make code run on the user's machine. The core asks with a native
   dialog that shows what will run before it acts; a script in the webview cannot skip it. The
   answer is the native dialog's return value, read in the core; no webview window can grant
   consent. The
   health command's program comes from a file dialog the core opens. Removing a marketplace, which
   makes the agent uninstall its plugins in every scope, is confirmed the same way, with the full
   list. See question 3.
6. **Folders.** Project and local scopes, and the working folder of every command, must be a
   canonical, existing folder that Peroun knows (a known repository or an open session's folder).
   Anything else is refused with "Not a folder Peroun knows".
7. **Limits.** Reads time out at 20 s, `mcp list` at 60 s, writes at 120 s, network actions
   (marketplace add or update, plugin install or update) at 300 s. Output above 32 MiB is refused.
   A timed-out process is killed.
8. **One writer.** Writes run one at a time, so two Peroun actions never race on the agent's
   config. Sessions and terminals may still write; the agent handles its own files.
9. **Managed settings win.** Managed entries are shown read-only; Peroun never tries to override
   them.
10. **Network.** Peroun opens no sockets for this feature. The agent CLI reaches the network only
    for the user actions named in the anti-goals, "Show available plugins" and opening a server's
    details included; the probe watched each read command for outbound connections and recorded
    the ones it saw (the available plugin list still tries to refresh the plugin directories with
    the traffic flag).

A new ADR, 0012 "Keep MCP secrets in the keychain and ask in the core before code runs", records
points 2, 3 and 5.

## Constraints

- Initial JavaScript ≤ 170 KiB gzip -9 and CSS ≤ 20 KiB (the existing gate); initial growth for
  this plan ≤ 1 KiB; the lazy `ExtensionsView` chunk ≤ 30 KiB gzip, enforced by the gate.
- No new runtime dependency in the UI or the crates. Icons: one, "extensions", joins the shared
  set (making 24, its cap); the others the manager needs live in its own lazy module.
- Light and dark themes from the existing colour roles; AA contrast; shapes and text with every
  status colour; tabs, switches, menus and the drill-down follow the WAI-ARIA patterns, and focus
  moves to the details heading and back to the row.
- macOS, Windows and Linux; paths through `Path`; CRLF tolerated in CLI output.
- Brand-free in-app and public text: "the agent", never a product name. Command names in code are
  fine.
- Synthetic test data only; tests never run the real agent against the user's configuration. The
  probe and the end-to-end check use a scratch config folder (`CLAUDE_CONFIG_DIR`) and a local
  marketplace fixture.
- Blind-test TDD with exact interfaces per task; task ids never in code.

## Calls

1. A sidebar view with drill-down details, not a workspace tab (question 1).
2. MCP rows have no switch; details offer "Turn off in this folder" through an open session in
   that folder (question 6).
3. Health checks never run on their own: only Check now, or the interval, which is off by default,
   counts as consent, and runs only while the MCP tab is visible (question 2).
4. Every MCP environment and header value entered in Peroun is a secret.
5. Arguments are entered one per line.
6. Plugin descriptions are plain text; web addresses are text, not links.
7. Context cost comes from `plugin details`; "Shown after install" when absent.
8. The problem marker on the activity bar item comes from open sessions only.
9. Plugin reload in open sessions is offered, never automatic (question 8).
10. "Install in a terminal" for plugins whose install runs a marketplace command; never `--yes`.
11. Cached lists live in memory for the app run only; no cache file.
12. Health commands, the interval and the keychain entry records (server name, scope, folder, entry
    id and the variable and header names; never a value) are stored in `extensions.json` in the app
    data folder (`0600`), with no secrets; the form warns not to put secrets in arguments. The agent
    CLI never shows a `headersHelper`, so the records are how Peroun finds the entry to delete.
13. Management commands get `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1`; the probe confirms that
    explicit marketplace and plugin updates still work with it.
14. The probe is a spike (P3-S1), the repository's convention for experiments; tasks start at
    P3-T02.
15. Version 0.5.0 after verification.

## Amendments from P3-S1

2026-12-24, after the probe (`docs/spikes/s4-cli-shapes.md`), decided by the coordinator under the
owner's delegation:

1. The off state of an MCP server lasts and belongs to a folder: "Turn off here" became "Turn off
   in this folder" (Goal 4, the MCP servers tab, the details sketch, Call 2), applied through an
   open session in that folder; the line "if the probe finds a persistent command, the switch is
   added" was removed.
2. "Needs approval" joined the row statuses.
3. Health checks never run on their own; the automatic first check when the tab is shown was
   dropped, and the tab shows a notice that checking starts every configured local server (Check
   now, Call 3).
4. `extensions.json` also holds keychain entry records (Call 12).
5. Removing a marketplace is confirmed in a native dialog the core shows, listing every plugin it
   takes in every scope and folder (Marketplaces tab, Security 5).
6. Free text from the agent CLI and the SDK is redacted too, URLs of any scheme lose their user
   info, and masking after a secret-looking flag runs up to the next flag; text with unbalanced
   quotes is masked conservatively (Security 1 and 2).
7. Before the first Check now of a folder the tab lists no servers, and opening a server's details
   warns that it checks the server (details).
8. The available plugin list loads only on "Show available plugins", and that action and opening
   server details join the user actions that may reach the network (anti-goals, Plugins tab,
   Security 10).
9. `add-json` gets its JSON on stdin, and an address or argument that holds a secret needs a native
   confirmation before it is stored in clear (Security 3). Lists show the real program behind
   Peroun's wrapper (Security 2).
10. `headersHelper` is confirmed; the conditional about leaving headers out was removed.
11. Free text is redacted whole, before it is cut to its length bound (Security 1).
12. Every consent is the native dialog with "Cancel" first, answered only by its return value in
    the core; no webview window can grant consent (Security 3 and 5).
13. 2026-12-24: a URL path segment or a query key with no value that matches a token shape (a
    known token prefix, a JWT, or a run of 32 or more letters and digits) is masked too, and needs
    the confirmation (Security 2 and 3).
14. 2026-12-25: a remove reports its outcome in stable fields as well as in words. A remove
    without a scope that finds the server in several scopes fails with the error code
    `manyScopes`. A successful remove whose saved values stayed in the keychain carries
    `keychain: "left"` or `keychain: "notDeleted"`. Its message never names the agent's
    modified config file.

## Questions for the owner

Each has the drafter's recommendation.

1. **Placement.** Manager in a sidebar view with drill-down details, or in a workspace tab beside
   chats? Recommended: the sidebar view; it leaves panes untouched and matches the extension's
   in-place details.
2. **Background checks.** Checking MCP health starts local servers and contacts remote ones. Keep
   automatic checks off by default and only while the MCP tab is visible? Recommended: yes.
3. **Consent in the core.** Show a native confirmation before a plugin install, a new or changed
   local-program server, and a health command? Recommended: yes; it costs one extra click.
4. **Helper dependency.** Servers added through Peroun start through Peroun's keychain helper, so
   they stop working in a terminal if Peroun is removed. Accept? Recommended: yes; the alternative
   is plain-text secrets in the agent's config.
5. **Existing plain-text secrets.** Offer "Move values to the keychain" for servers added
   elsewhere in this plan? Recommended: no, a later task; Plan 3 shows them redacted.
6. **MCP on/off switch.** If the agent has no persistent on/off for a server, leave the row switch
   out and keep per-session "Turn off here"? Recommended: yes. *Superseded by amendment 1: no row
   switch, and "Turn off in this folder" in details.*
7. **Chat header indicator.** Add an MCP status marker to each chat header? Recommended: not in
   Plan 3; the activity bar marker and the manager cover it without touching the chat.
8. **Open sessions after a plugin change.** Offer "Reload open sessions" and never reload by
   itself? Recommended: yes, and ask again when a reload would cost an uncached request.
9. **Plugin options.** Leave plugin options and bundled-server settings to the agent's own panel
   in a terminal tab for Plan 3? Recommended: yes.
10. **Release.** Ship Plan 3 as 0.5.0? Recommended: yes.
