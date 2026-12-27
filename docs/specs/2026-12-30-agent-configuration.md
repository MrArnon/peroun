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
   output caps and without Peroun's secrets (as the owner, not in a sandbox, and said so).
5. **Files in the editor.** Instructions (`CLAUDE.md` and its local twin), project memory, agents,
   commands, skills and output styles are listed per level with their names and descriptions,
   opened in Peroun's editor, created from a small template and deleted after a backup.
6. **Safe saves.** Every write is checked before it happens (the file still parses, the keys Peroun
   knows have the right shapes, the front matter is well formed), shown as a diff of the file with
   secret values masked, asked about in a native dialog when it adds or changes anything that makes
   the agent run code or skip prompts at its next start (Section 8), never setting the mode that
   skips every permission prompt, written atomically with a conflict check by hash and the file's
   line ends kept, and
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
  `SKILL.md` (scripts and resources), imports inside instruction files, and keyboard settings:
  Plan 8b.
- Changing a managed policy, or anything outside the config directory and a known folder's project
  configuration (Section 8).
- A settings editor for every key the agent has: keys outside the forms are shown and kept, and
  edited as text when the file holds no secret value.
- Watching the config files while the view is closed, or announcing changes made outside Peroun.

## Anti-goals

- A save the owner did not review: every write from the view goes through the review dialog (or
  the editor's review before save), and every change that makes the agent run code or skip prompts
  is confirmed in a native dialog the webview cannot answer, whichever way the file was opened.
- The mode that skips every permission prompt (`bypassPermissions`) written by Peroun, on any path
  (Decision 14).
- A secret value shown: environment values whose name or value looks like a secret, and every
  secret-looking word inside any other string, are masked in every list, form, diff, backup listing
  and error, as Plan 3 and Plan 6 mask; a settings file under a config location that holds one
  never opens as text, in the viewer or the editor, whichever way it was opened. The one place a
  value is shown whole is the core's native confirmation of a code change, which shows exactly
  what will be written (Decision 52).
- A hook test-run presented as safer than it is: it runs in an empty scratch folder, without
  Peroun's keychain values, connection profiles, session variables or agent sockets, and is stopped
  at its limit, but it runs as the owner with their file access, and the dialog and panel say so.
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
27th; the cap of 24 the design pass set was already passed by Plans 3 to 6, so Decision 4 raises it
to 27) and an activity bar item in the first chunk.

### Turning one hook off: Peroun's record and the hook removed (chosen), a key of Peroun's in the settings file, or only the agent's switch for all hooks

The agent has one switch for all hooks (`disableAllHooks`) and none for one hook. A key of
Peroun's own inside the agent's settings file could be refused by a later release's checks. So
turning a hook off removes it from the file, through the same reviewed save, and keeps its exact
JSON in Peroun's own `agent-config.json`; turning it on inserts it again at the end of the first
group with its matcher (or a new group at the end of its event), so its place among its group's
hooks may differ from before. The agent's switch for all hooks is shown as the one merged setting
it is (Section 5).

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
| Managed | settings | macOS `/Library/Application Support/ClaudeCode/managed-settings.json`; Linux `/etc/claude-code/managed-settings.json`; Windows `%ProgramFiles%\ClaudeCode\managed-settings.json` (older releases `%ProgramData%\ClaudeCode\managed-settings.json`), both read from the agent's environment, `C:\Program Files` and `C:\ProgramData` when unset; on Windows also a registry policy |
| Managed | instructions | `CLAUDE.md` in the same folder |
| Command line | settings | the session's own flags: the model, the permission mode and the connection profile's settings that Peroun passes (Plan 2) |
| Local | settings | `<project>/.claude/settings.local.json` |
| Local | instructions | `<project>/CLAUDE.local.md` |
| Project | settings | `<project>/.claude/settings.json` |
| Project | instructions | `<project>/CLAUDE.md` and `<project>/.claude/CLAUDE.md`, both read (P8-S1 E1); also the `CLAUDE.md` of the project's parent folders, for a session in a subfolder those of the folders between it and the project, and nested ones read when the agent works in their folder (Peroun lists the project's own two); on macOS and Windows a `claude.md` in any case counts, on Linux only `CLAUDE.md` |
| Project | agents, commands, skills, output styles | `<project>/.claude/agents/*.md`, `.claude/commands/**/*.md` (a subfolder is a namespace), `.claude/skills/<name>/SKILL.md`, `.claude/output-styles/*.md` |
| User | settings | `<config>/settings.json` (`<config>/settings.local.json` is not read, P8-S1 E1) |
| User | instructions | `<config>/CLAUDE.md` |
| User | agents, commands, skills, output styles | `<config>/agents/*.md`, `<config>/commands/**/*.md`, `<config>/skills/<name>/SKILL.md`, `<config>/output-styles/*.md` |
| User (per project) | memory | `<config>/projects/<slug>/memory/` with `MEMORY.md` (read at the start) and topic files (read when asked for), where `<slug>` is the project's canonical path (links resolved: `/tmp` is `/private/tmp` on macOS) with every character outside `[A-Za-z0-9-]` replaced by `-`, as the agent names its session folders under `<config>/projects/` (P8-S1 E1) |
| User, Project | rules | `<config>/rules/**/*.md` and `<project>/.claude/rules/**/*.md`, read at the start after their level's `CLAUDE.md` (P8-S1 E1), listed as instructions (Decision 19) |

### Precedence (as read)

