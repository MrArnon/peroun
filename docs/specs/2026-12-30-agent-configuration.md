# Agent configuration across sessions (Plan 8)

Status: decided on 2026-12-27 by the coordinator under the owner's delegation ("choose the
recommended option every time"). Every call is listed as decision — why — cost if wrong in
[Decisions](#decisions); the owner reviews them later. The probe P8-S1 may amend passages; its
rulings go under [Amendments from P8-S1](#amendments-from-p8-s1).

## Intent

The default agent reads its configuration from files at several levels: instructions and memory,
a settings file with permissions, environment, model, status line and hooks, and folders of
agents, commands, skills and output styles, in its config directory and in each project's
`.claude/` folder, with a managed policy above them and the session's own command line on top.
Today the owner edits them in a terminal and learns which one wins by trial. Plan 8 gives them
one place in Peroun: every level shown in its precedence, the effective value of each setting
with the level it comes from, forms for the settings Peroun understands, hooks listed, added,
edited, turned off and on and test-run with sample input, the Markdown files opened in Peroun's
editor, and every save checked, shown as a diff, backed up and announced to the open sessions it
affects, with which of them need a restart.

The agent stays the reader of its files and Peroun the careful writer: nothing changes the
agent's behaviour except files the owner reviewed before saving.

## Goals

1. **Every level in its place.** For "Everywhere" (the user level) or a folder Peroun knows, the
   view shows the levels from the highest: managed (read-only), command line (the session's own,
   read-only), local, project and user, each with its files, whether they exist, and why a level
   cannot be written.
2. **Effective settings with their source.** Each setting the view shows names the level whose
   value wins, the levels it overrides, and for lists and hooks every level that adds to them, as
   the agent's own merge engine reports it.
3. **Forms for what Peroun understands.** Permission rules (allow, ask, deny), the default
   permission mode, extra folders, environment variables, the model, the status line command and
   the output style, per writable level; every other key is shown and kept as it is.
4. **Hooks.** Listed by event with their level, matcher and command; added, edited and removed;
   turned off and on one at a time and all at once; test-run with sample input after a native
   confirmation that shows the exact command, in an empty scratch folder, with a time limit and
   output caps and without Peroun's secrets.
5. **Files in the editor.** Instructions (`CLAUDE.md` and its local twin), project memory, agents,
   commands, skills and output styles are listed per level with their names and descriptions,
   opened in Peroun's editor, created from a small template and deleted after a backup.
6. **Safe saves.** Every write is checked before it happens (the file still parses, the keys Peroun
   knows have the right shapes, the front matter is well formed), shown as a diff of the file with
   secret values masked, asked about in a native dialog when it adds or changes a command the
   agent runs, written atomically with a conflict check by hash and the file's line ends kept, and
   backed up first; a backup can be restored through the same path.
7. **Open sessions told.** After a save, each open session of the default agent that the change
   reaches gets a line saying what changed and whether it applies now or after a restart, and the
   session menu offers "Restart session".
8. **Light.** Initial JavaScript stays within the gate (170 KiB gzip -9, 174,080 B) with the
   plan's share capped, and every new view is a lazy chunk with a budget.

## Non-goals

- Other agents' configuration (the agents Plan 6 added): none of them exposes its configuration
  through the protocol beyond the session options Plan 6 already shows, so reading their files is
  Plan 8b (Decision 24).
- The agent's other state file (its user config with the MCP servers it keeps for each folder) and
  MCP servers in general: Plan 3's manager owns them, and the view links to it.
- Items that plugins bring (their hooks, agents, commands and skills), the files beside a skill's
  `SKILL.md` (scripts and resources), imports inside instruction files, rules folders the probe
  does not confirm, and keyboard settings: Plan 8b.
- Changing a managed policy, or anything outside the config directory and a known folder's project
  configuration (Section 8).
- A settings editor for every key the agent has: keys outside the forms are shown and kept, and
  edited as text when the file holds no secret value.
- Watching the config files while the view is closed, or announcing changes made outside Peroun.

## Anti-goals

- A save the owner did not review: every write goes through the review dialog (or the editor's
  review before save), and a command the agent will run is confirmed in a native dialog the
  webview cannot answer.
- A secret value shown: environment values whose name or value looks like a secret are masked in
  every list, form, diff, backup listing and error, as Plan 6 masks agent output; a settings file
  that holds one never opens as plain text.
- A hook test-run that touches the owner's work or keys: it runs in an empty scratch folder,
  without Peroun's keychain values, connection profiles or session variables, and is stopped at
  its limit.
- A write outside the agent's config directory, a known folder's `.claude/` folder and that
  folder's two instruction files, or into a managed policy; a link that leads outside them is
  read-only.
- Lost formatting or lost keys: a form edit changes only the bytes of the values it changes, and
  every key Peroun does not know survives byte for byte.
- The owner's real configuration in a test or a probe: tests use temporary folders and synthetic
  files; the probe runs the real agent only with a temporary home and config directory and a fake
  model service on `127.0.0.1`.
- A heavier first paint, or a network connection: Peroun opens none for this feature; a hook the
  owner test-runs may, as it would in a session.

## Approaches considered

### How writes happen: Peroun writes the files through its write rule (chosen), the agent's command-line tool, or a hidden session

Plan 3 rejected writing the agent's files directly because its command-line tool already had
commands for plugins and MCP servers. For instructions, memory, permissions, environment, model,
status line, hooks, agents, commands, skills and output styles it has none that write a file: its
interactive commands do it inside a session, and a hidden session would start every hook and
server Plan 3 kept from running. So Peroun writes them itself, and pays Plan 3's costs with the
guards Plan 5 built for the editor: a hash check against the bytes read (the agent may be writing
too), atomic replace, line ends kept, a backup before each write, strict checks of the keys it
edits and none of the rest touched. The format risk stays: a key whose shape changes in a release
is caught by the checks (the save is refused, never guessed) and the probe pins the shapes.

### Precedence: the agent's own merge engine in the sidecar (chosen), or Peroun's own rules

The agent's library already exports the merge it applies (`resolveSettings`, which Plan 2's model
and mode pills read through `sidecar/src/claude/settings.ts`), with every level's settings and the
effective result, the managed policy and, on Windows, the registry policy included. Asking it which
level sets which key follows the agent's rules as they change; rules of Peroun's own would drift.
The sidecar answers key paths and a few plain values only; the core reads the files for the values
it shows, so no environment value crosses the sidecar's pipe (Decision 6).

### Edits to settings files: span edits that keep the text (chosen), or writing the whole file again

Writing the parsed value back reorders keys, changes indentation and number spelling, and shows
the owner a diff of the whole file. A small parser that records where each value sits lets Peroun
replace, insert or remove one value in place, in the file's own indentation and line ends, and
parse the result again to check that it means what the form asked. It is a few hundred lines in
the new crate and needs no dependency.

### Where it lives: an activity bar view with drill-down (chosen), a Settings section, or a workspace tab

Plan 3 put its manager in the activity bar with details in place, beside any chat; the owner kept
that call. The same shape here keeps panes free for the files the view opens in the editor, which
is where long texts belong. A Settings section is too narrow for three tabs of lists, and a
workspace tab would hide the chat the change is for. The view costs one shared icon (the set's
24th, its cap) and an activity bar item in the first chunk.

### Turning one hook off: Peroun's record and the hook removed (chosen), a key of Peroun's in the settings file, or only the agent's switch for all hooks

The agent has one switch for all hooks (`disableAllHooks`) and none for one hook. A key of
Peroun's own inside the agent's settings file could be refused by a later release's checks. So
turning a hook off removes it from the file, through the same reviewed save, and keeps its exact
JSON in Peroun's own `agent-config.json`; turning it on puts it back where it was. The switch for
all hooks is offered as well.

### Other agents: Plan 8b (chosen), or a read-only listing now

The protocol Plan 6 speaks carries a session's modes, models and options, which the chat already
offers, and nothing about an agent's own files. A listing would mean one reader per agent's
private format, the cost Plan 6 deferred for history. The view says in one line that other agents
keep their own configuration; Plan 8b reads their files where their makers document them.

## Research

Read on 2026-12-27 from the agent's documentation of settings, memory, hooks, subagents, slash
commands, skills and output styles, and from Peroun's own code (`peroun_paths::claude_home`,
`sidecar/src/claude/settings.ts`). P8-S1 confirms every row against the installed agent, in a
temporary home and config directory with a fake model service, before anything is built on it;
a row it changes is amended here. `<config>` is the agent's config directory (`CLAUDE_CONFIG_DIR`
when set and not empty, else `.claude` in the home folder) and `<project>` a known folder.

