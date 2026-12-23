# Usability pass (Plan 2c)

Status: approved by the user on 2026-12-23 (feedback on 0.3.0, answered point by point before
planning).

## Intent

Version 0.3.0 gave Peroun its look. Daily use showed rough edges: strange folders offered when a
session starts, a mode menu that hides what "default" means, the model fixed to Claude-only fields,
slash commands missing until the first prompt, the mode shown in three places, a sidebar that
cannot be tidied, and Live sessions that pile up. This pass fixes them, keeps the app as light as it
is, and gives the brand a consistent identity from the Perun myth. Fast and lightweight stays the
first goal; looks come second.

## Goals

1. Starting a session offers clean recent folders plus the system folder dialog.
2. The mode menu shows real modes, Auto is the default for new sessions, and the session shows the
   mode it actually runs in.
3. Models are picked per session from what the provider offers; profiles hold one default model.
4. Slash commands, with descriptions, are available as soon as a session opens, at no token cost.
5. The mode appears once, in the composer.
6. Repository groups in the sidebar can be collapsed and hidden.
7. Live sessions stay tidy: a clean remove button, closed sessions leave after 60 minutes.
8. Working folders get a git repository by default.
9. File paths in chat are links, and chat diffs use VS Code-like colours with word-level marks.
10. Icons and colours follow one identity drawn from the Perun myth, with comfort first.

## Non-goals

The code and document viewers (Plans 4 and 5), plugins and MCP management (Plan 3), configuration
across projects (P8-T01), other providers (Plan 6). Their hooks in this pass: links that later open
in the viewer, a model list shape that other providers can fill.

## Anti-goals

- A permission mode applied that the user did not choose: Auto is the user's chosen default, and
  any other mode comes from the pill or the user's settings.
- Offering a mode that skips every permission check.
- Any extra model call (tokens) to list commands or models.
- A heavier start: initial JavaScript stays at or under 170 KB gzip.

## Design

### Folders (New session)

The repository list keeps recent folders, most recent first, and drops folders that no longer
exist, the system temporary directory and its subfolders, `/tmp`, `/private/tmp` and
`/private/var/folders`. A last entry "Choose folder…" opens the native folder dialog (Finder,
Explorer, GTK) through Tauri's official dialog plugin; the chosen folder is selected and joins the
recent list. A cancelled dialog changes nothing.

### Modes