| What | Rule |
| --- | --- |
| Settings, one value (`model`, `permissions.defaultMode`, `outputStyle`, `statusLine`, an `env` variable) | managed, then command line, then local, then project, then user: the highest level that sets it wins |
| The model | `env.ANTHROPIC_MODEL` at any level outranks `model` (as `sidecar/src/claude/settings.ts` already reads it: a managed variable, then the effective `model`'s level order); the Model section shows both and names which wins (P8-S1 E2 measures) |
| `disableAllHooks` | one merged value, not a per-level switch, decided by the highest level that sets it (P8-S1 E2): `true` there turns off the hooks of every level except managed ones, and a `false` above a `true` turns them back on; only managed policy can turn off managed hooks |
| A session in a subfolder of a project | never reads `<project>/.claude/settings.json`; reads `<project>/.claude/settings.local.json` only when the project is a git repository's root; reads its own folder's `.claude/settings.json`, and the agents, commands, skills, rules and `CLAUDE.md` files of every folder up to the project (P8-S1 E1; Section 9's reach follows this) |
| Permission rule lists, extra folders | every level adds its entries; a matching deny wins over ask, ask over allow |
| Hooks | every level's hooks run, unless managed policy allows managed hooks only or a level turns all hooks off |
| Instructions and memory | every file found is read at the session's start, from the most general to the most specific |
| Agents, commands, skills, output styles of one name | agents and output styles: project over user; commands and skills: user over project; no clash is refused (P8-S1 E2) |

### Settings keys the forms edit

| Key | Shape |
| --- | --- |
| `permissions.allow`, `permissions.ask`, `permissions.deny` | lists of rule strings such as `Bash(npm run test:*)` or `Read(./secrets/**)` |
| `permissions.defaultMode` | `default`, `acceptEdits`, `plan` (and `auto` and `dontAsk`, read and shown and written only with the confirmation; `bypassPermissions`, read and shown, never offered or written by Peroun; Decision 14; an unknown value runs as `default`, P8-S1 E2) |
| `permissions.additionalDirectories` | list of folder paths |
| `env` | object of string values |
| `model` | a model name or alias |
| `statusLine` | `{ "type": "command", "command": "…", "padding": n }` |
| `outputStyle` | an output style's name |
| `hooks` | `{ "<Event>": [ { "matcher": "…", "hooks": [ { "type": "command", "command": "…", "timeout": s } ] } ] }` |
| `disableAllHooks` | `true` or absent |

**Code keys**: what makes the agent run code or skip prompts at its next start. Adding or changing
one needs the native confirmation (Section 8), whichever path writes it. As P8-S1's E7 ruled them:

| Class | In settings files | In Markdown files |
| --- | --- | --- |
| Commands | `hooks.*.command`, `hooks.*.args`, `hooks.*.url`, `hooks.*.server`, `hooks.*.tool`, `statusLine.command`, `subagentStatusLine.command`, `fileSuggestion.command`, `apiKeyHelper`, `awsAuthRefresh`, `awsCredentialExport`, `gcpAuthRefresh`, `otelHeadersHelper`, `customHeadersHelper`, `proxyAuthHelper`, `processWrapper`, `policyHelper`, `sshHostCommands` (`COMMAND_KEYS`) | front matter `hooks` and `mcpServers` (agents and skills); a command file's or skill's `` !`…` `` shell lines, run when invoked (`CODE_FIELDS`, `SHELL_LINE_PREFIX`) |
| Loader and shell variables | `env` entries named `NODE_OPTIONS`, `NODE_PATH`, `BASH_ENV`, `ENV`, `ZDOTDIR`, `LD_PRELOAD`, `LD_LIBRARY_PATH`, `DYLD_INSERT_LIBRARIES`, `DYLD_LIBRARY_PATH`, `PATH`, `SHELL`, `CLAUDE_CODE_SHELL`, `CLAUDE_CODE_SHELL_PREFIX`, `CLAUDE_CODE_PROCESS_WRAPPER`, `CLAUDE_CODE_GIT_BASH_PATH`, `CLAUDE_CODE_USE_POWERSHELL_TOOL`, `CLAUDE_ENV_FILE`, `USE_BUILTIN_RIPGREP`, `CLAUDE_CODE_MANAGED_SETTINGS_PATH` (`LOADER_ENV`) | — |
| Plugins and servers | `enabledPlugins`, `enableAllProjectMcpServers`, `enabledMcpjsonServers`, `extraKnownMarketplaces`, `additionalMarketplaces`, `prependPlugins`, `appendPlugins` (`SERVER_KEYS`) | — |
| Prompts skipped | `permissions.allow` entries; any `MODE_KEYS` key (`permissions.defaultMode`, `skipDangerousModePermissionPrompt`, `skipAutoPermissionPrompt`, `useAutoModeDuringPlan`, `permissions.webFetchAllowRulesSkipAsk`) set to a value not on `ASKING_MODES`, a boolean included | front matter `allowed-tools`, `permissionMode` (`CODE_FIELDS`) |

`ASKING_MODES` holds the permission modes that ask at least as often as the default: `default`,
`plan` (P8-S1's E7: no other mode asks more; `dontAsk` refuses instead of asking). Every other value
of a `MODE_KEYS` key (`acceptEdits`, an automatic-approval mode, a value a later release adds) is a
code key, so an unknown mode is confirmed by default (Decision 9). Environment names are compared
with `LOADER_ENV` without regard to case on every system, since the agent matches them in any case
on Windows (a needless dialog elsewhere is the cost).

Any permission-mode key (`MODE_KEYS`; in Markdown,
front matter `permissionMode`) set or changed to `bypassPermissions` (`BYPASS_MODE`) is refused,
never confirmed (Decision 14).

**Guard keys** (`GUARD_KEYS`): what stops the agent running code or makes it ask. Removing or
loosening one widens what the agent does at its next start, so it asks the same native confirmation
as a new code key (Decision 50):

| Guard | Lost when |
| --- | --- |
| `disableAllHooks: true` | removed, set to anything else, or outranked by a `false` at a higher level (P8-S1 E2) ("All hooks turn back on", with each hook command of the levels it reaches) |
| `permissions.deny` and `permissions.ask` entries | an entry removed or changed ("Deny rule removed: <rule>") |
| a `MODE_KEYS` value on `ASKING_MODES` | `plan` removed, or changed from `plan` to `default`; removing `default` loses nothing, since an absent mode is `default` |
| `permissions.disableBypassPermissionsMode`, `permissions.disableAutoMode`, `disableAutoMode`, `permissions.denyInsteadOfPrompting`, `permissions.blockReadsOutsideWorkingDirectories`, `permissions.blockWritesOutsideWorkingDirectories`, `disableSkillShellExecution`, `sandbox.enabled`, `allowManagedHooksOnly` (P8-S1 E7) | removed or loosened |

### Hooks

| Fact | As read |
| --- | --- |
| Events | the library's `HOOK_EVENTS`, 35 names (P8-S1 E5): `PreToolUse`, `PostToolUse`, `PostToolUseFailure`, `PostToolBatch`, `Notification`, `UserPromptSubmit`, `UserPromptExpansion`, `SessionStart`, `SessionEnd`, `Stop`, `StopFailure`, `Interrupt`, `SubagentStart`, `SubagentStop`, `PreCompact`, `PostCompact`, `PreModelSwitch`, `PostModelSwitch`, `PermissionRequest`, `PermissionDenied`, `Setup`, `TeammateIdle`, `TaskCreated`, `TaskCompleted`, `Elicitation`, `ElicitationResult`, `ConfigChange`, `WorktreeCreate`, `WorktreeRemove`, `InstructionsLoaded`, `CwdChanged`, `FileChanged`, `DirectoryAdded`, `MessageDisplay`, `PreSkillShellCommand`; the probe fired 16 and recorded their input |
| Matchers | tool names or a pattern for the tool events (`PreToolUse`, `PermissionRequest`, `PostToolUse`, `PostToolUseFailure`); `manual` or `auto` for `PreCompact` and `PostCompact`; `startup`, `resume`, `clear` or `compact` for `SessionStart`; agent types for `SubagentStart` and `SubagentStop`; none for the rest |
| Input | JSON on standard input: `session_id`, `transcript_path`, `cwd`, `hook_event_name`, and per event the fields of `fixtures/config/hook-inputs/<Event>.json` (P8-S1 E5) |
| Result | exit 0 continues (its standard output, plain or JSON `additionalContext`, joins the context for `UserPromptSubmit` and `SessionStart`); exit 2 blocks a tool call (standard error to the model) or a prompt (it never reaches the model); any other code continues, a non-blocking error shown to the user |
| Time limit | the hook's `timeout`; without one the agent waited 75 s for a `PreToolUse` hook and left a `UserPromptSubmit` hook behind at 30 s (P8-S1 E5); Peroun's test-run keeps its own limit |
| How it runs | through `/bin/sh` on macOS and Linux (`dash` on Debian), Git Bash by default on Windows (the runner test; PowerShell without Git, as documented), `shell: "powershell"` for `pwsh`; with `args`, the program without a shell; `CLAUDE_PROJECT_DIR` is the session's canonical folder |
| Hook types | `command` (also `args`, `shell`, `timeout`, `if`, `onFailure`, `statusMessage`, `once`, `async`, `asyncRewake`), `prompt`, `agent`, `http`, `mcp_tool`; Peroun edits `command` hooks and lists the others without editing them |

### When a change reaches a running session (P8-S1 E4)

| Category | Measured | Notice |
| --- | --- | --- |
| Permissions, environment, hooks, output style (the setting) | read again within 3 s of the settings file's change | applies now |
| Instructions, memory, rules | read at a session's start; a resumed session reads them again | restart |
| Commands, skills, output style files | the same | restart |
| Status line | not seen headless | restart |
| Model | a resumed session keeps the model its transcript records; a new session takes it | new sessions |
| Agents | a resumed session keeps the agents listing its history holds | new sessions |

Restarting a session means closing it and resuming it by its id. A category P8-S1 could not settle
is treated as "restart".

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
  (`peroun_paths::claude_home`), the managed folders of the running system (both Windows folders
  from `%ProgramFiles%` and `%ProgramData%` in `env`, the first that exists read), and, with a
  project, its canonical folder. `env` is always the environment the agent host gives the sidecar
  (`AgentHost::agent_env`: Peroun's own merged with the login shell's, Plan 6), never Peroun's own,
  so a `CLAUDE_CONFIG_DIR` set only in the shell profile is followed (Decision 44). When the
  provenance's user tier names a settings file outside that config directory, the user level is
  read-only with "The agent reads its user settings from another folder; Peroun does not edit
  this one". A project must pass `check_known` (a known repository or an open session's folder, as
  Plan 3's folders); anything else answers "Not a folder Peroun knows".
- **Levels.** `Level` is `managed`, `commandLine`, `local`, `project` or `user`, shown in that
  order, highest first. Managed and command line are read-only; local and project exist only with
  a folder; user always.
- **What each level holds.** Per level the view lists its settings file and its instruction file
  (present or not), and its agents, commands, skills and output styles; the project level also
  lists the project's memory folder (which lives under `<config>/projects/`). Each file is found
  by name only, never by following a link out of its root: a file or folder that is a link whose
  target lies outside the level's root is listed with "Links outside the agent's folders; edit it
  where it lives" and read-only (Decision 11). A level's link roots are its write roots
  (Section 8): the config directory for the user level and project memory, `<project>/.claude/`
  for the project and local levels' files there, and the two instruction files at the project's
  top, each its own root, so whatever the scan lists as writable a save accepts. On macOS and
  Windows names (`CLAUDE.md`, `.git`, `SKILL.md`) compare without regard to case. Folders are read
  one level deep, commands four
  (namespaces), skills one (`<name>/SKILL.md`), with the caps of the Limits table; an unreadable
  entry is counted, never fatal.
- **Names and descriptions.** An agent's, command's, skill's or output style's name comes from its
  file (the file name without `.md`, a skill's folder name, a command's namespace joined with `:`),
  its description from the front matter's `description` (cut to 500 characters, cleaned of
  control and hidden formatting characters, shown as text). A file whose front matter does not
  parse is listed with its problem.
- **Shadowed items.** An item of one kind and name at more than one level is marked at each lower
  level "Overridden by Project" (or the level that wins: the project's agents and output styles,
  the user's commands and skills, P8-S1 E2).
- **Command line.** With a folder chosen and an open default-agent session in it, the level shows
  that session's model (the one the owner chose at its start, `LiveSession.model`, which P8-T02
  adds), permission mode and connection profile name (the profile's id from `LiveSession`, named
  from the profiles list the overview is given); else "Set for each session: the model, mode and
  connection you choose when you start one".
- **Everywhere.** "Everywhere" has the managed and user levels only. Its provenance is asked at an
  empty scratch folder Peroun makes (`config-everywhere` in the app's cache folder, `0700` on Unix,
  refused unless empty), never the home folder,
  and the project and local tiers of that answer are dropped. When a known folder is the home
  folder (or any folder whose `.claude/settings.json` is the user level's file), a tier naming the
  same canonical file as a lower one is shown once, at the user level, and the project level says
  "This is the user level's file" and is read-only (Decision 45).

### 2. The view

- **Place.** A new activity bar item, "Agent configuration", after "Plugins and MCP", opens a
  sidebar view (the lazy `ConfigView`), with drill-down details and a Back button in place, as
  Plan 3's manager does. Its icon, `config`, joins the shared set as the 27th (Decision 4).
- **Top.** A Folder selector: "Everywhere" (the user level and the managed policy) and the folders
  Peroun knows; then three tabs, **Settings**, **Hooks** and **Files**; then a status line ("Read
  2 min ago", "Reading…", or the last error) and Refresh. The view reads when it opens, when the
  folder changes, on Refresh and after each save; while it is visible it asks
  `config_stamps(folder)`
  every 5 s, a fingerprint of the size and modification time of every file and folder the overview
  reads (no file is opened or parsed, no sidecar call), and reads the overview again only when the
  fingerprint changed (Decision 26).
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
  the hook form (the lazy `HookEditor`). Above the list, `disableAllHooks` shows as the one merged
  setting it is: "All hooks are off, set at User level" (every level that sets it named), which
  covers every level's hooks but managed ones, with "Turn all hooks off" (a writable level to set
  it at) or "Turn hooks back on" (removing it from each writable level that sets it, one reviewed
  save per level, each confirmed natively since it turns hooks back on (Decision 50); a managed
  `true` is shown read-only). When the managed policy allows managed hooks
  only, the tab says so above the list.
- **Files tab.** Groups Instructions, Memory, Agents, Commands, Skills and Output styles; each row
  has the name in code style, its level, its description and the shadow mark; selecting a row
  opens the file in an editor tab (Section 7). Each group has "New…" (a name and a level) and
  each row "Delete" and "Backups…".
- **Review dialog.** Every save from a form, a switch, a new file, a delete or a restore opens the
  lazy `ConfigDiff` dialog: the file's label and path, the diff of the masked text in the Changes
  view's style, the problems that stop the save (Save disabled), the code changes a native dialog
  will confirm (masked), the open sessions it reaches and whether they need a restart, and "Cancel"
  and "Save". An editor tab of a config file opened from the view opens the same dialog before its
  save; a config file opened any other way (the file tree, a chat link, quick open) saves through
  the same core checks, native confirmations, backup and notices without the dialog (Section 7).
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
  empty scratch folder of "Everywhere", Section 1) and the sidecar calls the agent library's
  `resolveSettings` with the setting
  sources Peroun's sessions use (`user`, `project`, `local`) and, on Windows, the registry policy,
  within 10 s. It answers, per tier the library reports (`user`, `project`, `local`, `flag`,
  `managed`, `policy`), the tier's file path when it names one and the key paths the tier sets
  (`model`, `permissions.allow`, `env.NAME`, `hooks.PreToolUse`), never a value; and the
  effective `model`, `permissions.defaultMode` (after the library's filter of escalating modes),
  `outputStyle`, `disableAllHooks`, `allowManagedHooksOnly` and `allowManagedPermissionRulesOnly`
  when they are plain strings or booleans, and `envModel`, the effective `env.ANTHROPIC_MODEL` by
  the same `modelOverride` test, which outranks `model` (Research). A time-out or an error answers
  `error` with the reason and no tiers, and the view falls back to the order of the Research table,
  saying "The agent's own order could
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
- **Masking.** An `env` entry is masked (`•••`, the mask Plan 3's redaction uses) when its name
  looks
  secret (`peroun_cli::mcp::is_secret_name`) or its value does (`peroun_cli::mcp::is_secret_value`:
  a known token prefix, a JWT, a run of 32 or more letters and digits, user info in a URL, a
  `Bearer` or `Basic` value); any other string value in the file is masked whole by the same value
  test, and otherwise word by word: every whitespace-separated word of it goes through Plan 3's
  word rule (`peroun_cli::mcp::redact_args`: a secret-looking word, the word after a secret-named
  flag or after `Bearer` or `Basic`, the value of a secret-named `NAME=value`), the whitespace
  between words kept, so `curl -H "Authorization: Bearer abc…"` in a hook, a status line, a rule or
  a helper shows `curl -H "Authorization: Bearer •••"`. A value masked whole is `hidden`, one masked
  in part is `partly` (its masked text shown). A masked value never leaves the core: forms show
  "Hidden" (or the masked text), with "Replace value" (write-only), and diffs show `•••` on both
  sides (Decision 41).
- **Forms.** Each form edits one level's file:
  - *Permissions*: three lists (Allow, Ask, Deny) of rule strings, added, edited, removed and
    reordered; the default mode (`default`, `acceptEdits`, `plan`, or "Not set"; a
    `bypassPermissions` already in the file shows read-only with "Peroun does not set the mode that
    skips every permission prompt; change it outside Peroun if you mean to", and the radios stay
    unset); extra folders, each picked in the core's folder dialog or typed as an absolute path.
  - *Environment*: rows of name and value; a masked value can be replaced or the row removed,
    never shown; a new value that looks secret asks in a native dialog: "This looks like a secret.
    It will be stored in clear in the agent's settings file and given to every session. A
    connection profile keeps it in the system keychain instead." with "Cancel" first and "Save
    anyway" (as Plan 3's Security 3).
  - *Model*: a model name or alias, or "Not set".
  - *Status line*: the command and its padding, or "Not set"; a command masked in part shows its
    masked text read-only with "Replace command".
  - *Output style*: the names the Files tab found at every level, or "Not set".
- **Edits.** A form sends `SettingsEdit`s (`set` a key path to a JSON value, `remove` a key path,
  `insert` into a list at an index, `removeAt` a list index, `move` a list item from one index to
  another, `replaceHidden` a masked value), never a whole file. At a masked path only `remove`,
  `removeAt`, `move` and `replaceHidden` are taken, so a masked rule can be moved or removed and a
  masked value is kept by the core's own copy; any incoming string holding `•••` is refused ("A
  hidden value cannot be sent back; replace it"), so a mask never lands in a file (Decision 42).
  `peroun_config::document::apply(text, edits)` changes only the spans those edits name: a new
  member is inserted after the last member of its object in the object's own indentation (two
  spaces when the file has none), a removed one takes its comma, and the file's line ends and final
  line end are kept. The result is parsed again, and `apply` fails unless the new tree equals the
  old one with exactly the edits applied.
- **Checks.** `peroun_config::check::settings(value)` checks every key the forms edit against the
  Research table's shapes and the Limits table, and the hook shapes of Section 5; a problem names
  its key path and what is wrong ("`permissions.allow[3]` is not a string"). Keys it does not know
  are left alone and listed as "Not checked by Peroun". A save with any problem is refused.
  `bypassPermissions` is a valid shape when read; `peroun_config::check::bypass_set(old, new)`
  names every permission-mode key the new value sets or changes to it, and a preview, save, restore,
  editor save or new file with any is refused with "Peroun does not set the mode that skips every
  permission prompt; change it outside Peroun if you mean to" (a value already in the file and left
  unchanged is kept byte for byte, Decision 14).
- **Previews.** `config_preview(target, edits, baseHash)` applies the edits to the file as read
  (a missing file starts as `{}` plus a final line end), checks the result, and answers a
  `Preview`: an id, the diff of the masked old and new text, the problems, the code changes it adds
  or changes and the guards it loses (each masked word by word; the full text appears only in the
  native dialog), and the
  sessions it reaches. The core keeps the new bytes under the
  id, at most 16 previews, each for 10 minutes; `config_save(previewId)` writes exactly those bytes
  (Section 8). An edit to a masked value carries no value from the webview except a replacement,
  so the core's own copy of the file decides what is kept.

### 5. Hooks

- **Reading.** `peroun_config::hooks::of(level, value)` lists each hook of a level's `hooks` object:
  its event, its group's matcher (absent, empty or `*` means "every"), its type, command and
  timeout, its position (group and index) and its key, the first 16 hex digits of the SHA-256 of
  the level, the folder, the event, the matcher, the hook's JSON as the file holds it and its
  occurrence (0 for the first hook with the same four, 1 for the next), so identical hooks differ.
  The webview's id for it is `<settings item id>/<key>`, and a turned-off record's
  `<settings item id>/off-<key>`, so an id names its file, level and folder and a record never
  collides with an identical live hook (Decision 43). An event
  Peroun does not know, a type other than `command`, or a member it does not know is listed
  "Not edited here" and kept as it is.
- **Adding and editing.** The hook form takes the level, the event (from the known list), the
  matcher (offered for the events that have one, with the values the Research table names as
  suggestions), the command (1 to 8,192 characters, no NUL) and the timeout (1 to 3,600 s, or the
  agent's default). A new hook joins the end of the first group with the same matcher, or a new
  group at the end of the event's list; an edit changes only that hook's command and timeout (its
  event and matcher are fixed; to move a hook, add it anew and remove the old one, Decision 49). A
  hook whose command is masked in part is edited with `command: null`, which keeps the core's
  command, or a new command typed in full. Each save goes through a preview and,
  because it adds or changes a command, the native confirmation of Section 8.
- **Removing.** Removes the hook from its group, and the group when it becomes empty, and the
  event when it has no group left; reviewed like any save, with no native dialog (it adds no code).
- **Off and on.** Turning a hook off is a reviewed save that removes it, after which Peroun keeps a
  record in `agent-config.json` in its own config folder: the level, the folder, the event, the
  matcher, the hook's exact JSON and when it was turned off. The Hooks tab lists records as "Off"
  hooks in their place. Turning one on inserts the JSON again by the rule for a new hook (the end of
  the first group with that matcher, else a new group at the end of the event), through a preview
  and the native confirmation, since it makes the command run again; the record goes only once the
  save is written. The file then means what it meant before, though its bytes and the hook's place
  within its group may differ. At most 1,000
  records; the file is read only up to 1,048,576 B and written atomically, and a file that does not
  parse is set aside as Plan 3's `extensions.json` is (`.corrupt-<ms>`, the newest three kept) and
  the run starts with no records, saying so once.
- **All hooks.** `disableAllHooks` is one merged setting (Research): "Turn all hooks off" sets
  `disableAllHooks: true` at the writable level the owner picks and removes a `false` from each
  writable level above it (the highest level that sets it decides, P8-S1 E2), and "Turn hooks back
  on" removes it
  from each writable level that sets it, each a reviewed save with the native confirmation of a
  lost guard (Section 8); a managed `true` cannot be undone here. Per-hook records are kept apart
  from it.

### 6. Test-running a hook

- **What runs.** "Test run" on a hook opens a panel with the sample input for its event: the fixture
  P8-S1 recorded from the real agent for that event, with Peroun's synthetic values (a session id
  `00000000-0000-4000-8000-000000000000`, a transcript path and `cwd` inside the scratch folder,
  `tool_name` `Bash` and `tool_input` `{"command":"echo sample"}` where the event has a tool). The
  owner may edit it; it must parse as JSON and be at most 65,536 B. "Run" asks the core.
- **The confirmation.** The core reads the hook from its file at that moment (the command shown is
  the command that runs) and shows a native dialog the webview cannot answer: "Run this hook
  command now? It runs as you with the sample input, starting in an empty scratch folder, for at
  most 60 seconds, without Peroun's keys or connection settings. This is not a sandbox: the command
  can read and change your files." with the exact command below in full (each hidden or control
  character shown as its code, so what is shown is what runs), "Cancel" first (the default) and
  "Run". Every test-run asks; nothing is remembered. Neither the dialog nor the run logs the
  command, the sample or the outputs.
- **How it runs.** One test-run at a time. The core makes a new scratch folder in `config-runs`
  in the app's cache folder (`hook-run-<16 hex digits>`, `0700` on Unix), writes an empty
  transcript file in it, and starts the shell P8-S1 found the agent uses (on Unix `/bin/sh -c
  <command>` as one argument list; "Test runs need the shell the agent uses, which was not found"
  when it is missing). On Windows a test-run is refused in 0.11.0 ("Test runs are not available on
  Windows yet", `TEXT_NO_WINDOWS_RUN`); running it through the shell the agent finds is P8-T13. It
  runs with the scratch folder as its working folder, the sample on its standard input (then
  closed), and the environment of the sidecar (the login shell's, Plan 6) less Peroun's session
  variables, the loader variables, every variable a connection profile sets, the agent sockets
  (`SSH_AUTH_SOCK`, `SSH_AGENT_PID`, `GPG_AGENT_INFO` and every name ending `_AGENT_SOCK`,
  `RUN_DROP_VARS`) and every variable whose name or value looks secret (Section 4), plus
  `CLAUDE_PROJECT_DIR` set to the scratch folder; `HOME` and `PATH` stay, so the command runs as it
  would for the owner (`run_vars`). On
  Unix the shell leads its own process group. The limit is the hook's own timeout or 60 s,
  whichever is lower; at the limit the group gets `SIGTERM`, then `SIGKILL` 1 s later (`taskkill /T
  /F` on Windows, as `guard::kill_tree`). Standard output and standard error are each kept to their
  first 65,536 B, the rest read and counted, so a chatty command never blocks. After the shell
  exits (or is killed and the grace has passed) the readers get one more `RUN_KILL_GRACE`; a
  process that left the group and still holds an output open stops being read, the result says
  "Output still open; stopped reading", and the run ends, so the one-at-a-time lock is always
  released. The folder is removed after.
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
  access rule admits it as a file granted earlier in the run. The grant's root is the file itself,
  so a relative open from a `Config` tab reaches no other file (in particular nothing else in the
  config directory, such as its credential file, transcripts or plugin files) and never carries the
  `Config` origin; a link in a config file to another file is opened from the file tree (Decision
  40). Plan 5's editor does everything else: highlighting, find, line ends, encodings, the conflict
  bar, unsaved-text guards.
- **Any way in.** Whether a file is a config file is decided by its canonical path, never by how it
  was opened: `config::write::config_route(path, roots, known)` names the level, kind and folder of
  every file under a config location (the config directory, a managed folder, a `.claude/` folder
  at any depth inside a known folder, and the known folder's two instruction files). It routes by
  the file's shape, not by what the view lists (Decision 51): any `settings*.json` there is a
  settings file; a Markdown file is the kind its folder names (`agents/` an agent, `commands/` at
  any depth a command, any file of a `skills/<name>/` folder a skill, `output-styles/` an output
  style, `rules/` instructions, the memory folder memory, `CLAUDE.md` instructions); its level is
  user for any file under the config directory (`<config>/settings.local.json` included), local for
  `settings.local.json` and `CLAUDE.local.md` of a known folder, else project, and its folder the
  one holding that `.claude/` (`<k>/sub` for `<k>/sub/.claude/`). Under the config directory only
  the files directly in it and the kind folders directly in it (`agents/`, `commands/`, `skills/`,
  `output-styles/`, `rules/`, `projects/<slug>/memory/`) route; a path in any other folder there
  (plugin caches under `plugins/`) is not a config path. A
  file of either shape whose folder names no kind (such as `<config>/notes.md` or
  `<k>/.claude/notes/a.md`) opens read-only with "Peroun cannot tell how the agent reads this
  file; edit it outside Peroun" (`TEXT_UNPLACED`). The editor's open and save commands and the
  viewer's text reads go through it: such a file opened from the file tree, a chat link or quick
  open saves only through Section 8 (checks, native confirmations, backup, notices), opens
  read-only with the route's line when it is not writable, and, when it is a settings file holding
  a masked value, never reaches the viewer or the editor as text (Decisions 38 and 39). Other files
  in those folders (a hook's script, `keybindings.json`) are neither settings nor Markdown and save
  as before: editing a script a hook runs is the owner's act in the editor, as editing any file the
  agent runs is.
- **The routing environment.** The roots come from the agent host's environment
  (`AgentHost::agent_env`), so the first routed open or viewer read of a run builds the host if no
  session has (the login shell read, within Plan 6's time limit; no sidecar starts), and that open
  waits for it. A failed read leaves Peroun's own environment, which is also the one the agent then
  starts with, so routing and the agent always read the same config directory (Decision 44).
- **Settings as text.** "Open as text" opens a level's settings file the same way, unless the file
  holds a value that would be masked: then it answers "This file holds values that look like
  secrets, so it opens only in the forms", and so does any other way of opening it as text. A
  managed file and a file that links outside its root
  open read-only, with their reason as the editor's read-only line.
- **Before a save.** For a `Config` tab, the editor's Save first calls `config_check(id, text,
  lineEnds)`: the core encodes the text as the save would, checks it (JSON settings by Section 4's
  checks; Markdown by its front matter: an opening `---` line must be closed, every field line is
  `key: value` or a list item, at most 50 fields, and an agent needs `name` and `description`), and
  answers the problems (`bypass_set` included), the diff of the masked texts, the code changes
  (masked) and the sessions reached. The lazy `ConfigDiff` dialog shows it; "Save" then calls
  `editor_save` as today, which for a config path checks again, asks the native confirmation when
  code changed, backs up and writes (Section 8). A save with problems is not offered; "Cancel"
  returns to the
  text. A front matter Peroun cannot read is a warning, not a problem, outside agents.
- **New files.** "New…" asks a name (`^[a-z0-9][a-z0-9-]{0,63}$`; commands may add namespace
  folders, each a name of the same form, at most three) and a writable level, and the core creates
  the file from a fixed template, never replacing one that exists ("A file of that name exists"),
  after the review dialog: an agent `---\nname: <name>\ndescription: \n---\n\n`, a command
  `---\ndescription: \n---\n\n`, a skill the folder `<name>` with `SKILL.md`
  `---\nname: <name>\ndescription: \n---\n\n`, an output style
  `---\nname: <name>\ndescription: \n---\n\n`, an instruction file empty. The new file opens in an
  editor tab. Instructions and memory files have fixed names, so their "New…" asks only the level.
  The local level holds only settings and instructions: "New…" there for an agent, command, skill
  or output style answers "The local level holds only settings and instructions". No template sets
  a code key or a permission mode.
- **Deleting.** "Delete" asks in the webview ("Delete `reviewer.md` from User? A backup is kept."),
  then the core backs the file up and removes it; a skill is deleted only when its folder holds
  `SKILL.md` alone ("This skill has other files; delete it in your file manager"); a memory folder
  is never deleted, only its files.
- **Project instruction files.** `<project>/CLAUDE.md`, `<project>/CLAUDE.local.md` and
  `<project>/.claude/CLAUDE.md` are config paths too, however they are opened, so their saves are
  checked and backed up the same way (before Plan 8 they saved through Plan 5's rule alone;
  Decision 10).

### 8. The config write rule

#### Security

- **Where.** A config write (a preview's save, an editor save of a `Config` id, a new file, a
  delete, a restore) lands only on a canonical path, every link resolved, inside one of:
  1. the agent's config directory, canonical, when it is an existing folder;
  2. a `.claude/` folder at any depth inside a folder that passes `check_known` at the time of the
     write (`<project>/.claude/`, `<project>/sub/.claude/`);
  3. exactly `<project>/CLAUDE.md` or `<project>/CLAUDE.local.md` of such a folder.
  No component of the path is `.git` (without regard to case on macOS and Windows); the managed
  folders are never written, and a path inside one
  is refused even when it also lies inside a root above. A folder Peroun creates (`agents/`,
  `commands/<ns>/`, `skills/<name>/`, `output-styles/`, `<project>/.claude/`) is created one level
  at a time below an existing root folder, never through a link. Every refusal is one fixed line:
  "This file is outside the agent's configuration folders", "Managed settings are read-only",
  "This file links outside the agent's folders; edit it where it lives".
- **What is checked again.** At the write the core reads the file again (bounded by its limit),
  compares its SHA-256 with the preview's or the editor's base and answers a conflict when they
  differ ("The file changed since it was read; review it again"), then runs the checks of Sections 4
  and 7 on the bytes it is about to write, `bypass_set` included; nothing the webview sends is
  written without passing them.
- **Code keys.** The core compares the code keys (Research) of the old and the new file, settings
  by `peroun_config::check::code_keys` and Markdown by `markdown_code_keys`, and their guard keys
  by `guard_keys` and `lost_guards`; when a code key is added or changed, or a guard is removed or
  loosened, it shows a native dialog before anything is written, whatever the path (a form, a hook
  switch, a new file, a delete, a restore, an editor save from the view or from anywhere else):
  "Save a change the agent acts on at its next start? It can make the agent run code or skip
  permission prompts." with each change in full, exactly as it will be written, secret-looking
  values included (hidden and control characters shown as their codes; Decision 52), and where it
  is ("A `PreToolUse` hook at Project level", "The status line at User level", "`env.NODE_OPTIONS`
  at User level", "An allow rule at Local level", "All hooks turn back on at User level: …", "Deny
  rule removed at Project level: …"), "Cancel" first (the default) and "Save". The answer is the
  dialog's return value in the core (Plan 3's ADR 0012 rule); the webview's review dialog never
  stands in for it. Removing a code key or adding a guard asks nothing (Decision 9). A delete
  reports every guard of the file it removes. When the old file does not parse, it holds no code
  keys and no guards for this comparison, so every code key of the new file asks, and
  `bypass_set` takes it as absent.
- **The dialog's length.** The dialog's message is built by one pure function,
  `config::confirm::confirm_text(changes)` (P8-T02, frozen): the question line, then per change an
  empty line, its place and its text's lines, hidden and control characters as `<U+XXXX>`, joined
  by `\n` with no final line end; the title and buttons are not part of it. Its size is counted in
  Unicode scalar values and its lines as the `\n`s plus one; `confirm_fits` holds when they are at
  most `MAX_CONFIRM_CHARS` and `MAX_CONFIRM_LINES`, so the system dialog shows it whole. A save
  whose message does not fit is refused with "This change is too long to confirm here; save it in
  smaller parts" (`TEXT_CONFIRM_TOO_LONG`), nothing written (Decision 54). "All hooks turn back on"
  lists the hook commands of the levels it reaches (the user level and every known folder's project
  and local files, read at the save), each cut to one line, in order while the message, with a
  last "and N more hooks" line for the rest, still fits.
- **Writers before Plan 8.** Plan 3's plugin switch writes `enabledPlugins` through the agent's own
  command. From Plan 8, turning a plugin on asks this native confirmation in the core first (P8-T05,
  in `extensions/plugins.rs`): the change "A plugin turned on at <Level> level" with the text
  `"enabledPlugins": { "<id>": true }`, the same title and message builder, "Cancel" first; a "no"
  runs nothing. Turning one off asks nothing; installing keeps Plan 3's own native question, asked
  before the command. Plan 2's "Always allow" answers are allow rules the agent writes after the
  owner's answer in its own prompt, and stay as they are (Decision 56).
- **Writing.** A replace goes through `peroun_edit::save::save` (atomic replace through a temporary
  file in the same folder, the conflict check again before the rename, permission bits kept, hard
  links refused on Unix, retries on Windows); a new file through `peroun_edit::save::create`, which
  creates it exclusively (never following a link) with `0600` for a settings file and the folder's
  default for the rest, writes, flushes and, on Unix, flushes the folder; a delete removes the file
  after its backup. Form edits keep the file's line ends (Section 4); editor saves keep Plan 5's
  rule. One config write runs at a time: previews' saves, editor saves of config paths, new files,
  deletes and restores all take the one writer lock in the host.

#### Backups

- Before every replace, delete and restore, the core copies the file's current bytes into
  `<app data>/config-backups/<id>/`, where `<id>` is the first 16 hex digits of the SHA-256 of the
  canonical path, beside a `path` file holding that path, as `<ms>[-<n>].bak`; folders `0700` and
  files `0600` on Unix. A copy equal to the newest backup is not made again. The newest 10 per file
  are kept, and all backups together at most 67,108,864 B, the oldest removed first, never the
  backup just made. Backups are never written inside a write root (the config directory or a known
  folder's `.claude/`); the app's data folder may lie inside a known folder such as the home
  folder, which is not a write root, so that alone refuses nothing.
- "Backups…" on a file lists its backups (time and size); choosing one opens a preview of the
  restore (the masked diff from the file now to the backup), and "Save" writes it through the
  write rule, backing up the current file first, with the same checks and confirmations as any
  save (a backup that sets `bypassPermissions` where the file does not is refused). "Delete
  backups" removes that file's backups. Backups are listed through the file's item, so those of a
  deleted file are reachable while its id lasts (the app run) and afterwards only from the data
  folder (a known limit; Plan 8b may list them by path).
- A backup of a settings file holds what the file held, secret values included, in clear, as the
  file does; it never reaches the webview except as a masked diff.

### 9. Telling open sessions

- **What changed.** After a write the core compares the old and new file: for a settings file the
  categories whose keys changed (permissions, environment, model, status line, output style,
  hooks, other; `env.ANTHROPIC_MODEL` counts as both environment and model), for a Markdown file its
  kind (instructions, memory, agent, command, skill, output
  style).
- **Which sessions.** Open sessions of the default agent (`agentId` absent): every one for a change
  at the user level; for the project's `settings.json`, those whose canonical folder is the
  project; for its `settings.local.json`, also those inside it when the project holds `.git`; for
  the project's Markdown items and memory, those whose canonical folder is the project or inside
  it (P8-S1 E1: a session in a subfolder never reads the project's `settings.json`).
- **The line.** Each such session gets one `notice` event, through the host as any agent event, so
  the chat shows it with no new code, the categories named in words ("permissions", "environment",
  "model", "status line", "output style", "hooks", "other settings", "instructions", "memory",
  "agents", "commands", "skills", "output styles"): "Agent configuration changed (hooks, model).
  Restart the
  session to use it: Session menu, Restart session." when a category needs a restart by
  `peroun_config::applies` (P8-S1's table); else, when one reaches new sessions only, "Agent
  configuration changed (model). New sessions use it; this one keeps what it started with."; else
  "Agent configuration changed (permissions); this session uses it now.". One line per session per
  write.
- **Restart.** The sidebar's session menu gains "Restart session" for an open default-agent session:
  it closes the session and resumes it by its id in the same tab, carrying the chat as Plan 2's
  restart does, with the same folder, profile and mode and no model, so the session keeps its own
  model (Decision 25); it is disabled during a turn with "Stop the agent first".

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
| Command namespace depth | 8 folders when listing, 3 when creating | `MAX_LIST_DEPTH`, `MAX_NEW_DEPTH` |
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
| A native confirmation's text | 4,000 characters in 40 lines (P2-T16 checks each system shows it whole) | `MAX_CONFIRM_CHARS`, `MAX_CONFIRM_LINES` (host) |
| A masked value | `•••`, for every value the secret tests catch; output values of 8 characters or more | `peroun_cli::mcp::MASK`, `MIN_MASKED_VALUE_CHARS` (host) |

**Named lists.** Not limits, but named the same way and fixed by P8-S1's E7 before P8-T02: in
`limits.rs`, `COMMAND_KEYS`, `LOADER_ENV`, `SERVER_KEYS`, `MODE_KEYS`, `BYPASS_MODE`
(`"bypassPermissions"`), `ASKING_MODES` (`["default", "plan"]` at least, strictest first),
`GUARD_KEYS`, `CODE_FIELDS` and `SHELL_LINE_PREFIX` (`"!"`), each holding at least the Research
table's entries (`ASKING_MODES` at most those the probe shows ask); in the host's `types.rs`,
`RUN_DROP_VARS` (`SSH_AUTH_SOCK`,
`SSH_AGENT_PID`, `GPG_AGENT_INFO`, and the suffix `_AGENT_SOCK`). P8-T02's
`code_key_lists_hold_the_ruled_minimum` checks each against the spec.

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
  envModel: string | null; defaultMode: string | null; outputStyle: string | null;
  disableAllHooks: boolean; managedHooksOnly: boolean; managedRulesOnly: boolean };
  error: string | null };
```

### IPC commands (Rust core)

| Command | Arguments | Answer | Task |
| --- | --- | --- | --- |
| `config_overview` | `folder: string \| null` | `ConfigOverview` | P8-T04 |
| `config_stamps` | `folder: string \| null` | `string` (a fingerprint of the size and modification time of every file and folder the overview reads; nothing parsed) | P8-T04 |
| `config_preview` | `target: ConfigTarget`, `edits: SettingsEdit[]`, `baseHash: string \| null` | `Preview` | P8-T05 |
| `config_save` | `previewId` | `ConfigSaved` | P8-T05 |
| `config_open` | `itemId` | `string` (the canonical path, now granted with the `Config` origin) | P8-T05 |
| `config_check` | `id` (viewer id of any config path), `text`, `lineEnds` | `Preview` | P8-T05 |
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

`editor_save` gains no argument: for a config path (`config_route`, any origin) it runs Section 8
and may answer the new `SaveOutcome` kinds `invalid { problems }` and `cancelled`; `editor_open`
and the viewer's text reads refuse a settings file holding a masked value with
`TEXT_SECRET_FILE`. `SessionMenu` gains the prop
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
type Masked = { kind: "plain"; value: unknown } | { kind: "hidden" }
  | { kind: "partly"; text: string };   // a string with secret-looking words masked
type SettingRow = { path: string; level: Level; value: Masked; overridden: boolean };
type SettingsView = { level: Level; itemId: string | null; baseHash: string | null;
  rows: SettingRow[]; problem: string | null; secret: boolean };
type HookRow = { id: string; level: Level; event: string; matcher: string | null;
  type: string; command: string; commandHidden: boolean; timeout: number | null; on: boolean;
  editable: boolean; runnable: boolean };
  // id "<settings item id>/<key>" or "<settings item id>/off-<key>"; command masked word by word
type ConfigOverview = { folder: string | null; levels: LevelInfo[]; settings: SettingsView[];
  effective: SettingRow[]; hooks: HookRow[]; allHooksOff: Level[]; provenance: string | null;
  status: string | null;   // one line, such as turned-off hooks that could not be read
  commandLine: { model: string | null; mode: string | null; profile: string | null } | null };
  // allHooksOff: every level whose file sets disableAllHooks: true (one merged setting)
type ConfigTarget = { level: Level; folder: string | null };
type SettingsEdit = { op: "set"; path: string[]; value: unknown } | { op: "remove"; path: string[] }
  | { op: "insert"; path: string[]; index: number; value: unknown }
  | { op: "removeAt"; path: string[]; index: number }
  | { op: "move"; path: string[]; from: number; to: number }
  | { op: "replaceHidden"; path: string[]; value: string };
  // no value may hold "•••"; at a masked path only remove, removeAt, move and replaceHidden
type Problem = { path: string; message: string };
type Reach = { sessions: number; restart: number; categories: string[] };
type Preview = { previewId: string | null; label: string; path: string; diff: FileDiff;
  problems: Problem[]; warnings: string[]; commands: string[]; reach: Reach };
  // previewId null: there are problems, or the preview is an editor check (config_check)
  // commands: each code change as "<place>: <text masked word by word>"; full text only natively
type ConfigSaved = { kind: "saved"; itemId: string } | { kind: "conflict" }
  | { kind: "cancelled" } | { kind: "invalid"; problems: Problem[] };
type Backup = { id: string; ms: number; bytes: number };
type HookInput = { event: string; matcher: string | null; command: string | null;
  timeout: number | null };   // command null: keep the hook's command as the file holds it
type HookRun = { code: number | null; timedOut: boolean; ms: number; stdout: string;
  stderr: string; stdoutCut: number; stderrCut: number; outcome: "continues" | "context"
  | "blocks" | "error"; decision: string | null; stillOpen: boolean };
  // stillOpen: an output was still held open after the exit; reading stopped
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
pub fn managed_dirs(env: &peroun_paths::Env) -> Vec<PathBuf>;                  // locations
pub struct Found { pub level: Level, pub kind: ItemKind, pub name: String, pub path: PathBuf,
    pub description: Option<String>, pub problem: Option<String>, pub outside: bool }
pub struct Scan { pub items: Vec<Found>, pub truncated: usize, pub unreadable: usize }
pub fn scan(roots: &Roots) -> Scan;                                               // scan
pub fn shadowed(items: &[Found]) -> Vec<Option<Level>>;                            // scan
pub fn stamp(roots: &Roots) -> String;              // scan: sizes and mtimes only, hex SHA-256
pub struct FrontMatter { pub fields: Vec<(String, String)>, pub body_start: usize }
pub fn front_matter(text: &str) -> Result<Option<FrontMatter>, String>;           // front
pub fn check_markdown(kind: ItemKind, name: &str, text: &str) -> (Vec<Problem>, Vec<String>);
pub struct Doc { /* text, spans, tree */ }
pub fn parse(text: &str) -> Result<Doc, ParseError>;                              // document
impl Doc { pub fn value(&self) -> &serde_json::Value; pub fn duplicate_key(&self) -> Option<String>; }
pub enum Edit { Set(Vec<String>, Value), Remove(Vec<String>), Insert(Vec<String>, usize, Value),
    RemoveAt(Vec<String>, usize), Move(Vec<String>, usize, usize) }
pub fn apply(text: &str, edits: &[Edit]) -> Result<String, Problem>;              // document
pub struct Problem { pub path: String, pub message: String }
pub fn settings(value: &Value) -> (Vec<Problem>, Vec<String>);                    // check
pub struct CodeKey { pub place: String, pub key: String, pub text: String }        // check
pub fn code_keys(value: &Value) -> Vec<CodeKey>;                                  // check
pub fn markdown_code_keys(kind: ItemKind, text: &str) -> Vec<CodeKey>;            // check
pub fn new_code(old: &[CodeKey], new: &[CodeKey]) -> Vec<CodeKey>;                // check: added or changed
pub fn bypass_set(old: Option<&Value>, new: &Value) -> Vec<String>;               // check: key paths
pub fn markdown_bypass_set(old: Option<&str>, new: &str) -> bool;                 // check
pub fn guard_keys(value: &Value) -> Vec<CodeKey>;                                 // check: GUARD_KEYS held
pub fn lost_guards(old: &[CodeKey], new: &[CodeKey]) -> Vec<CodeKey>;             // check: removed or loosened
pub struct Hook { pub key: String, pub occurrence: usize, pub event: String, pub matcher: Option<String>,
    pub kind: String, pub command: Option<String>, pub timeout: Option<u32>,
    pub group: usize, pub index: usize, pub json: Value, pub editable: bool }
pub fn hooks_of(level: Level, folder: Option<&Path>, value: &Value) -> Vec<Hook>;  // hooks
pub enum HookChange { Add { event: String, matcher: Option<String>, json: Value },
    Replace { json: Value }, Remove, Restore { event: String, matcher: Option<String>, json: Value } }
pub fn hook_edits(value: &Value, hook: Option<&Hook>, change: HookChange) -> Result<Vec<Edit>, Problem>;
pub const HOOK_EVENTS: &[&str];                                                   // hooks
pub fn mask(value: &Value) -> Value;  pub fn masked_text(doc: &Doc) -> String;    // mask
pub fn mask_words(text: &str) -> String;       // mask: Plan 3's word rule, whitespace kept
pub fn is_masked(value: &Value) -> bool;       // mask: true when any string holds MASK
pub enum Category { Instructions, Memory, Permissions, Environment, Model, StatusLine,
    OutputStyle, Hooks, Agents, Commands, Skills, OutputStyles, Other }
pub enum Applies { Now, Restart, NewSession }
pub fn applies(c: Category) -> Applies;                                           // applies
pub fn changed(old: &Value, new: &Value) -> Vec<Category>;                         // applies

// peroun-edit
pub fn create(path: &Path, bytes: &[u8], private: bool) -> Result<Stamp, EditError>; // save

// peroun-cli (made public by P8-T02; bodies unchanged)
pub fn is_secret_name(name: &str) -> bool;  pub fn is_secret_value(value: &str) -> bool;
```

The host's `app/src-tauri/src/config/` holds `mod.rs`, `types.rs`, `ids.rs` and `confirm.rs`
(P8-T02, frozen; `ids.rs` and `confirm.rs` real), and one file per lane's part: `overview.rs`
(P8-T04); `write.rs`, `previews.rs`,
`backups.rs`, `consent.rs`, `files.rs` (P8-T05); `hooks.rs`, `off.rs`, `run.rs` (P8-T06);
`provenance.rs`, `notice.rs` (P8-T07). In `peroun-config`, `limits.rs` and `locations.rs` are real
from P8-T02; `document.rs`, `check.rs`, `mask.rs` and `front.rs` are P8-T03's, `scan.rs` P8-T04's,
`hooks.rs` P8-T06's and `applies.rs` P8-T07's.

Every host entry point that a command, a test or another lane calls is a named function taking
its dependencies as arguments (Decision 37); the command is a thin wrapper that builds them from
the app's state. P8-T02 declares each with its exact signature in its Interfaces section, as a
compiled stub, and each task that consumes one copies the signature verbatim. The names:

- `config::types`: `ConfigState` (with `ConfigState::new`), `ConfigEntry`, `Written`,
  `CodeChange` (its `Debug` prints the place and the text's length only), `Consent`
  (`confirm_code`, `confirm_secret`, `confirm_run`), `ConfigDeps`;
  `config::ids`: `ConfigIds::{issue, pin, entry}` (real); `config::confirm`: `confirm_text`,
  `confirm_fits` (real); `extensions::consent`: `ConsentRequest::TurnOnPlugin` and its
  `consent_text` arm (real, P8-T02).
- `config::write` (P8-T05): `check_target`, `config_route`, `preview_with`, `preview_then_with`,
  `save_with`,
  `check_with`, `editor_save_config_with`; `config::previews`: `Held`, `Then`,
  `Previews::{hold, take}`; `config::backups`: `Backups::{new, dir, before, list, read, forget}`;
  `config::files`: `text_refused`, `open_with`, `new_with`, `delete_with`, `backups_with`,
  `restore_with`, `forget_backups_with`, `pick_folder`; `config::consent`: `NativeConsent`,
  `plugin_on_change`.
- `config::hooks` (P8-T06): `hook_edit_with`, `hook_remove_with`, `hook_set_on_with`,
  `hook_sample`; `config::off`: `OffRecord`, `OffRecords::{open, rows, add, drop, status}`;
  `config::run`: `Shell`, `hook_shell`, `run_vars`, `RunInput`, `run_with`, `hook_run_with`.
- `config::overview` (P8-T04): `OverviewDeps`, `overview_with`, `stamps_with`.
- `config::provenance` (P8-T07): `resolve_with`, `resolve`; `config::notice`: `reached`,
  `reach_of`, `announce_with`, `announce`.
- Real from P8-T02 outside `config/`: `ViewerState::admit_config(path)` and `Origin::Config` (the
  grant's root is the file itself); `editor::save::{editor_open_routed, editor_save_routed}` (the
  editor commands call them; a config path goes to `config::write`, any other to Plan 5's
  functions unchanged, and Plan 5's `editor_save_with` refuses a `Config` id); `viewer::read::
  text_allowed` (the viewer's text and byte reads call it); `AgentHost::agent_env` and
  `LiveSession.model`; `AgentHost::post_notice(key, text)` (a stub until P8-T07);
  `xtask::check::test_home_env(root, pid)` (the test home, Decision 48).

Every command lives in `config/mod.rs` as a thin wrapper (P8-T02, frozen) that builds the deps from
the app's state and calls one function above; the lanes write those functions' bodies, never a
command. The stub tests are split by the lane that fills each stub (Decision 53).

## Constraints

- Initial JS ≤ 170 KiB gzip -9 (174,080 B) and CSS ≤ 20 KiB, the existing gate. 0.9.0 leaves
  479 B under it by the gate's measure (173,601 B; P8-S1's M1), so P8-T02 first moves
  `PermissionCard` and `MessageActions` into lazy chunks (172,684 B), which leaves 1,210 B after
  its own planned graph; the plan then adds at most 768 B of initial JS: about 450 B in
  P8-T02 (the activity bar item, its icon, the view's slot and type, the `Config` origin's tab
  wiring) and 300 B in P8-T11 (the live-session restart path in the workspace). As Plans 4 to 6
  ruled, the shares are guidance; the gate and the plan cap, 173,452 B (M1's moved build plus
  768 B), bind.
- Lazy chunks, each declared in `app/ui/lazy-chunks.d/` (KiB gzip): `ConfigView` 14,
  `ConfigForms` 10, `HookEditor` 6, `ConfigDiff` 4, `configShared` 2 (the lazy-only wrappers in
  `config/configApi.ts`); `SessionMenu` keeps 4, `EditorView` 16 and `ViewerView` 6 (P8-T11's
  `beforeSave` wiring fits in it; the dialog loads through `ConfigDiffSlot`).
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
  fails when a test file under the plan's test paths calls `Env::current()`, `std::env::home_dir`,
  `dirs::`, `os.homedir()`, reads `HOME`, `USERPROFILE` or `CLAUDE_CONFIG_DIR` from the process
  (`env::var`, `var_os`, `process.env`), names `~/.claude`, or calls `resolveConfig` without
  `resolve`. As a second guard, from P8-T02 on `cargo xtask check` runs `cargo nextest` and the
  vitest suites (`npm run test:run`) with `HOME`, `USERPROFILE`, `CLAUDE_CONFIG_DIR`,
  `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_CACHE_HOME`, `XDG_STATE_HOME`, `APPDATA` and
  `LOCALAPPDATA` pointing into a fresh empty folder `target/test-home/<pid>` of its own (removed
  after), and `CARGO_HOME`, `RUSTUP_HOME` and `RUSTUP_TOOLCHAIN` passed through unchanged, so a
  test that slips past the guard reads nothing of the owner's (Decision 48).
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
  code keys of every class found in settings and Markdown; `bypassPermissions` set or changed
  found, one left unchanged not; secret names, values and embedded words masked in values, diffs
  and errors, never in a `Debug` output; front matter rules.
- **Write rule:** every root accepted and every path outside refused, links, `.git`, managed
  folders, a project that stops being known; conflicts by hash before and at the rename; create
  never replacing; permission bits; one writer for every path; backups made, deduplicated, pruned
  by count and bytes, restored; native confirmations for every class of code key, every lost
  guard, an unknown mode value and secret values, on the form, restore, delete, new file and editor
  paths, with the full text and within the dialog cap, cancelled dialogs changing nothing; nested
  `.claude/` files and deep command files routed by shape;
  `bypassPermissions` never written on any path; config files opened from the file tree checked
  and kept from the viewer when they hold secrets; relative opens from a config tab refused; masks
  never sent back; previews held, expired and capped.
- **Hooks:** listing, ids, add into an existing or a new group, edit, remove with empty groups
  pruned, off and on through records, the record file's caps and set-aside, the all-hooks switch;
  test-runs: the confirmation every time, the scratch folder made and removed, the environment
  without secrets, profile variables, session variables or agent sockets, the time limit with the
  group ended, a child that keeps an output open never holding the run, output caps, exit codes
  and decisions mapped, one at a time, managed and off hooks refused.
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
if wrong. P8-S1 confirms the facts they rest on. Decisions 4, 9, 14, 16, 22, 25, 26, 30 and 33
were changed, and 37 to 49 added, after the design review of the same day, under the same
delegation and the controller's rulings (Decision 14 is the controller's ruling).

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
4. **The view is an activity bar item with drill-down details; its icon, `config`, is the shared
   set's 27th, and the set's cap rises from 24 to 27.** — Plan 3's call, which the owner kept;
   panes stay free for the editor tabs the view opens. The set already holds 26 names (Plans 3 to 6
   passed the design pass's 24), and reusing an icon would give two activity items one picture.
   P8-T02 records the new cap in the design-pass spec and checks it in `icons.test.tsx`. — Three
   more icons than the design pass meant; the next new icon needs a design call.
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
   profiles.** — Plan 3's Security 3: the value lands in clear in the agent's file. — One more
   click.
9. **Adding or changing any code key (Research: commands, loader and shell variables, plugin and
   server switches, allow rules, any permission mode not on `ASKING_MODES`, and the Markdown fields
   that run commands or skip prompts), and removing or loosening any guard key (Decision 50), asks
   in a native dialog with the exact text, "Cancel" first, on every path that writes (forms,
   switches, new files, deletes, restores, editor saves from the view or from anywhere); removing a
   code key or adding a guard asks nothing.** — Each of them makes the agent run code or skip
   prompts at its next start, the webview is untrusted (ADRs 0012 to 0014), and its review dialog
   never stands in. Modes are allowlisted, not listed, so a mode a later release adds asks by
   default. — A dialog per such save, an added allow rule, a removed deny rule and a hook turned
   back on included; a code key the probe misses is only reviewed in the webview until the list
   learns it, while an unknown mode value asks.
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
    read-only in the forms.** — The agent takes the last of two keys (P8-S1 E6), but a span edit
    could change the one it ignores. — The
    owner
    fixes it as text first.
14. **The mode that skips every permission prompt (`bypassPermissions`) is never offered and never
    written by Peroun, on any path: forms, editor saves, restores, previews, new files and
    templates.** A save, restore or preview whose resulting file sets or changes any permission-mode
    key (`MODE_KEYS`, and front matter `permissionMode`) to it is refused in the core with "Peroun
    does not set the mode that skips every permission prompt; change it outside Peroun if you mean
    to"; a value already in the file and left unchanged is kept byte for byte, and it is shown
    read-only, with that line, where it is the effective mode. — Peroun never widens permissions on
    its own pages (Plan 2's rule for sessions), and a webview that could ask for it would be the
    widest hole the feature has (controller ruling). — The owner sets it in a terminal or another
    editor; a backup that holds it cannot be restored through Peroun; and an editor save over a
    settings file that does not parse is refused when the new text holds the value, even if the
    broken text held it already, since the old value cannot be read (Peroun fails closed; the
    owner repairs the file outside Peroun or removes the value).
15. **Turning one hook off removes it through a reviewed save and keeps its JSON in Peroun's
    `agent-config.json`; turning it on puts it back after the native confirmation.** — The agent has
    no switch for one hook, and a key of Peroun's in the agent's file could be refused by a release.
    — A record file that is lost or set aside loses the off hooks from the list; their JSON is still
    in the backups.
16. **`disableAllHooks` is shown as the one merged setting it is, with every level that sets it;
    "Turn all hooks off" sets it at a writable level and "Turn hooks back on" removes it from each
    writable level that sets it.** — In the agent's merge the highest level that sets it decides
    for every level's hooks but managed ones (P8-S1 E2), so a per-level switch would mislead, and
    "Turn all hooks off" also removes a `false` from each writable level above the one it writes. —
    A managed `false` keeps hooks on, and the line says so.
17. **A test-run asks every time, runs in an empty scratch folder with a cleaned environment, for
    the
    hook's timeout or 60 s at most, keeps 65,536 B of each output, one at a time, through the shell
    P8-S1 finds the agent uses.** — The scope's rules: native confirmation, scratch folder, time
    limit, output caps, no secrets. — A hook that needs the owner's folder or a secret behaves
    differently in the test (a known limit the panel states).
18. **Sample inputs are the shapes P8-S1 records from the real agent per event, with synthetic
    values, and the owner may edit them.** — The hook sees what it will see in a session. — A shape
    that changes in a release is stale until re-recorded; the owner can edit it meanwhile.
19. **Rules folders are listed as instructions, since P8-S1 found the installed agent reads them;
    plugin items, a skill's other files and imports inside instruction files wait for Plan 8b.** —
    Only files the agent is shown to read belong in "what applies". — Owners of those features use
    the editor or a terminal until Plan 8b.
20. **New agents, commands, skills and output styles come from fixed templates, with names
    `^[a-z0-9][a-z0-9-]{0,63}$`, created exclusively.** — Nothing is ever overwritten by a create,
    and names stay portable across the three systems. — A file with another name is created outside
    Peroun; Peroun still lists and edits it.
21. **Deleting asks in the webview and keeps a backup; a skill is deleted only when its folder holds
    `SKILL.md` alone; memory folders are never deleted.** — A delete of text runs no code and can be
    restored. — A skill with scripts is deleted in the file manager.
22. **Backups live in Peroun's data folder, ten per file and 67,108,864 B together, `0600`, never
    inside a write root (the config directory or a known folder's `.claude/`), and pruning never
    removes the backup just made.** — A restore needs the bytes, and the agent must never read
    a stray copy as configuration. — A backup of a settings file holds its secret values in clear,
    as
    the file does, outside the keychain; "Delete backups" removes them.
23. **Open sessions learn of a change through the existing `notice` event, one per session per
    write, saying restart, new sessions or now by P8-S1's table; a category the probe could not
    settle says restart.** — No chat code changes, and the owner learns what the change needs. —
    Changes made outside Peroun are not announced.
24. **Other agents' configuration is out of scope; the view says they keep their own, and Plan 8b
    reads their files where their makers document them.** — The protocol carries no configuration
    beyond the session options the chat already shows, and a reader per private format is Plan 6's
    deferred cost. — An owner of other agents configures them in their own files meanwhile.
25. **"Restart session" in the session menu closes an open default-agent session and resumes it by
    its id, with its folder, profile and mode and no model.** — The agent reads its configuration at
    start and resuming keeps the conversation; a resumed session keeps the model its transcript
    records whatever the settings say (P8-S1 E4), so a `model` change is announced for new
    sessions. — A session in a turn must be stopped first.
26. **While visible, the view asks `config_stamps` every 5 s (sizes and modification times only, no
    parse, no sidecar call) and reads the overview only when the fingerprint changes; nothing
    watches the files otherwise.** — Light: a full overview can scan 20,000 entries and wait 10 s on
    the registry. — A change that keeps a file's size and time is missed until Refresh; a change
    made elsewhere shows up to 5 s late, or when the view opens.
27. **The webview names files by ids the core hands out, never by path; only a folder is sent, and
    it must be known.** — ADRs 0013 and 0014: the page never names what the core reads or writes. —
    None known; ids last for the app run.
28. **A preview holds the exact bytes it showed; a save writes those bytes after checking the file's
    hash again.** — What the owner reviewed is what is written. — A preview left for 10 minutes must
    be made again.
29. **A new pure crate, `peroun-config`, and the host's `config/` folder with one file per lane's
    part.** — Testable without the app, and no two lanes edit one file. — One more crate to build.
30. **The command line level shows the open session's model, mode and profile name, read-only;
    P8-T02 adds `LiveSession.model` (the model chosen at the start), and the overview gets the
    profile names.** — They are the session's own flags, set when it starts, and `LiveSession` held
    neither. — None known.
31. **The output style form offers the agent's built-in styles that P8-S1 lists and the style files
    found at every level.** — The setting names either kind. — A style added in a later release is
    typed as text until the list is updated.
32. **The provenance call reads the Windows registry policy, within 10 s.** — On demand, unlike the
    session start that skips it, so the policy is shown. — A slow registry makes the view wait up to
    10 s, then fall back (Decision 2).
33. **P8-S1 runs the real agent only with a temporary home and config directory and a fake model
    service on `127.0.0.1`, and checks managed precedence only in the Linux container, where writing
    `/etc` touches no one's system; each run has `HTTPS_PROXY`, `HTTP_PROXY` and `ALL_PROXY` on a
    closed `127.0.0.1` port with `NO_PROXY=127.0.0.1`, no stored sign-in and no provider switch, a
    fake service that refuses any request without the made-up key and never logs headers, and the
    Linux cases run with `--network none`.** — Never the owner's configuration, credentials or a
    model; a moment's `lsof` sample misses short connections and child processes. — macOS and
    Windows managed paths rest on the documentation, read but not written.
34. **The plan's initial JavaScript share is at most 768 B, after P8-T02's moves free at least
    1,024 B.** — 0.9.0 leaves 479 B under the gate; P8-S1's M1 moves `PermissionCard` and
    `MessageActions` (917 B), and the plan cap is 173,452 B. — Two message parts load a moment
    after the message, as the question and plan cards already do.
35. **An ADR, "Peroun writes the agent's configuration files", takes the next free number.** — It
    changes ADR 0014's rule (a second origin that may write, with its own roots). — None known.
36. **Release 0.11.0.** — Plan 7, designed alongside, releases 0.10.0 first. — If Plan 7 ships a
    different number, P8-T12 takes the next minor.
37. **Every host entry point a command, a test or another lane calls is a named `_with` function
    taking its dependencies as arguments (`ConfigDeps`, `OverviewDeps`, `RunInput`, an
    `AgentHost`), declared as a compiled stub in P8-T02 and copied verbatim into each consuming
    task.** — Blind test authors work from the task file alone, so a name they must guess is a name
    the implementer guesses differently. — More signatures frozen early; a missed dependency is a
    change on `main` and a rebase.
38. **A file is a config file by its canonical path, not by how it was opened: `config_route`
    sends the editor's saves of any file under a config location through Section 8, whatever the
    origin; the webview's review dialog is offered only for tabs opened from the view.** — Plan 5's
    rule would otherwise save `settings.json` or `CLAUDE.md` opened from the file tree with no code
    check, confirmation or backup. The core checks, native confirmations and backups are the
    guarantee; the dialog is a courtesy the view adds. — A config file opened from the file tree
    saves without the diff dialog (the native confirmations still ask), and the editor of every
    such file costs a route check at open and save; the first routed open of a run waits for the
    agent host's environment (Decision 44).
39. **A settings file under a config location that holds a masked value never reaches the viewer or
    the editor as text, whichever way it was opened.** — Secrets are never shown; the file tree
    would otherwise show them in the code viewer. — Such a file is read and edited only through the
    forms; its history in the Changes view, which reads git, is outside this rule (a known limit).
40. **A `Config` grant's root is the file itself, so a relative open from a config tab reaches no
    other file and never carries the `Config` origin.** — The config directory also holds the
    credential file on Linux, transcripts and plugin files, which a relative open with the config
    directory as root would grant (and, with the `Config` origin, make writable). — A link in a
    config file to another file opens from the file tree instead.
41. **Masking applies Plan 3's word rule inside every string, besides the whole-value tests; a value
    masked in part is shown masked and can only be replaced.** — A hook command, status line, rule
    or helper with an inline token would otherwise show it in rows, diffs and previews. — A
    command with a secret-looking word is edited by typing it again in full.
42. **The webview never sends a masked value back: a hook form keeps the core's command with
    `command: null`, a list item moves with `move`, `remove` and `removeAt` work at masked paths,
    and any incoming string holding `•••` is refused.** — A round trip would write the mask into the
    file, and a masked rule could otherwise be neither moved nor removed. — One more edit kind in
    the span editor.
43. **A hook's webview id is `<settings item id>/<key>`, a turned-off record's
    `<settings item id>/off-<key>`, and the key's hash includes an occurrence index.** — The id then
    names the file, level and folder without new state, identical hooks never share an id, and a
    record never collides with a live twin. — Ids change when a hook moves within its group, so a
    stale panel answers "The hook changed since it was read; review it again".
44. **The config directory and every root come from the environment the agent host gives the
    sidecar (`AgentHost::agent_env`), and a user tier the provenance places elsewhere makes the user
    level read-only.** — A launch from the desktop rather than a terminal leaves a
    `CLAUDE_CONFIG_DIR` set in the shell
    profile out of Peroun's own environment, and Peroun would edit a folder the agent does not read.
    — Opening the view, or the first editor open or viewer read of a run (which routing needs),
    builds the agent host if no session has yet: the login shell read once, within Plan 6's time
    limit, as for the first chat, and that open waits for it. A failed read leaves Peroun's own
    environment, which the agent is then started with too, so routing never disagrees with the
    agent and needs no fallback union of roots.
45. **"Everywhere" asks the provenance at an empty scratch folder and drops its project and local
    tiers; a tier naming the same file as a lower one shows once, at the lower level.** — At the
    home folder the agent reads `~/.claude/settings.json` as project settings too, and the view
    would name the wrong level. — A known folder that is the home folder has a read-only project
    level.
46. **A test-run says it is not a sandbox, drops the agent sockets (`RUN_DROP_VARS`) as well as
    secrets, profile and session variables, keeps `HOME` and `PATH`, reads the hook from its file
    at the moment of the run, and stops reading an output a stray child keeps open one grace after
    the exit or kill, so the one-at-a-time lock is always released.** — It runs as the owner with
    their file access, an agent socket would let it sign or log in as them, and a held pipe would
    otherwise block every later run. — Output written after that point is lost, and the stray child
    may outlive the run (a known limit).
47. **Turning a hook back on restores its meaning, not its bytes: it joins the end of the first
    group with its matcher, or a new group at the end of its event.** — Serialised JSON cannot give
    back a file's original formatting or a pruned empty group, so one rule for adding keeps the
    code and the tests honest. — A hook's order within its group may change, which matters only
    when two hooks of one group depend on their order.
48. **The plan's tests never see the owner's home: the guard rejects every way of reading it, and
    `cargo xtask check` runs the Rust and vitest suites with the home, config and data variables
    pointing into an empty folder `target/test-home/<pid>`, one per gate run.** — A grep alone
    misses `env::var("HOME")`, `dirs::` and a sidecar test that calls the library's real resolver;
    the gate runs `cargo nextest` and `npm run test:run`, and rustup exports `CARGO_HOME`,
    `RUSTUP_HOME` and `RUSTUP_TOOLCHAIN` to its children, which pass through, so moving `HOME` keeps
    the toolchain; a folder per process keeps two gates in one target directory apart. — Existing
    tests that relied on the real home folder are found by P8-T02 on macOS, `cargo xtask linux` and
    the hosted Windows runner and given their own `Env` there; a CI-only failure found later on
    `main` is the orchestrator's to fix. Windows known-folder lookups (the system's known-folder
    call, which `dirs::` uses) ignore `USERPROFILE`, so a test reaching one would still see the
    owner's folders on Windows; the guard's ban on `dirs::` in config tests is what covers it.
49. **A hook's event and matcher are fixed when it is edited; only its command and timeout change.**
    — Moving a hook between groups is an add and a remove, which the owner can do in two reviewed
    saves, and the id then stays meaningful. — Changing a matcher takes two steps.
50. **Removing or loosening a guard key (`disableAllHooks: true`, a deny or ask rule, an asking
    permission mode, any the probe adds) asks the same native confirmation as a new code key, on
    every path, a delete included.** — The ruling covers every change that can make the agent run
    code or skip prompts at its next start, and these do it by removal: "Turn hooks back on"
    re-enables every level's hook commands without adding one. Removing a `default` mode loses
    nothing, since an absent mode is `default`. — A dialog for each removed deny or
    ask rule and each "Turn hooks back on"; a guard the probe misses is reviewed only in the webview
    until the list learns it.
51. **`config_route` decides by the file's shape at any depth (`settings*.json`, and Markdown in a
    folder that names a kind) under any `.claude/` folder inside a known folder, and under the
    config directory only for the files directly in it and its kind folders (plugin caches and
    other folders there are not config paths); a file of that shape whose folder names no kind
    opens read-only.** — The agent reads
    settings, agents and commands of a `.claude/` folder in the subfolder a session starts in,
    command files past the view's depth and a skill's other files; routing only what the view lists
    would leave those on Plan 5's plain save with no confirmation. Read-only for the unplaced fails
    closed where Peroun cannot name the checks. — Some files the view does not list are saved
    through the config rule (with a backup and maybe a dialog) or open read-only in Peroun; other
    files there (scripts, `keybindings.json`) save as before, and so do a plugin's files under the
    config directory (only where a known folder grants them, as its scripts already do), which the
    agent reads as the plugin's, never as a user item.
52. **The native confirmation shows every code change in full, secret-looking values included;
    only `confirm_secret` lists names alone.** — The ruling asks for the exact text, and a masked
    `NODE_OPTIONS` or a value padded to look like a token would have the owner confirm code they
    cannot read. The dialog is the core's, on the owner's own screen, and its text goes to no log,
    event or webview. Refusing secret-looking values for these keys instead would block real helper
    commands. — A secret in a command shows once in a system dialog someone could see over the
    owner's shoulder.
53. **The stub tests are split by the lane that fills each stub, one file per lane, which that
    lane's first test author deletes in its `test(<id>)` commit; P8-T02's frozen tests assert only
    what stays true.** — Implementers may not edit tests, so a frozen test of a stub turns red when
    its lane fills it (Plan 6 met this, commit `01836a3`). — Four more small test files; a stub's
    test lives only until its lane starts.
54. **A native confirmation's text is capped (`MAX_CONFIRM_CHARS`, `MAX_CONFIRM_LINES`), and a save
    whose changes need more is refused; the cap is measured on `confirm_text`, the one pure function
    that builds the message `NativeConsent` shows, in Unicode scalar values and `\n`-separated
    lines.** — A system message dialog may cut long text, which would break "exact text shown",
    and a cap measured on anything but the shown text could not be tested at N and N + 1. — A long
    hook command or a save of many code changes must be split, or made outside Peroun; P2-T16 may
    lower the cap per system.
55. **On macOS the probe runs the agent only once it is shown not to reach the owner's login
    keychain.** — The agent keeps its sign-in there, and `HOME` and `CLAUDE_CONFIG_DIR` may not
    change which keychain item it reads; a keychain prompt would also be a window. E0 reads the
    bundled library's keychain service name; if it does not follow the config directory, macOS rows
    come from the documentation and the Linux container, else each macOS run is under a
    `sandbox-exec` profile that denies the security server. — Fewer macOS measurements, made up for
    by P2-T16's real-app rows.
56. **Plan 3's plugin switch asks the native code confirmation before it turns a plugin on
    (P8-T05, one call in `extensions/plugins.rs`, the question `ConsentRequest::TurnOnPlugin` from
    P8-T02); installing keeps its own native question, and Plan 2's "Always allow" stays as it
    is.** — Controller ruling, round 3: enabling a plugin, or any write that adds or turns on an
    `enabledPlugins` entry, asks in the core first, since a plugin can start commands at the
    agent's next start; install already asks natively before its command, and "Always allow" is
    the agent's write after the owner answers its own prompt. — Turning a plugin on takes one more
    click, and Plan 3's tests that turn one on change with P8-T05; if a later agent writes
    `enabledPlugins` by another command Peroun runs, that path needs the same call.

## Amendments from P8-S1

From `docs/spikes/s9-config-probe.md`; each ruling there names its passages.

- **M1, the room.** 0.9.0's first chunk is 173,601 B by the gate's measure (479 B under it); P8-T02
  moves `PermissionCard` and `MessageActions` into lazy chunks (172,684 B) and the plan cap is
  173,452 B. Changed: Constraints (initial JS), Decision 34; the plan's Global Constraints;
  P8-T02's Files and Behaviour. With the placeholders, `configApi.ts` lands in `ConfigView`'s
  chunk and `configShared` is not emitted (P8-T02's UI paragraph).
- **M2, the binary.** `peroun-config`'s skeleton adds 16,544 B and no crate to the lock; nothing
  changes.
- **E0, isolation.** The keychain item's name follows the config directory; macOS runs went through
  a sandbox profile. Nothing changes.
- **E1, locations.** Rules folders are read and listed as instructions; both project instruction
  files are read; a parent folder's `CLAUDE.md` is read; `<config>/settings.local.json` is not; a
  lower-case `claude.md` counts on macOS and Windows; the memory slug uses the canonical folder,
  and only `MEMORY.md` is read at the start; commands are read at any depth (`MAX_LIST_DEPTH` 8); a
  session in a subfolder never reads the project's `settings.json` and reads its
  `settings.local.json` only in a git repository. Changed: Research (Locations, Precedence),
  Non-goals, Section 9 (which sessions), Limits, Decision 19, Plan 8b; the plan's Plan 8b line;
  P8-T02 (`memory_dir_uses_the_slug`, `MAX_LIST_DEPTH`), P8-T04 (rules, the canonical folder),
  P8-T05 (the deep command path), P8-T07 (Reach and its test), P8-T13.
- **E2, precedence.** Confirmed, except: commands and skills of one name take the user's, agents
  and output styles the project's; `disableAllHooks` is decided by the highest level that sets it.
  Changed: Research (Precedence, Guard keys), Section 1 (shadowed items), Section 5 (all hooks),
  Decision 16; P8-T04 (shadowing and its test).
- **E3, the library's merge.** Tiers come from `sources`; the managed tier has no path. Changed:
  P8-T07 (tier names and `path`).
- **E4, a running session.** Permissions, environment, hooks and the `outputStyle` setting apply
  now; instructions, memory, rules, commands, skills, style files and the status line need a
  restart; the model and agents reach new sessions only, since a resumed session keeps them.
  Changed: Research ("When a change reaches"), Section 9 (the line, restart), Decisions 23 and 25,
  Interfaces (`Applies::NewSession`); P8-T02 (`TEXT_NOTICE_NEW`), P8-T07 (`applies`, notices and
  tests), P8-T11 (restart).
- **E5, hooks.** `HOOK_EVENTS` is the library's 35 names; 16 recorded samples; shells, outcomes,
  time limits and hook types as measured; Windows test-runs are refused in 0.11.0, and running
  them through the shell the runner test found moves to P8-T13. Changed: Research (Hooks),
  Section 6 (the shell); P8-T02 (`HOOK_EVENTS`), P8-T06 (samples, `hook_shell`, tests), P8-T13.
- **E6, unreadable files.** The last duplicate wins; a file that does not parse or has a wrong-typed
  known key is ignored whole and silently. Changed: Decision 13 (reason); P8-T03 (the wrong-type
  problem and its test).
- **E7, names.** `COMMAND_KEYS`, `LOADER_ENV`, `SERVER_KEYS`, `MODE_KEYS`, `GUARD_KEYS`,
  `CODE_FIELDS` and `BUILT_IN_STYLES` as the spike lists them; `ASKING_MODES` stays `plan`,
  `default`. Changed: Research (Settings keys, Code keys, Guard keys); P8-T02 (`BUILT_IN_STYLES`),
  P8-T03 (the modes read).
- **E8, costs.** The scan passes 200 ms at its caps; it already runs off the main thread. Nothing
  changes.
- **E9, real-app rows.** Added to P2-T16.

## Amendments from the final review

Rulings of Plan 8's final review; where a section's text and a line here differ, the line here
holds.

- **Hooks turned back on from above.** A write that makes a higher level's `disableAllHooks` win
  over a lower level's `true` (for a user file in any known folder, for a project or local file in
  its own folder) loses the guard as removing the `true` does: one native confirmation, "All hooks
  turn back on", with the hooks it reaches. `<config>/settings.local.json` is not read for that
  list (E1).
- **The test-run dialog** is held to `MAX_CONFIRM_CHARS` and `MAX_CONFIRM_LINES` as the code
  confirmation is: a command that does not fit is refused with `TEXT_CONFIRM_TOO_LONG` before
  anything is asked or run. Test run is offered only for a command hook of a known event without
  `args` and without a `shell` other than `bash`, by one rule in the overview and the run.
- **Project search** leaves out every file that opens as text only through the forms
  (`TEXT_SECRET_FILE`), so a masked value never reaches the webview (Decisions 7 and 39). An
  editor save of such a file is refused with the same line.
- **Masks.** A mask in any segment of an edit's path is refused with `TEXT_MASK_SENT`; a
  duplicated key's name is shown with what looks like a secret masked.
- **Without git** a preview's diff comes from Peroun's own line diff (git's context and hunk
  headers, too large past four million compared cells); a save never depends on the diff.
- **Routing.** The write rule folds the case of its fixed names (`CLAUDE.md`, `CLAUDE.local.md`,
  `.claude`, `SKILL.md`, the item folders, `settings*.json`) on macOS and Windows, as the scan
  does (E1). Only `settings.local.json` and `CLAUDE.local.md` route at the Local level. Memory
  routes at the Project level with its folder, as the scan lists it, so its notice reaches that
  folder's sessions.
- **Turned-off hooks.** Both caps (`MAX_OFF_HOOKS` and `MAX_PEROUN_CONFIG_BYTES`) are checked
  before the settings write removes the hook, at the preview and again at the save.
- **A cancelled question** (the owner answers Cancel in a native confirmation) leaves the review
  held under its id and first time, so Save can be asked again until it expires.
- **Stamps** (`config_stamps`) read no profile and no keychain item; the overview lists profiles
  by name without the keychain.
- **Windows test-runs** are refused in 0.11.0 (`TEXT_NO_WINDOWS_RUN`); the runner test's shells
  (Git Bash by default and for `shell: "bash"`, PowerShell 7 for `shell: "powershell"`) are
  P8-T13's (E5).
- **Folders.** "Everywhere" stands on `config-everywhere` in the app's cache folder, not
  `<temp>`, made `0700` on Unix and refused unless empty; test-run scratch folders are made in
  `config-runs` beside it, also `0700`.

## Plan 8b

What Plan 8 leaves, for a follow-up planned after 0.11.0 from what the owner asks for
(`docs/tasks/P8-T13-agent-configuration-follow-up.md`):

- Other agents' configuration files, read-only first, where their makers document the format.
- Items that plugins bring (hooks, agents, commands, skills), shown read-only with their plugin.
- A skill's other files (scripts and resources), and imports inside instruction files followed and
  listed.
- Moving secret-looking environment values into a connection profile's keychain entry.
- Announcing changes made outside Peroun to open sessions.
- Test-running a hook with a real session's last input.
- Test-running a hook on Windows, through Git Bash or PowerShell as the agent finds them (the
  runner test's facts are in `docs/spikes/s9-config-probe.md`, Hooks).
- The tag characters (U+E0000 to U+E007F) in `peroun-cli`'s check for hidden characters, which
  the native confirmations already show as codes.