### Locations

| Level | What | Where (as read) |
| --- | --- | --- |
| Managed | settings | macOS `/Library/Application Support/ClaudeCode/managed-settings.json`; Linux `/etc/claude-code/managed-settings.json`; Windows `C:\Program Files\ClaudeCode\managed-settings.json` (older releases `C:\ProgramData\ClaudeCode\managed-settings.json`); on Windows also a registry policy |
| Managed | instructions | `CLAUDE.md` in the same folder |
| Command line | settings | the session's own flags: the model, the permission mode and the connection profile's settings that Peroun passes (Plan 2) |
| Local | settings | `<project>/.claude/settings.local.json` |
| Local | instructions | `<project>/CLAUDE.local.md` |
| Project | settings | `<project>/.claude/settings.json` |
| Project | instructions | `<project>/CLAUDE.md` or `<project>/.claude/CLAUDE.md` |
| Project | agents, commands, skills, output styles | `<project>/.claude/agents/*.md`, `.claude/commands/**/*.md` (a subfolder is a namespace), `.claude/skills/<name>/SKILL.md`, `.claude/output-styles/*.md` |
| User | settings | `<config>/settings.json` |
| User | instructions | `<config>/CLAUDE.md` |
| User | agents, commands, skills, output styles | `<config>/agents/*.md`, `<config>/commands/**/*.md`, `<config>/skills/<name>/SKILL.md`, `<config>/output-styles/*.md` |
| User (per project) | memory | `<config>/projects/<slug>/memory/` with `MEMORY.md` and topic files, where `<slug>` is the project path with every character outside `[A-Za-z0-9-]` replaced by `-` (as the agent names its session folders under `<config>/projects/`; P8-S1 confirms) |
| — | rules folders | `<config>/rules/**/*.md` and `<project>/.claude/rules/**/*.md` in recent releases; listed only if P8-S1 finds the installed agent reads them (Decision 19) |

### Precedence (as read)

| What | Rule |
| --- | --- |
| Settings, one value (`model`, `permissions.defaultMode`, `outputStyle`, `statusLine`, an `env` variable) | managed, then command line, then local, then project, then user: the highest level that sets it wins |
| Permission rule lists, extra folders | every level adds its entries; a matching deny wins over ask, ask over allow |
| Hooks | every level's hooks run, unless managed policy allows managed hooks only or a level turns all hooks off |
| Instructions and memory | every file found is read at the session's start, from the most general to the most specific |
| Agents, commands, skills, output styles of one name | project over user (P8-S1 confirms for each kind, and for commands whether the agent refuses the clash instead) |

### Settings keys the forms edit

| Key | Shape |
| --- | --- |
| `permissions.allow`, `permissions.ask`, `permissions.deny` | lists of rule strings such as `Bash(npm run test:*)` or `Read(./secrets/**)` |
| `permissions.defaultMode` | `default`, `acceptEdits`, `plan` (and `bypassPermissions`, shown, never offered; Decision 14) |
| `permissions.additionalDirectories` | list of folder paths |
| `env` | object of string values |
| `model` | a model name or alias |
| `statusLine` | `{ "type": "command", "command": "…", "padding": n }` |
| `outputStyle` | an output style's name |
| `hooks` | `{ "<Event>": [ { "matcher": "…", "hooks": [ { "type": "command", "command": "…", "timeout": s } ] } ] }` |
| `disableAllHooks` | `true` or absent |

Keys that make the agent run a command: `hooks.*.command`, `statusLine.command`, and those P8-S1
lists from the agent's documentation (`apiKeyHelper` and the credential refresh commands at
least). Adding or changing one needs the native confirmation (Section 8).

### Hooks

| Fact | As read |
| --- | --- |
| Events | `PreToolUse`, `PostToolUse`, `Notification`, `UserPromptSubmit`, `Stop`, `SubagentStop`, `PreCompact`, `SessionStart`, `SessionEnd`; P8-S1 lists any others the installed agent fires |
| Matchers | tool names or a pattern for `PreToolUse` and `PostToolUse`; `manual` or `auto` for `PreCompact`; `startup`, `resume`, `clear` or `compact` for `SessionStart`; none for the rest |
| Input | JSON on standard input: `session_id`, `transcript_path`, `cwd`, `hook_event_name`, and per event `tool_name`, `tool_input`, `tool_response`, `prompt`, `message`, `stop_hook_active`, `trigger`, `source`, `reason` |
| Result | exit 0 continues (standard output may hold a JSON decision; for prompts and session starts it is added as context); exit 2 blocks and gives standard error to the agent; any other code is a non-blocking error shown to the user |
| Time limit | 60 s unless the hook sets `timeout` |
| How it runs | through a shell, with `CLAUDE_PROJECT_DIR` set; P8-S1 records which shell on each system |
| Hook types | `command`; P8-S1 records others (a prompt type), which Peroun lists and does not edit |

### When a change reaches a running session (expected; P8-S1 measures)

| Category | Expected | Notice |
| --- | --- | --- |
| Instructions, memory | read at a session's start | restart |
| Permissions | read again when the settings file changes | applies now |
| Environment, model, output style | read at start | restart |
| Hooks | taken at start | restart |
| Status line | read again when the settings file changes | applies now |
| Agents, output style files | read at start | restart |
| Commands, skills | read again when their folder changes | applies now |

Restarting a session means closing it and resuming it by its id; P8-S1 checks that a resumed
session reads every category again. A category P8-S1 cannot settle is treated as "restart".

## Design

### Architecture

```text
Webview                                Rust core                               Sidecar
Activity bar: Agent configuration ──► config_overview {folder}  ─► peroun-config:     config/resolve {cwd}
  ConfigView (lazy): Settings,          levels, scan, front matter,  locations,  ──►  resolveSettings
  Hooks, Files tabs                     masked values, provenance    documents,      (the agent's
  ConfigForms, HookEditor (lazy)  ──► config_preview → Preview      span edits,      merge): key
  ConfigDiff (lazy review dialog) ──► config_save {previewId}:      checks           paths per level
Editor tab (Config origin)        ──►   consent (native), backup,  config/ in the host:
  beforeSave → config_check             peroun_edit save, notices  write rule, backups,
Session menu: Restart session      ◄── agent://event notice         hooks, test-run runner
```

The crate `peroun-config` is pure: it knows the locations, reads and scans files, parses settings
with spans, applies edits, checks shapes and front matter, finds hooks and masks secret values. The
host's `config/` folder holds the commands, the ids the webview uses instead of paths, the write
rule, previews, backups, the disabled-hook record, the test-run runner, the native dialogs and the
notices to sessions. The sidecar gains one method that asks the agent's merge engine which level
sets which key.

### 1. Levels and locations

- **Roots.** `peroun_config::roots(env, project)` gives the config directory
  (`peroun_paths::claude_home`), the managed folders of the running system (both Windows folders,
  the first that exists read), and, with a project, its canonical folder. A project must pass
  `check_known` (a known repository or an open session's folder, as Plan 3's folders); anything
  else answers "Not a folder Peroun knows".
- **Levels.** `Level` is `managed`, `commandLine`, `local`, `project` or `user`, shown in that
  order, highest first. Managed and command line are read-only; local and project exist only with
  a folder; user always.
- **What each level holds.** Per level the view lists its settings file and its instruction file
  (present or not), and its agents, commands, skills and output styles; the project level also
  lists the project's memory folder (which lives under `<config>/projects/`). Each file is found
  by name only, never by following a link out of its root: a file or folder that is a link whose
  target lies outside the level's root is listed with "Links outside the agent's folders; edit it
  where it lives" and read-only (Decision 11). Folders are read one level deep, commands four
  (namespaces), skills one (`<name>/SKILL.md`), with the caps of the Limits table; an unreadable
  entry is counted, never fatal.