The menu lists, in this order: **Auto** (a classifier approves or denies each permission request),
**Plan** (plans, makes no changes), **Accept edits** (file edits go through, the rest asks),
**Manual** (asks each time; the agent's `default`), and under **More**: **Don't ask** (denies
anything not pre-approved; `dontAsk`). `bypassPermissions` is never offered.

New sessions start in the mode set in Settings → Sessions → "Default mode for new sessions",
which is Auto unless the user changes it; resumed sessions too. When the agent reports that Auto is
not available (account, model or a managed policy such as `disableAutoMode`), the session starts
in the mode from the user's own Claude settings, and the pill says so ("Auto is turned off by your
organisation"). The pill always shows the mode the agent reports, never a placeholder: "Manual
(from your settings)" when it came from settings.

The mode appears only in the composer pill. The chat header's "Permission mode" select and the
status bar's "Mode: …" go away; the older tests that used the select move to the pill.

### Models

The composer gets a model picker beside the mode pill: the models the agent offers for this
session (`supportedModels()`), the current one marked, and an effort picker when the model
supports effort levels. Changing it applies to the running session. The list and the current
model come from the agent; none is hard-coded.

A connection profile holds one **Default model** (a model id, or "Provider's default"). The
Claude model-tier mapping (Opus, Sonnet, Haiku) moves into a collapsed **Advanced** group, shown
only for connections that use it (gateways). The shape is provider-neutral so other providers can
fill it later.

### Slash commands

When a session opens, the sidecar asks the agent for its command list (`supportedCommands()`)
and pushes it to the UI; later updates from the agent replace it. The suggestions show name,
description and argument hint. This is a local exchange with the agent process; it sends nothing
to the model, verified by a check that no API request happens before the first prompt.

### A git repository for every working folder

Settings → Sessions has "Create a git repository when a folder has none", on by default. When a
session starts in a folder that is not inside a git work tree, Peroun runs `git init` there first
(the user's git configuration decides the default branch; no files are added or committed) and the
chat shows "Created a git repository in <folder>". It never initialises the home folder, a
filesystem root, the system temporary folders, anything the folder filter drops, or an ancestor of
any of these; nor a system folder (`/Applications`, `/System`, `/Library`, `/usr`, `/etc`, `/opt`,
`/var`, `/bin`, `/sbin`, `/private`; on Windows the Windows, Program Files and ProgramData folders
and `C:\Windows\Temp`), its ancestors or anything inside it, unless the folder is strictly inside
the home folder. These folders are skipped silently. A folder inside a repository git cannot read
(for example one with dubious ownership) is skipped too, so no repository is nested in it. When git
is missing, including the macOS stub that only offers to install the developer tools, or the command
fails or takes more than five seconds, the session starts without a repository and the chat says
why. Turned off, sessions start in the folder as it is. The rules are recorded in
[ADR 0011](../adr/0011-git-init-guard.md).

### Sidebar groups

Each repository group has a disclosure button; its open state is remembered. A group menu offers
"Hide this repository"; Settings → Sessions lists hidden repositories with "Show". Search still
finds sessions in hidden groups and marks them as hidden.

### Live sessions

Each row keeps its remove button visible at any sidebar width (the title truncates first); the
button is the same quiet 16 px icon button as the tab close, with the tooltip "Remove from Live".
Closed sessions leave Live after 60 minutes (Settings → Sessions, "Remove closed sessions from Live
after": 15 min, 60 min, 4 h, never); a Failed session stays until it has been seen. The Live
heading has "Clear closed". Running or idle sessions are never removed or stopped automatically.

### File links

File paths in chat become links: tool rows (Read, Edit, Write and others with a path), diff headers,
and Markdown text that names an existing file inside the session's folder, including `path:line`. A
link opens document types (text, data, source, images, PDF, office documents without macros) with
the system default app, and reveals everything else in Finder or Explorer: scripts, installers,
apps, shortcuts, web pages, files with no extension, executable files, folders, aliases and files
bound to an app of their own. A secondary action always reveals. Paths outside the session folder
are not linked, and a click checks again that the file is still inside it. The rules are recorded in
[ADR 0010](../adr/0010-file-link-security.md). When the viewer arrives (Plans 4 and 5), the same
links open the file inside Peroun at the line, with the file's uncommitted git changes highlighted.

### Diff colours

Chat diffs (Edit, MultiEdit, Write) use colours close to VS Code: added lines on a green tint,
removed lines on a red tint, and the changed words inside a line on a stronger tint; a gutter bar
marks each changed line. The same diff component serves the code viewer later.

### Notifications in development

Run unbundled (`npm run dev`), macOS attributes notifications to the terminal that started the
binary. A debug bundle (`cargo tauri build --debug`, an `.app` with Peroun's bundle identifier)
shows Peroun's name and icon; the verification step uses it to check notifications and the badge.

### Identity (the Perun myth)

Perun is the Slavic god of thunder: lightning, the storm sky, the oak, the eagle, the axe, fire.
Colour roles: storm indigo for the accent, focus and links; lightning gold for "Needs you"; oak
green for "Finished"; fire red for "Failed"; ash and stone neutrals for surfaces. Every pair stays
at AA in both themes and every state keeps an icon and a word. The brand mark is an original
six-petal thunder rosette in a circle, used for the app icon source, the empty-state mark and the
About window; functional icons stay plain line icons. Eight-armed "kolovrat"-like signs are not
used (they resemble a swastika and are used by extremist groups).

## Constraints

Global constraints apply (licenses, no network, inert agent text, synthetic test data). Existing
roles and accessible names stay unless this spec removes the control (the header mode select,
the status bar mode). Budgets: initial JS ≤ 170 KB gzip, CSS ≤ 20 KB gzip.

## Calls made while writing this design (check these)

1. Resumed sessions start in the Peroun default mode too.
2. "Don't ask" sits under More; bypass is never offered.
3. The removal choices are 15 min, 60 min (default), 4 h and never.
4. Paths are linked only when they resolve inside the session folder and exist.
5. The model picker lives in the composer, not the header.