- **Names and descriptions.** An agent's, command's, skill's or output style's name comes from its
  file (the file name without `.md`, a skill's folder name, a command's namespace joined with `:`),
  its description from the front matter's `description` (cut to 500 characters, cleaned of
  control and hidden formatting characters, shown as text). A file whose front matter does not
  parse is listed with its problem.
- **Shadowed items.** An item of one kind and name at more than one level is marked at each lower
  level "Overridden by Project" (or the level that wins, by the precedence P8-S1 confirms).
- **Command line.** With a folder chosen and an open default-agent session in it, the level shows
  that session's model, permission mode and connection profile name, from `LiveSession`; else
  "Set for each session: the model, mode and connection you choose when you start one".

### 2. The view

- **Place.** A new activity bar item, "Agent configuration", after "Plugins and MCP", opens a
  sidebar view (the lazy `ConfigView`), with drill-down details and a Back button in place, as
  Plan 3's manager does. Its icon joins the shared set as the 24th.
- **Top.** A Folder selector: "Everywhere" (the user level and the managed policy) and the folders
  Peroun knows; then three tabs, **Settings**, **Hooks** and **Files**; then a status line ("Read
  2 min ago", "Reading…", or the last error) and Refresh. The view reads when it opens, when the
  folder changes, on Refresh and after each save; while it is visible it compares the stamps of
  the files it read every 5 s and reads again when one changed.
- **Settings tab.** A "Levels" list (each level's name, its files with present or "Not present",
  and a read-only reason), then the sections Permissions, Environment, Model, Status line, Output
  style and Other keys. Each section shows the effective value and the level it comes from ("from
  Project"), the values it overrides ("User sets `opus`; overridden"), and for lists every level's
  entries with the level beside each. "Edit" on a section opens its form (the lazy `ConfigForms`)
  for a level the owner picks among the writable ones. Other keys lists each key path with its
  level and value (masked where it looks secret), and per writable level "Open as text", which
  opens the file in the editor unless it holds a secret value (Section 7).
- **Hooks tab.** Events in the agent's order, each with its hooks: level, matcher (or "every"),
  the command in code style (redacted as Plan 3's arguments are), timeout, an on/off switch, and
  "Edit", "Test run" and "Remove"; turned-off hooks stay listed, marked "Off". "Add hook" opens
  the hook form (the lazy `HookEditor`). A line per level offers "Turn off all hooks at this
  level" (`disableAllHooks`). When the managed policy allows managed hooks only, or a level turns
  all hooks off, the tab says so above the list.
- **Files tab.** Groups Instructions, Memory, Agents, Commands, Skills and Output styles; each row
  has the name in code style, its level, its description and the shadow mark; selecting a row
  opens the file in an editor tab (Section 7). Each group has "New…" (a name and a level) and
  each row "Delete" and "Backups…".
- **Review dialog.** Every save from a form, a switch, a new file, a delete or a restore opens the
  lazy `ConfigDiff` dialog: the file's label and path, the diff of the masked text in the Changes
  view's style, the problems that stop the save (Save disabled), the open sessions it reaches and
  whether they need a restart, and "Cancel" and "Save". An editor tab of a config file opens the
  same dialog before its save.
- **Other agents.** One line under the levels: "Other agents keep their own configuration."
- **Text.** In-app text names no product or brand: "the agent", and file names, keys, commands and
  paths in code style. Everything from a file renders as text nodes, with hidden bidirectional
  characters shown as visible marks.
- **Accessibility.** Tabs, switches, the drill-down and the dialog follow the WAI-ARIA patterns;
  focus moves to the details heading and back to the row; the review dialog's diff is a region
  named after the file; colour is never the only signal (levels and states are words).

### 3. Reading and precedence

- **Overview.** `config_overview(folder)` reads every level's files within the Limits table, and
  answers the levels, the items of each kind with an id per file, the masked settings of each
  level (Section 4's `SettingsView` without the forms), the hooks, and the provenance below. It
  never answers a secret value or a path the webview may send back: rows carry ids (`cfg-<n>`,
  kept for the app run, at most 4,096) that the core maps to canonical paths.
- **Provenance.** The core asks the sidecar `config/resolve { cwd }` (the project folder, else the
  home folder) and the sidecar calls the agent library's `resolveSettings` with the setting
  sources Peroun's sessions use (`user`, `project`, `local`) and, on Windows, the registry policy,
  within 10 s. It answers, per tier the library reports (`user`, `project`, `local`, `flag`,
  `managed`, `policy`), the tier's file path when it names one and the key paths the tier sets
  (`model`, `permissions.allow`, `env.NAME`, `hooks.PreToolUse`), never a value; and the
  effective `model`, `permissions.defaultMode` (after the library's filter of escalating modes),
  `outputStyle`, `disableAllHooks`, `allowManagedHooksOnly` and `allowManagedPermissionRulesOnly`
  when they are plain strings or booleans. A time-out or an error answers `null` with the reason,
  and the view falls back to the order of the Research table, saying "The agent's own order could
  not be read; this is the documented order".
- **Values.** The values the view shows come from the files the core read, masked (Section 4),
  so the sidecar's answer decides only which level wins.

### 4. Settings forms and edits

- **Parsing.** `peroun_config::document::parse(text)` parses JSON (UTF-8, with or without a BOM,
  LF or CRLF) into a tree that records the byte span of every key and value, up to 64 levels deep
  and 1,048,576 B; a file past either is shown "Too large to edit here" and read-only. Duplicate
  keys are refused for editing ("This file sets `model` twice; edit it as text"), since which one
  the agent takes is not Peroun's to guess. A file that does not parse shows the parser's line,
  column and message, and its level is read-only until it parses.
- **Masking.** An `env` entry is masked (`•••`, the mask Plan 3's redaction uses) when its name looks
  secret (`peroun_cli::mcp::is_secret_name`) or its value does (`peroun_cli::mcp::is_secret_value`:
  a known token prefix, a JWT, a run of 32 or more letters and digits, user info in a URL, a
  `Bearer` or `Basic` value); any other string value in the file is masked by the same value test.
  A masked value never leaves the core: forms show "Hidden", with "Replace value" (write-only),
  and diffs show `•••` on both sides.
- **Forms.** Each form edits one level's file:
  - *Permissions*: three lists (Allow, Ask, Deny) of rule strings, added, edited, removed and
    reordered; the default mode (`default`, `acceptEdits`, `plan`, or "Not set"); extra folders,
    each picked in the core's folder dialog or typed as an absolute path.
  - *Environment*: rows of name and value; a masked value can be replaced or the row removed,
    never shown; a new value that looks secret asks in a native dialog: "This looks like a secret.
    It will be stored in clear in the agent's settings file and given to every session. A
    connection profile keeps it in the system keychain instead." with "Cancel" first and "Save
    anyway" (as Plan 3's Security 3).
  - *Model*: a model name or alias, or "Not set".
  - *Status line*: the command and its padding, or "Not set".
  - *Output style*: the names the Files tab found at every level, or "Not set".
- **Edits.** A form sends `SettingsEdit`s (`set` a key path to a JSON value, `remove` a key path,
  `insert` into a list at an index, `removeAt` a list index), never a whole file.
  `peroun_config::document::apply(text, edits)` changes only the spans those edits name: a new
  member is inserted after the last member of its object in the object's own indentation (two
  spaces when the file has none), a removed one takes its comma, and the file's line ends and final
  line end are kept. The result is parsed again, and `apply` fails unless the new tree equals the
  old one with exactly the edits applied.
- **Checks.** `peroun_config::check::settings(value)` checks every key the forms edit against the
  Research table's shapes and the Limits table, and the hook shapes of Section 5; a problem names
  its key path and what is wrong ("`permissions.allow[3]` is not a string"). Keys it does not know
  are left alone and listed as "Not checked by Peroun". A save with any problem is refused.
- **Previews.** `config_preview(target, edits, baseHash)` applies the edits to the file as read
  (a missing file starts as `{}` plus a final line end), checks the result, and answers a
  `Preview`: an id, the diff of the masked old and new text, the problems, the commands the change
  adds or changes (to confirm), and the sessions it reaches. The core keeps the new bytes under the
  id, at most 16 previews, each for 10 minutes; `config_save(previewId)` writes exactly those bytes
  (Section 8). An edit to a masked value carries no value from the webview except a replacement,
  so the core's own copy of the file decides what is kept.

### 5. Hooks

- **Reading.** `peroun_config::hooks::of(level, value)` lists each hook of a level's `hooks` object:
  its event, its group's matcher (absent, empty or `*` means "every"), its type, command and
  timeout, its position (group and index) and its id, the first 16 hex digits of the SHA-256 of
  the level, the folder, the event, the matcher and the hook's JSON as the file holds it. An event
  Peroun does not know, a type other than `command`, or a member it does not know is listed
  "Not edited here" and kept as it is.
- **Adding and editing.** The hook form takes the level, the event (from the known list), the
  matcher (offered for the events that have one, with the values the Research table names as
  suggestions), the command (1 to 8,192 characters, no NUL) and the timeout (1 to 3,600 s, or the
  agent's default). A new hook joins the group with the same matcher, or a new group at the end of
  the event's list; an edit changes only that hook's members. Each save goes through a preview and,
  because it adds or changes a command, the native confirmation of Section 8.
- **Removing.** Removes the hook from its group, and the group when it becomes empty, and the
  event when it has no group left; reviewed like any save, with no native dialog (it adds no code).
- **Off and on.** Turning a hook off is a reviewed save that removes it, after which Peroun keeps a
  record in `agent-config.json` in its own config folder: the level, the folder, the event, the
  matcher, the hook's exact JSON and when it was turned off. The Hooks tab lists records as "Off"
  hooks in their place. Turning one on inserts the JSON back into the group with that matcher (a
  new group at the end when there is none), through a preview and the native confirmation, since it
  makes the command run again; the record goes only once the save is written. At most 1,000
  records; the file is read only up to 1,048,576 B and written atomically, and a file that does not
  parse is set aside as Plan 3's `extensions.json` is (`.corrupt-<ms>`, the newest three kept) and
  the run starts with no records, saying so once.
- **All hooks.** "Turn off all hooks at this level" sets `disableAllHooks: true` in that level's
  file and "Turn them on" removes the key; both are reviewed saves. Per-hook records are kept apart
  from it.

### 6. Test-running a hook

- **What runs.** "Test run" on a hook opens a panel with the sample input for its event: the fixture
  P8-S1 recorded from the real agent for that event, with Peroun's synthetic values (a session id
  `00000000-0000-4000-8000-000000000000`, a transcript path and `cwd` inside the scratch folder,
  `tool_name` `Bash` and `tool_input` `{"command":"echo sample"}` where the event has a tool). The
  owner may edit it; it must parse as JSON and be at most 65,536 B. "Run" asks the core.
- **The confirmation.** The core shows a native dialog the webview cannot answer: "Run this hook
  command now? It runs as you with the sample input, in an empty scratch folder, for at most 60
  seconds, without Peroun's keys or connection settings." with the exact command below in full
  (each hidden or control character shown as its code, so what is shown is what runs), "Cancel"
  first (the default) and "Run". Every test-run asks; nothing is remembered.
- **How it runs.** One test-run at a time. The core makes a new scratch folder in the app's temporary
  folder (`hook-run-<16 hex digits>`, `0700` on Unix), writes an empty transcript file in it, and
  starts the shell P8-S1 found the agent uses (on Unix `/bin/sh -c <command>` as one argument list,
  on Windows the program P8-S1 records, else "Test runs need the shell the agent uses, which was not
  found"), with the scratch folder as its working folder, the sample on its standard input (then
  closed), and the environment of the sidecar (the login shell's, Plan 6) less Peroun's session
  variables, the loader variables, every variable a connection profile sets and every variable whose
  name or value looks secret (Section 4), plus `CLAUDE_PROJECT_DIR` set to the scratch folder. On
  Unix the shell leads its own process group. The limit is the hook's own timeout or 60 s,
  whichever is lower; at the limit the group gets `SIGTERM`, then `SIGKILL` 1 s later (`taskkill /T
  /F` on Windows, as `guard::kill_tree`). Standard output and standard error are each kept to their
  first 65,536 B, the rest read and counted, so a chatty command never blocks; the folder is
  removed after.
- **What it shows.** The exit code (or "Stopped at the time limit"), the duration, both outputs
  cleaned of ANSI and control characters and masked as agent output is (environment values of 8
  characters or more, and the token shapes), whether each was cut, and what the agent would do:
  "Continues", "Continues; adds the output as context" (for the events that do), "Blocks; the agent
  sees the error output" (exit 2), "A non-blocking error the agent shows you" (any other code), and
  a decision parsed from JSON output (`decision`, `continue`, `stopReason`, the event's
  `hookSpecificOutput` fields) shown as text.
- **What it does not do.** It never runs a hook of the managed level (shown, not runnable), a
  turned-off hook's record, or a hook whose type is not `command`; it never passes a keychain value,
  a profile, the owner's folder or a real session's transcript.

### 7. Files in the editor

- **Opening.** Selecting a file row calls `config_open(itemId)`, which grants the file to the viewer
  with a new origin, `Config`, and answers its canonical path; the workspace opens that path in an
  editor tab in mode `"edit"` with `config: true`, as the file tree opens files, and the viewer's
  access rule admits it as a file granted earlier in the run. Plan 5's editor does everything else:
  highlighting, find, line ends, encodings, the conflict bar, unsaved-text guards.
- **Settings as text.** "Open as text" opens a level's settings file the same way, unless the file
  holds a value that would be masked: then it answers "This file holds values that look like
  secrets, so it opens only in the forms". A managed file and a file that links outside its root
  open read-only, with their reason as the editor's read-only line.
- **Before a save.** For a `Config` tab, the editor's Save first calls `config_check(id, text,
  lineEnds)`: the core encodes the text as the save would, checks it (JSON settings by Section 4's
  checks; Markdown by its front matter: an opening `---` line must be closed, every field line is
  `key: value` or a list item, at most 50 fields, and an agent needs `name` and `description`), and
  answers the problems, the diff of the masked texts, the commands added or changed and the
  sessions reached. The lazy `ConfigDiff` dialog shows it; "Save" then calls `editor_save` as
  today, which for a `Config` id checks again, asks the native confirmation when commands changed,
  backs up and writes (Section 8). A save with problems is not offered; "Cancel" returns to the
  text. A front matter Peroun cannot read is a warning, not a problem, outside agents.
- **New files.** "New…" asks a name (`^[a-z0-9][a-z0-9-]{0,63}$`; commands may add namespace
  folders, each a name of the same form, at most three) and a writable level, and the core creates
  the file from a fixed template, never replacing one that exists ("A file of that name exists"),
  after the review dialog: an agent `---\nname: <name>\ndescription: \n---\n\n`, a command
  `---\ndescription: \n---\n\n`, a skill the folder `<name>` with `SKILL.md`
  `---\nname: <name>\ndescription: \n---\n\n`, an output style
  `---\nname: <name>\ndescription: \n---\n\n`, an instruction file empty. The new file opens in an
  editor tab. Instructions and memory files have fixed names, so their "New…" asks only the level.
- **Deleting.** "Delete" asks in the webview ("Delete `reviewer.md` from User? A backup is kept."),
  then the core backs the file up and removes it; a skill is deleted only when its folder holds
  `SKILL.md` alone ("This skill has other files; delete it in your file manager"); a memory folder
  is never deleted, only its files.
- **Project instruction files.** `<project>/CLAUDE.md`, `<project>/CLAUDE.local.md` and
  `<project>/.claude/CLAUDE.md` open with the `Config` origin too, so their saves are checked and
  backed up the same way (they are already writable through Plan 5's rule; Decision 10).

### 8. The config write rule

#### Security

- **Where.** A config write (a preview's save, an editor save of a `Config` id, a new file, a
  delete, a restore) lands only on a canonical path, every link resolved, inside one of:
  1. the agent's config directory, canonical, when it is an existing folder;
  2. `<project>/.claude/` of a folder that passes `check_known` at the time of the write;
  3. exactly `<project>/CLAUDE.md` or `<project>/CLAUDE.local.md` of such a folder.
  No component of the path is `.git`; the managed folders are never written, and a path inside one
  is refused even when it also lies inside a root above. A folder Peroun creates (`agents/`,
  `commands/<ns>/`, `skills/<name>/`, `output-styles/`, `<project>/.claude/`) is created one level
  at a time below an existing root folder, never through a link. Every refusal is one fixed line:
  "This file is outside the agent's configuration folders", "Managed settings are read-only",
  "This file links outside the agent's folders; edit it where it lives".
- **What is checked again.** At the write the core reads the file again (bounded by its limit),
  compares its SHA-256 with the preview's or the editor's base and answers a conflict when they
  differ ("The file changed since it was read; review it again"), then runs the checks of Sections 4
  and 7 on the bytes it is about to write; nothing the webview sends is written without passing
  them.
- **Commands.** The core compares the commands the agent would run (Research, "Keys that make the
  agent run a command") in the old and the new file; when one is added or changed it shows a native
  dialog before anything is written: "Save a command the agent will run?" with each new or changed
  command in full (hidden and control characters shown as their codes) and where it runs ("A
  `PreToolUse` hook at Project level", "The status line at User level"), "Cancel" first (the
  default) and "Save". The answer is the dialog's return value in the core (Plan 3's ADR 0012
  rule). Removing a command asks nothing.
- **Writing.** A replace goes through `peroun_edit::save::save` (atomic replace through a temporary
  file in the same folder, the conflict check again before the rename, permission bits kept, hard
  links refused on Unix, retries on Windows); a new file through `peroun_edit::save::create`, which
  creates it exclusively (never following a link) with `0600` for a settings file and the folder's
  default for the rest, writes, flushes and, on Unix, flushes the folder; a delete removes the file
  after its backup. Form edits keep the file's line ends (Section 4); editor saves keep Plan 5's
  rule. One config write runs at a time (a lock in the host).

#### Backups

- Before every replace, delete and restore, the core copies the file's current bytes into
  `<app data>/config-backups/<id>/`, where `<id>` is the first 16 hex digits of the SHA-256 of the
  canonical path, beside a `path` file holding that path, as `<ms>[-<n>].bak`; folders `0700` and
  files `0600` on Unix. A copy equal to the newest backup is not made again. The newest 10 per file
  are kept, and all backups together at most 67,108,864 B, the oldest removed first. Backups are
  never written inside the config directory or a project.
- "Backups…" on a file lists its backups (time and size); choosing one opens a preview of the
  restore (the masked diff from the file now to the backup), and "Save" writes it through the
  write rule, backing up the current file first. "Delete backups" removes that file's backups.
- A backup of a settings file holds what the file held, secret values included, in clear, as the
  file does; it never reaches the webview except as a masked diff.

### 9. Telling open sessions

- **What changed.** After a write the core compares the old and new file: for a settings file the
  categories whose keys changed (permissions, environment, model, status line, output style,
  hooks, other), for a Markdown file its kind (instructions, memory, agent, command, skill, output
  style).
- **Which sessions.** Open sessions of the default agent (`agentId` absent): every one for a change
  at the user level; for the project and local levels and for project memory, those whose canonical
  folder is the project or inside it.
- **The line.** Each such session gets one `notice` event, through the host as any agent event, so
  the chat shows it with no new code: "Agent configuration changed (hooks, model). Restart the
  session to use it: Session menu, Restart session." when a category needs a restart by
  `peroun_config::applies` (P8-S1's table), else "Agent configuration changed (permissions); this
  session uses it now.". One line per session per write.
- **Restart.** The sidebar's session menu gains "Restart session" for an open default-agent session:
  it closes the session and resumes it by its id in the same tab, carrying the chat as Plan 2's
  restart does; it is disabled during a turn with "Stop the agent first".

### Limits

Each limit is a named constant of `crates/peroun-config/src/limits.rs`, or, for a row marked
(host), of `app/src-tauri/src/config/types.rs`, or (sidecar) of `sidecar/src/claude/config.ts`.
P8-T02's `config_limits_match_the_spec` compares every one with this table, and the UI's form
checks import the same numbers from `app/ui/src/config/limits.ts`, which P8-T02's
`ui_limits_match_the_core` compares. Characters are code points; bytes are UTF-8. Every limit has
a test at N and N + 1 in the task that enforces it.

| What | Limit | Constant |
| --- | --- | --- |
| A settings file read or edited | 1,048,576 B | `MAX_SETTINGS_BYTES` |
| JSON nesting | 64 levels | `MAX_JSON_DEPTH` |
| A Markdown file opened or checked | 10,485,760 B (the editor's text limit) | `peroun_edit::text::TEXT_LIMIT` |
| Front matter read when listing | the first 65,536 B | `MAX_FRONT_MATTER_BYTES` |
| Front matter fields | 50 | `MAX_FRONT_MATTER_FIELDS` |
| A description shown | 500 characters | `MAX_DESCRIPTION_CHARS` |
| Items of one kind at one level | 1,000, then "and N more" | `MAX_ITEMS_PER_KIND` |
| Folder entries read for one level | 20,000 | `MAX_SCAN_ENTRIES` |
| Command namespace depth | 4 folders when listing, 3 when creating | `MAX_LIST_DEPTH`, `MAX_NEW_DEPTH` |
| Files in one project's memory folder | 200 | `MAX_MEMORY_FILES` |
| A new item's name | `^[a-z0-9][a-z0-9-]{0,63}$` | `NAME_PATTERN` |
| Permission rules per list per level | 1,000 of 1 to 1,024 characters, no control character | `MAX_RULES`, `MAX_RULE_CHARS` |
| Extra folders per level | 100 absolute paths of at most 4,096 characters | `MAX_EXTRA_DIRS`, `MAX_PATH_CHARS` |
| Environment variables per level | 500; names `^[A-Za-z_][A-Za-z0-9_]{0,255}$`; values up to 32,768 characters, no NUL | `MAX_ENV_VARS`, `ENV_NAME_PATTERN`, `MAX_ENV_VALUE_CHARS` |
| A model name | 1 to 200 characters of `[A-Za-z0-9._:/@\[\]-]` (the sidecar's model id rule) | `MODEL_PATTERN` |
| An output style name | 1 to 100 characters, no control character | `MAX_STYLE_NAME_CHARS` |
| A status line command; its padding | 1 to 8,192 characters, no NUL; 0 to 20 | `MAX_COMMAND_CHARS`, `MAX_PADDING` |
| Hook groups per event per level; hooks per group | 100; 50 | `MAX_HOOK_GROUPS`, `MAX_HOOKS_PER_GROUP` |
| A hook's matcher; command; timeout | 1,024 characters; 1 to 8,192 characters, no NUL; 1 to 3,600 s | `MAX_MATCHER_CHARS`, `MAX_COMMAND_CHARS`, `MAX_HOOK_TIMEOUT_S` |
| Turned-off hook records; `agent-config.json` | 1,000; 1,048,576 B | `MAX_OFF_HOOKS`, `MAX_PEROUN_CONFIG_BYTES` (host) |
| A test-run's sample input | 65,536 B of JSON | `MAX_SAMPLE_BYTES` |
| A test-run's time | the hook's timeout or 60 s, whichever is lower; then 1 s from `SIGTERM` to `SIGKILL` | `MAX_RUN_SECS`, `RUN_KILL_GRACE` (host) |
| A test-run's output kept | 65,536 B of each stream, the rest read and counted | `MAX_RUN_OUTPUT_BYTES` (host) |
| Test-runs at once | 1 | — |
| Ids for the webview | 4,096 a run, oldest unpinned dropped first | `MAX_CONFIG_IDS` (host) |
| Previews held | 16, each for 600 s | `MAX_PREVIEWS`, `PREVIEW_TTL` (host) |
| Edits in one preview | 200 | `MAX_EDITS` |
| Backups | 10 per file; 67,108,864 B together | `BACKUPS_PER_FILE`, `MAX_BACKUP_BYTES` (host) |
| The provenance answer | 10,000 ms; 5,000 key paths per tier of at most 512 characters; 8 tiers | `PROVENANCE_TIMEOUT_MS`, `MAX_TIER_KEYS`, `MAX_KEY_PATH_CHARS`, `MAX_TIERS` (sidecar) |
| The stamp poll while the view is visible | every 5,000 ms | `STAMP_POLL_MS` (UI) |
| Notices | one per session per write | — |
| A masked value | `•••`, for every value the secret tests catch; output values of 8 characters or more | `peroun_cli::mcp::MASK`, `MIN_MASKED_VALUE_CHARS` (host) |

## Interfaces

The exact signatures live in the task files; P8-T02 adds every one of them as types, constants,
stubs and slots before the lanes start. Names here are binding.

### Sidecar protocol (`sidecar/src/protocol.ts`)

| Method | Params | Result | Task |
| --- | --- | --- | --- |
| `config/resolve` | `cwd: string` (absolute) | `ConfigProvenance` | P8-T07 |

```ts
type ConfigTier = { source: string; path: string | null; keys: string[] };
type ConfigProvenance = { tiers: ConfigTier[]; effective: { model: string | null;
  defaultMode: string | null; outputStyle: string | null; disableAllHooks: boolean;
  managedHooksOnly: boolean; managedRulesOnly: boolean }; error: string | null };
```

### IPC commands (Rust core)

| Command | Arguments | Answer | Task |
| --- | --- | --- | --- |
| `config_overview` | `folder: string \| null` | `ConfigOverview` | P8-T04 |
| `config_preview` | `target: ConfigTarget`, `edits: SettingsEdit[]`, `baseHash: string \| null` | `Preview` | P8-T05 |
| `config_save` | `previewId` | `ConfigSaved` | P8-T05 |
| `config_open` | `itemId` | `string` (the canonical path, now granted with the `Config` origin) | P8-T05 |
| `config_check` | `id` (viewer id), `text`, `lineEnds` | `Preview` | P8-T05 |
| `config_new` | `level`, `folder`, `kind`, `name` | `Preview` (saving it creates the file) | P8-T05 |
| `config_delete` | `itemId` | `Preview` | P8-T05 |
| `config_backups` | `itemId` | `Backup[]` | P8-T05 |
| `config_restore` | `itemId`, `backupId` | `Preview` | P8-T05 |
| `config_forget_backups` | `itemId` | `()` | P8-T05 |
| `config_pick_folder` | — | `string \| null` (the core's folder dialog, for extra folders) | P8-T05 |
| `config_hook_edit` | `target`, `hook: HookInput`, `hookId: string \| null` | `Preview` | P8-T06 |
| `config_hook_remove` | `hookId` | `Preview` | P8-T06 |
| `config_hook_set_on` | `hookId`, `on: boolean` | `Preview` | P8-T06 |
| `config_hook_sample` | `hookId` | `string` (the sample JSON) | P8-T06 |
| `config_hook_run` | `hookId`, `sample` | `HookRun \| null` (null: cancelled) | P8-T06 |

`editor_save` gains no argument: for a `Config` id it runs Section 8 and may answer the new
`SaveOutcome` kinds `invalid { problems }` and `cancelled`. `SessionMenu` gains the prop
`onRestart?: (key) => void`; `EditorView` the prop `beforeSave?: (text, lineEnds) =>
Promise<boolean>`, which the viewer passes for `Config` tabs.

### Shared types (TypeScript; Rust mirrors them with `serde(rename_all = "camelCase")`)

```ts
type Level = "managed" | "commandLine" | "local" | "project" | "user";
type ItemKind = "settings" | "instructions" | "memory" | "agent" | "command" | "skill"
  | "outputStyle";
type ConfigItem = { id: string; level: Level; kind: ItemKind; name: string; path: string;
  description: string | null; problem: string | null; readOnly: string | null;
  shadowedBy: Level | null };
type LevelInfo = { level: Level; root: string | null; readOnly: string | null;
  items: ConfigItem[]; truncated: number; unreadable: number };
type Masked = { kind: "plain"; value: unknown } | { kind: "hidden" };
type SettingRow = { path: string; level: Level; value: Masked; overridden: boolean };
type SettingsView = { level: Level; itemId: string | null; baseHash: string | null;
  rows: SettingRow[]; problem: string | null; secret: boolean };
type HookRow = { id: string; level: Level; event: string; matcher: string | null;
  type: string; command: string; timeout: number | null; on: boolean; editable: boolean;
  runnable: boolean };
type ConfigOverview = { folder: string | null; levels: LevelInfo[]; settings: SettingsView[];
  effective: SettingRow[]; hooks: HookRow[]; allHooksOff: Level[]; provenance: string | null;
  commandLine: { model: string | null; mode: string | null; profile: string | null } | null };
type ConfigTarget = { level: Level; folder: string | null };
type SettingsEdit = { op: "set"; path: string[]; value: unknown } | { op: "remove"; path: string[] }
  | { op: "insert"; path: string[]; index: number; value: unknown }
  | { op: "removeAt"; path: string[]; index: number }
  | { op: "replaceHidden"; path: string[]; value: string };
type Problem = { path: string; message: string };
type Reach = { sessions: number; restart: number; categories: string[] };
type Preview = { previewId: string | null; label: string; path: string; diff: FileDiff;
  problems: Problem[]; warnings: string[]; commands: string[]; reach: Reach };
  // previewId null: there are problems, or the preview is an editor check (config_check)
type ConfigSaved = { kind: "saved"; itemId: string } | { kind: "conflict" }
  | { kind: "cancelled" } | { kind: "invalid"; problems: Problem[] };
type Backup = { id: string; ms: number; bytes: number };
type HookInput = { event: string; matcher: string | null; command: string;
  timeout: number | null };
type HookRun = { code: number | null; timedOut: boolean; ms: number; stdout: string;
  stderr: string; stdoutCut: number; stderrCut: number; outcome: "continues" | "context"
  | "blocks" | "error"; decision: string | null };
```

`FileDiff` is the Changes view's type. Paths in these types are for display only; the webview
sends ids, never a path, except `folder`, which the core checks with `check_known`.

### Rust (`peroun-config`, `peroun-edit`, `peroun-cli`, the host)

```rust
// peroun-config
pub enum Level { Managed, CommandLine, Local, Project, User }
pub enum ItemKind { Settings, Instructions, Memory, Agent, Command, Skill, OutputStyle }
pub struct Roots { pub config: PathBuf, pub managed: Vec<PathBuf>, pub project: Option<PathBuf> }
pub fn roots(env: &peroun_paths::Env, project: Option<&Path>) -> Roots;          // locations
pub fn memory_dir(config: &Path, project: &Path) -> PathBuf;                      // locations
pub fn managed_dirs(os: peroun_paths::Os) -> Vec<PathBuf>;                       // locations
pub struct Found { pub level: Level, pub kind: ItemKind, pub name: String, pub path: PathBuf,
    pub description: Option<String>, pub problem: Option<String>, pub outside: bool }
pub struct Scan { pub items: Vec<Found>, pub truncated: usize, pub unreadable: usize }
pub fn scan(roots: &Roots) -> Scan;                                               // scan
pub fn shadowed(items: &[Found]) -> Vec<Option<Level>>;                            // scan
pub struct FrontMatter { pub fields: Vec<(String, String)>, pub body_start: usize }
pub fn front_matter(text: &str) -> Result<Option<FrontMatter>, String>;           // front
pub fn check_markdown(kind: ItemKind, name: &str, text: &str) -> (Vec<Problem>, Vec<String>);
pub struct Doc { /* text, spans, tree */ }
pub fn parse(text: &str) -> Result<Doc, ParseError>;                              // document
impl Doc { pub fn value(&self) -> &serde_json::Value; pub fn duplicate_key(&self) -> Option<String>; }
pub enum Edit { Set(Vec<String>, Value), Remove(Vec<String>), Insert(Vec<String>, usize, Value),
    RemoveAt(Vec<String>, usize) }
pub fn apply(text: &str, edits: &[Edit]) -> Result<String, Problem>;              // document
pub struct Problem { pub path: String, pub message: String }
pub fn settings(value: &Value) -> (Vec<Problem>, Vec<String>);                    // check
pub fn commands(value: &Value) -> Vec<(String, String)>;                          // check: (where, command)
pub struct Hook { pub id: String, pub event: String, pub matcher: Option<String>,
    pub kind: String, pub command: Option<String>, pub timeout: Option<u32>,
    pub group: usize, pub index: usize, pub json: Value, pub editable: bool }
pub fn hooks_of(level: Level, folder: Option<&Path>, value: &Value) -> Vec<Hook>;  // hooks
pub enum HookChange { Add { event: String, matcher: Option<String>, json: Value },
    Replace { json: Value }, Remove, Restore { event: String, matcher: Option<String>, json: Value } }
pub fn hook_edits(value: &Value, hook: Option<&Hook>, change: HookChange) -> Result<Vec<Edit>, Problem>;
pub const HOOK_EVENTS: &[&str];                                                   // hooks
pub fn mask(value: &Value) -> Value;  pub fn masked_text(doc: &Doc) -> String;    // mask
pub enum Category { Instructions, Memory, Permissions, Environment, Model, StatusLine,
    OutputStyle, Hooks, Agents, Commands, Skills, OutputStyles, Other }
pub enum Applies { Now, Restart }
pub fn applies(c: Category) -> Applies;                                           // applies
pub fn changed(old: &Value, new: &Value) -> Vec<Category>;                         // applies

// peroun-edit
pub fn create(path: &Path, bytes: &[u8], private: bool) -> Result<Stamp, EditError>; // save

// peroun-cli (made public by P8-T02; bodies unchanged)
pub fn is_secret_name(name: &str) -> bool;  pub fn is_secret_value(value: &str) -> bool;
```

The host's `app/src-tauri/src/config/` holds `mod.rs`, `types.rs` and `ids.rs` (P8-T02, frozen;
`ids.rs` real), and one file per lane's part: `overview.rs` (P8-T04); `write.rs`, `previews.rs`,
`backups.rs`, `consent.rs`, `files.rs` (P8-T05); `hooks.rs`, `off.rs`, `run.rs` (P8-T06);
`provenance.rs`, `notice.rs` (P8-T07). In `peroun-config`, `limits.rs` and `locations.rs` are real
from P8-T02; `document.rs`, `check.rs`, `mask.rs` and `front.rs` are P8-T03's, `scan.rs` P8-T04's,
`hooks.rs` P8-T06's and `applies.rs` P8-T07's. `ViewerState` gains `Origin::Config` and
`admit_config(path, root)` (P8-T02), and `editor::save::writable` routes `Config` ids to
`config::write::check_target` (P8-T05). `AgentHost` gains `post_notice(key, text)` (P8-T02 stub, P8-T07).

## Constraints

- Initial JS ≤ 170 KiB gzip -9 (174,080 B) and CSS ≤ 20 KiB, the existing gate. 0.9.0 left 248 B
  under it by the gate's measure (`docs/verification/plan-6.md`), and Plan 7 releases first, so
  P8-S1's M1 measures the release Plan 8 starts from and names the parts P8-T02 moves into lazy
  chunks to free at least 1,024 B; the plan then adds at most 768 B of initial JS: about 450 B in
  P8-T02 (the activity bar item, its icon, the view's slot and type, the `Config` origin's tab
  wiring) and 300 B in P8-T11 (the live-session restart path in the workspace). As Plans 4 to 6
  ruled, the shares are guidance; the gate and the plan cap (M1's moved build plus 768 B) bind.
- Lazy chunks, each declared in `app/ui/lazy-chunks.d/` (KiB gzip): `ConfigView` 14,
  `ConfigForms` 10, `HookEditor` 6, `ConfigDiff` 4, `configShared` 2 (the lazy-only wrappers in
  `config/configApi.ts`); `SessionMenu` keeps 4 and `EditorView` 16.
- No new runtime dependency in the sidecar or the UI. Rust: one new crate, `peroun-config`
  (`serde`, `serde_json`, `sha2`, and `peroun-paths`, `peroun-cli` and `peroun-edit` by path, all
  already in `Cargo.lock`); the app gains it by path. All added by P8-T02, so no lane edits a
  manifest or a lock file. `cargo deny`, the licence lists and the notices pass unchanged.
- The CSP does not change; nothing new loads from outside the app; the app opens no connection.
- Light and dark themes from existing tokens; AA contrast; colour never the only signal.
- macOS, Windows and Linux; OS-specific code only in `#[cfg]` modules; paths through `Path` in
  Rust and `node:path` in the sidecar; CRLF tolerated in every file read.
- In-app and public text names no product or brand; the agent's files appear by their names in
  code style.
- Synthetic test data only, in temporary folders the tests make (`alpha/`, `beta-project/`); no
  test reads or writes the owner's config directory, home folder or a managed folder: every test
  that touches files passes its own `Env` or roots, and `config_tests_use_their_own_env` (P8-T02)
  fails when a test file under the plan's test paths calls `Env::current()` or names the home
  folder, so the owner's files are never read or changed.
- Blind-test TDD with the exact interfaces of each task file; task ids never in code.
- No lane edits a crate root or a shared file: `peroun-config`'s `lib.rs` declares every lane's
  module, the host's `config/mod.rs` registers every command, and `server.ts` routes
  `config/resolve` from P8-T02 on.

## Tests

Each task file lists its tests by name. In outline:

- **Locations and scan:** the roots on each system with and without `CLAUDE_CONFIG_DIR`, the
  managed folders, the memory folder's slug; items of every kind at every level, namespaces,
  skills, caps, unreadable entries, links outside a root, names and descriptions cleaned and cut,
  shadowing by level.
- **Documents:** spans for every value; set, remove, insert and remove-at in files with two, four
  and tab indentation, CRLF, a BOM, no final line end, empty objects and arrays; unknown keys kept
  byte for byte; depth and size caps; duplicate keys; parse errors with line and column; the
  re-parse check refusing an edit that would mean something else.
- **Checks and masking:** each edited key's shape and limits at N and N + 1; unknown keys listed;
  commands found in hooks, the status line and the other command keys; secret names and values
  masked in values, diffs and errors, never in a `Debug` output; front matter rules.
- **Write rule:** every root accepted and every path outside refused, links, `.git`, managed
  folders, a project that stops being known; conflicts by hash before and at the rename; create
  never replacing; permission bits; one writer; backups made, deduplicated, pruned by count and
  bytes, restored; native confirmations for commands and secret values, cancelled dialogs changing
  nothing; previews held, expired and capped.
- **Hooks:** listing, ids, add into an existing or a new group, edit, remove with empty groups
  pruned, off and on through records, the record file's caps and set-aside, the all-hooks switch;
  test-runs: the confirmation every time, the scratch folder made and removed, the environment
  without secrets, profile variables or session variables, the time limit with the group ended,
  output caps, exit codes and decisions mapped, one at a time, managed and off hooks refused.
- **Provenance and notices:** the sidecar's answer from a fake `resolve`, its caps, time-out and
  error; the overview's winners and overridden values; categories changed by a write; sessions
  reached by level and folder; one notice each; restart or now by the table.
- **UI:** the activity bar item and the lazy view; the three tabs against mocked commands; forms
  and their checks before sending; the review dialog with problems, reach and commands; the hook
  form, the switch and the test-run panel; files opening in the editor; the editor's review before
  save for `Config` tabs; the session menu's restart; text inert; every lazy boundary.
- **End to end and visual (P8-T12):** the cross-lane tests (an editor save of a `Config` file
  backed up and announced; a hook turned off and on through records and the real write rule); the
  browser demo shows the view's tabs, a form, the review dialog, a hook test-run result and a
  config file in the editor at three sizes in both themes; a fresh load holds none of the new
  chunks; no request outside the app.

## Decisions

Made by the coordinator on 2026-12-27 under the owner's delegation; each is decision — why — cost
if wrong. P8-S1 confirms the facts they rest on.

1. **Peroun writes the agent's configuration files itself, through a config write rule built on
   Plan 5's.** — The agent's command-line tool has no command that writes these files, and a hidden
   session would start the hooks and servers Plan 3 kept from running; Plan 5's hash check, atomic
   replace and kept line ends answer the races Plan 3 feared, and backups answer a bad save. — A
   release that changes a key's shape makes Peroun refuse saves to it (the checks never guess) until
   Peroun learns the shape; nothing is written wrong.
2. **Which level wins comes from the agent library's own merge (`resolveSettings`) through one
   sidecar method that answers key paths, never values.** — It follows the agent's rules as they
   change, managed and registry policy included, and no environment value crosses the pipe. — If
   the library's answer changes shape or fails, the view falls back to the documented order and
   says so.
3. **Form edits change only the bytes of the values they touch, checked by parsing the result
   again.** — The owner reviews a small diff, and keys Peroun does not know survive byte for byte. —
   A few hundred lines of parser in `peroun-config`; a file with duplicate keys is not edited by the
   forms.
4. **The view is an activity bar item with drill-down details, its icon the shared set's 24th.** —
   Plan 3's call, which the owner kept; panes stay free for the editor tabs the view opens. — The
   icon set is full; the next activity item needs a design call.
5. **Levels are shown highest first: managed, command line, local, project, user.** — The order the
   agent applies them, and the five levels the scope names. — None known.
6. **Forms exist for permissions, the default mode, extra folders, environment, model, status line,
   output style and hooks; every other key is listed and kept, and edited as text.** — The keys the
   scope names, and few shapes to track. — Other keys need the text editor, which is refused for a
   file holding a secret value (Decision 7).
7. **A value whose name or content looks secret is masked everywhere and never leaves the core; a
   settings file holding one never opens as text.** — "Never show secret values", with Plan 3's and
   Plan 6's tests. — A value wrongly taken for a secret is hidden and can only be replaced; such a
   file's other keys are edited outside Peroun.
8. **A new environment value that looks secret asks in a native dialog, pointing to connection
   profiles.** — Plan 3's Security 3: the value lands in clear in the agent's file. — One more click.
9. **Adding or changing a command the agent runs (a hook, the status line, the credential commands)
   asks in a native dialog with the exact command, "Cancel" first; removing one asks nothing.** —
   Editing code that runs is the owner's act, and ADR 0012 keeps such answers out of the webview's
   reach. — A dialog per such save, turning a hook back on included.
10. **The project's instruction files at its root (`CLAUDE.md`, `CLAUDE.local.md`) are inside the
    config write rule, as the only files outside `<project>/.claude/`.** — They are the project and
    local levels' instructions the scope names, and Plan 5's rule already writes them. — None known;
    the exception is two fixed names.
11. **A file or folder that links outside its level's root is read-only.** — Never write outside the
    config directory and the project's config folder. — A configuration kept in a dotfiles
    repository is edited at its target, through the editor when that folder is known.
12. **The managed level is read-only, and its hooks are not test-run.** — It is policy the owner did
    not write. — The owner cannot test a policy hook here.
13. **A settings file that does not parse, sets a key twice, or passes the size or depth caps is
    read-only in the forms.** — Which duplicate the agent takes is not Peroun's to guess. — The owner
    fixes it as text first.
14. **`bypassPermissions` is shown as a default mode but never offered.** — Peroun never widens
    permissions on its own pages (Plan 2's rule for sessions). — The owner sets it as text.
15. **Turning one hook off removes it through a reviewed save and keeps its JSON in Peroun's
    `agent-config.json`; turning it on puts it back after the native confirmation.** — The agent has
    no switch for one hook, and a key of Peroun's in the agent's file could be refused by a release.
    — A record file that is lost or set aside loses the off hooks from the list; their JSON is still
    in the backups.
16. **"Turn off all hooks" sets the agent's own `disableAllHooks` per level.** — The agent's switch,
    with its own meaning. — None known.
17. **A test-run asks every time, runs in an empty scratch folder with a cleaned environment, for the
    hook's timeout or 60 s at most, keeps 65,536 B of each output, one at a time, through the shell
    P8-S1 finds the agent uses.** — The scope's rules: native confirmation, scratch folder, time
    limit, output caps, no secrets. — A hook that needs the owner's folder or a secret behaves
    differently in the test (a known limit the panel states).
18. **Sample inputs are the shapes P8-S1 records from the real agent per event, with synthetic
    values, and the owner may edit them.** — The hook sees what it will see in a session. — A shape
    that changes in a release is stale until re-recorded; the owner can edit it meanwhile.
19. **Rules folders are listed only if P8-S1 finds that the installed agent reads them; plugin items,
    a skill's other files and imports inside instruction files wait for Plan 8b.** — Only files the
    agent is shown to read belong in "what applies". — Owners of those features use the editor or a
    terminal until Plan 8b.
20. **New agents, commands, skills and output styles come from fixed templates, with names
    `^[a-z0-9][a-z0-9-]{0,63}$`, created exclusively.** — Nothing is ever overwritten by a create,
    and names stay portable across the three systems. — A file with another name is created outside
    Peroun; Peroun still lists and edits it.
21. **Deleting asks in the webview and keeps a backup; a skill is deleted only when its folder holds
    `SKILL.md` alone; memory folders are never deleted.** — A delete of text runs no code and can be
    restored. — A skill with scripts is deleted in the file manager.
22. **Backups live in Peroun's data folder, ten per file and 67,108,864 B together, `0600`, never in
    the config directory or a project.** — A restore needs the bytes, and the agent must never read
    a stray copy as configuration. — A backup of a settings file holds its secret values in clear, as
    the file does, outside the keychain; "Delete backups" removes them.
23. **Open sessions learn of a change through the existing `notice` event, one per session per
    write, saying restart or now by P8-S1's table; a category the probe cannot settle says
    restart.** — No chat code changes, and the owner learns what the change needs. — Changes made
    outside Peroun are not announced.
24. **Other agents' configuration is out of scope; the view says they keep their own, and Plan 8b
    reads their files where their makers document them.** — The protocol carries no configuration
    beyond the session options the chat already shows, and a reader per private format is Plan 6's
    deferred cost. — An owner of other agents configures them in their own files meanwhile.
25. **"Restart session" in the session menu closes an open default-agent session and resumes it by
    its id.** — The agent reads its configuration at start, and resuming keeps the conversation. — A
    session in a turn must be stopped first.
26. **The view compares its files' stamps every 5 s only while visible; nothing watches them
    otherwise.** — Light, and the editor already watches open files. — A change made elsewhere shows
    up to 5 s late, or when the view opens.
27. **The webview names files by ids the core hands out, never by path; only a folder is sent, and
    it must be known.** — ADRs 0013 and 0014: the page never names what the core reads or writes. —
    None known; ids last for the app run.
28. **A preview holds the exact bytes it showed; a save writes those bytes after checking the file's
    hash again.** — What the owner reviewed is what is written. — A preview left for 10 minutes must
    be made again.
29. **A new pure crate, `peroun-config`, and the host's `config/` folder with one file per lane's
    part.** — Testable without the app, and no two lanes edit one file. — One more crate to build.
30. **The command line level shows the open session's model, mode and profile name, read-only.** —
    They are the session's own flags, set when it starts. — None known.
31. **The output style form offers the agent's built-in styles that P8-S1 lists and the style files
    found at every level.** — The setting names either kind. — A style added in a later release is
    typed as text until the list is updated.
32. **The provenance call reads the Windows registry policy, within 10 s.** — On demand, unlike the
    session start that skips it, so the policy is shown. — A slow registry makes the view wait up to
    10 s, then fall back (Decision 2).
33. **P8-S1 runs the real agent only with a temporary home and config directory and a fake model
    service on `127.0.0.1`, and checks managed precedence only in the Linux container, where writing
    `/etc` touches no one's system.** — Never the owner's configuration or a model. — macOS and
    Windows managed paths rest on the documentation, read but not written.
34. **The plan's initial JavaScript share is at most 768 B, after P8-T02's moves free at least
    1,024 B.** — 0.9.0 left 248 B under the gate. — If M1 finds less to move, P8-T02 moves more
    (the activity bar slot can load the item's label lazily), and the plan cap is restated there.
35. **An ADR, "Peroun writes the agent's configuration files", takes the next free number.** — It
    changes ADR 0014's rule (a second origin that may write, with its own roots). — None known.
36. **Release 0.11.0.** — Plan 7, designed alongside, releases 0.10.0 first. — If Plan 7 ships a
    different number, P8-T12 takes the next minor.

## Amendments from P8-S1

None yet. The probe lists each ruling here with the passages it changes, before P8-T02 starts.

## Plan 8b

What Plan 8 leaves, for a follow-up planned after 0.11.0 from what the owner asks for
(`docs/tasks/P8-T13-agent-configuration-follow-up.md`):

- Other agents' configuration files, read-only first, where their makers document the format.
- Items that plugins bring (hooks, agents, commands, skills), shown read-only with their plugin.
- A skill's other files (scripts and resources), and imports inside instruction files followed and
  listed.
- Rules folders, if P8-S1 finds the installed agent does not read them yet.
- Moving secret-looking environment values into a connection profile's keychain entry.
- Announcing changes made outside Peroun to open sessions.
- Test-running a hook with a real session's last input.
