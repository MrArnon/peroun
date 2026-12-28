# Agent configuration follow-up (Plan 8b)

Status: decided on 2026-12-27 by the coordinator under the owner's delegation ("choose the
recommended option every time"). Every call is listed as decision — why — cost if wrong in
[Decisions](#decisions); the owner reviews them later. The probe P8-S2 may amend passages; its
rulings go under [Amendments from P8-S2](#amendments-from-p8-s2), and the final review's under
[Amendments from the final review](#amendments-from-the-final-review). Parent:
[agent configuration](2026-12-30-agent-configuration.md) (Plan 8, 0.11.0), whose rules hold here
unless a line below changes them.

## Intent

Plan 8 gave the owner one place for the default agent's configuration and left a list for a
follow-up (its [Plan 8b](2026-12-30-agent-configuration.md#plan-8b) section and the umbrella
`docs/tasks/P8-T13-agent-configuration-follow-up.md`). Plan 8b finishes that list: what the agent
reads that the view did not show (items plugins bring, a skill's other files, imports inside
instruction files, keyboard settings, other agents' files), the review findings of 0.11.0 (one
list of hidden characters, one rule for which hooks can be test-run, git's function context in
hunk headers without git, no write to a level the view shows read-only), test-runs on Windows and
with a real session's last input, a key moved out of a settings file into a connection profile's
keychain entry, and open sessions told of changes made outside Peroun.

The agent stays the reader of its files and Peroun the careful writer. Nothing in this plan writes
outside Plan 8's roots, and everything it adds for other agents and plugins is read-only.

## Goals

1. **What plugins bring, in place.** The Files and Hooks tabs list the agents, commands, skills and
   hooks of every plugin the agent loads for the chosen folder, each marked "From plugin `<id>`"
   and read-only, beside the items of the levels.
2. **A skill's other files and an instruction file's imports.** A skill row lists the other files
   of its folder (scripts and resources), each opened in the editor; an instruction file lists the
   files its `@path` imports pull in, followed as the agent follows them, with the ones the agent
   skips or that lie outside its folders said so.
3. **Keyboard settings.** The agent's `keybindings.json` is listed in its own group and opened in
   the editor, saved through the config write rule with a parse check and a backup.
4. **Other agents, read-only.** A fourth tab, "Other agents", lists for each agent Plan 6 added the
   configuration and instruction files its makers document, at the user and project level, with
   whether each exists, and shows a file's text with secret-looking values masked. Nothing there is
   written.
5. **One list of hidden characters.** `peroun_cli::text::is_invisible_format` holds the tag
   characters (U+E0000 to U+E007F), and every place that shows or strips hidden characters uses it
   alone.
6. **One rule for test-runs, on every system.** One function in `peroun-config` says which hook can
   be test-run and through which shell; the overview and the run both call it; on Windows a
   test-run runs through the shell the agent finds (`git`'s `bash.exe` by default, `pwsh` when
   asked or when no `git` is found), under the same scratch folder, environment, limits and
   confirmation as on macOS and Linux.
7. **A real session's input.** A test-run's sample can be built from an open session's last tool
   call, prompt or answer for the hook's event, instead of the recorded sample.
8. **Hunk headers as git writes them.** The previews' own line diff writes git's function context
   after the second `@@`, so a preview looks the same with and without git.
9. **No write to a read-only level.** When the view shows a level read-only (the agent reads its
   user settings from another folder; the project file is the user file), every path that writes
   refuses it with the view's line: forms, hook switches, new files, deletes, restores and editor
   saves.
10. **A key moved to the keychain.** An environment entry holding the agent's API key or auth token
    (`ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`) in a settings file can be moved into a new
    connection profile: the core puts the value in the system keychain, then removes the entry
    through a reviewed save.
11. **Changes made outside Peroun told.** While a default-agent session is open, a change another
    program makes to a file the session read at its start (instructions, rules, commands, skills,
    agents, output style files, the status line or model setting) gives that session one notice
    saying a restart or a new session is needed.
12. **Backups of deleted files.** "Deleted files" lists the config files that have backups and no
    longer exist, and restores one through the write rule, whenever the app was started.
13. **Light.** Initial JavaScript does not grow (the plan's share is 0 B, the cap the release it
    starts from plus 128 B), and every new view is a lazy chunk with a budget.

## Non-goals

- Writing other agents' files, or reading their effective values: Plan 8b shows their documented
  files as masked text, read-only first; forms and precedence for them are later work (What is
  left).
- Changing what a plugin brings: its items are read-only; installing, turning on and off and
  removing plugins stays in Plan 3's manager.
- Test-running a plugin's hooks, which run from the plugin's folder with variables the agent sets
  for it: listed, not runnable.
- A notice for a change that applies at once (permissions, environment, hooks, the `outputStyle`
  setting): the session already uses it, as P8-S1's E4 measured, so a line would ask for nothing.
- A notice when the agent writes its own memory: it does so during sessions and reads topic files
  when it asks for them, so every write would be a false alarm.
- Watching config files while no default-agent session is open.

## Not in this plan

Items of the Plan 8b list that fail a rule that cannot bend, each with its reason and what would
bring it back. The umbrella's planned follow-up, `docs/tasks/P8-T27-agent-configuration-later.md`,
holds them.

- **Other secret-looking environment values moved into a profile.** A connection profile hands the
  agent one secret, its key, through the `apiKeyHelper` command that reads the keychain (Plan 2).
  Any other variable could reach the agent only in a settings file, a command line or the session's
  environment sent over the sidecar's pipe, and the Global Constraints forbid all three. Plan 8b
  moves the two variables a profile's key replaces (`ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`);
  the rest keeps Plan 8's warning. Back when the agent reads other variables from a helper command
  as it reads its key, or when the core starts the agent itself without the sidecar's pipe.
- **An agent whose makers do not document its configuration files.** P8-S2's E8 reads each Plan 6
  agent's current documentation; an agent whose files are not documented there (location and
  format) gets the line "This agent does not document its configuration files" and no listing, as
  Plan 6 did for history. Back when its makers document them.
- **Other agents' files that hold only sign-in data** (`auth.json`, `oauth_creds.json`, `.env`
  files, keychain stand-ins): never listed, since every value in them is a secret and masking would
  leave nothing to read. Not coming back.

## Anti-goals

- A write outside Plan 8's roots (the agent's config directory, a known folder's `.claude/` and its
  two instruction files), or any write to another agent's file, a plugin's file or a managed file.
- A secret shown: other agents' texts, plugin hook commands and imports' specs go through the same
  masking as Plan 8's values; a key moved to a profile never crosses the webview, a log, an argument
  list or the sidecar's pipe; the core reads it from the file and hands it to the keychain, and
  takes it out of that file's backups. Session samples are the one new place left unmasked
  (Decision 34): the chat already showed their values in the same webview, and the hook needs the
  input a session would give it.
- A file read because an instruction file names it: an import outside the agent's folders and the
  known folder is listed, never opened, read or checked for existence (Decision 35).
- A key lost: the keychain entry is written and read back before the settings file changes, and a
  write that fails leaves the entry in the file and the profile saved, saying both.
- A test-run on Windows presented as safer than on Unix: the same dialog, scratch folder, cleaned
  environment and limits; the run ends its whole process tree through a job object; it is not a
  sandbox, and the panel says so.
- A real session's transcript passed to a hook: a session sample takes the event's fields from the
  session's history, and its `transcript_path` and `cwd` still name the scratch folder.
- Noise: no notice for Peroun's own writes (Plan 3's plugin commands included), for changes that
  apply at once, or for the agent's
  memory; at most one notice per session per poll.
- A heavier first paint, or a network connection: nothing new loads at start; Peroun opens no
  connection (the plugin listing runs the agent's command-line tool as Plan 3's manager does, with
  the flag Plan 3 sets on every management command, under which `plugin list` tries none).

## Approaches considered

### Plugin items: the agent's own listing and the documented plugin layout (chosen), the agent's plugin cache files, or component names only

Plan 3's manager already runs the agent's `plugin list --json`, whose installed rows carry
`installPath`, the plugin's folder (Plan 3's C1). The plugin layout is documented: a manifest in
`.claude-plugin/plugin.json`, and `agents/`, `commands/`, `skills/` and `hooks/hooks.json` at the
folder's top unless the manifest names other paths. Reading the agent's private cache index would
follow an undocumented file; `plugin details` names components without their files or hook
commands. So the core asks the listing, keeps only the plugins the agent loads for the folder, and
scans each folder by the documented layout with Plan 8's scanner and limits.

### Other agents: masked text in the view (chosen), read-only editor tabs, or a parser per format

Their files are JSON, JSON with comments, TOML and Markdown, and their keys are each maker's own. A
parser and a precedence model per agent is the cost Plan 6 deferred for history. Opening them in
the editor would send their text to the webview whole, secrets included. A masked text in the
view's drill-down needs no parser: the core masks every line by Plan 8's word rule and by a
key-and-value rule that knows the three notations (`"name": value`, `name = value`,
`NAME=value`), and the webview gets only that text.

### Changes made outside Peroun: a stamp poll while a session is open (chosen), a file watcher, or nothing until the view refreshes

A watcher on the config directory would wake on every transcript line the agent writes under
`projects/`, and its behaviour on network folders and links differs per system. Plan 8's stamp
(sizes and modification times, no file opened) cost 12 to 14 ms at the scan's caps (P8-S1's E8);
polled every 5 s only while a default-agent session is open, only for the files those sessions
read at their start and at most `MAX_WATCHED_FILES` of them, it stays under 1 % of one core and
needs no new code path per system.

### The Windows shell: the agent's search order in the core (chosen), the agent library at run time, or `pwsh` always

The test-run promises the hook runs as it would in a session. The agent finds `git`'s `bash.exe` by
a fixed order (P8-S2's E1 reads it from the bundled library and checks it on the hosted Windows
runner) and falls back to `pwsh`; repeating that order in the core keeps the run in the core, where
its job object, environment and limits live. Asking the library would start the sidecar for a path,
and `pwsh` always would run a `bash` command line in the wrong shell.

### A key moved to a profile: the keychain first, then the reviewed removal (chosen), the removal first, or one step with a rollback

The keychain write is the step that can fail on its own (a locked keychain, a denied prompt); doing
it first, and reading the entry back, means the settings file changes only once the value is safe.
A failed or cancelled save then leaves the value in both places, which loses nothing. Removing
first, or rolling back a file after a keychain failure, can lose the only copy.

### Read-only levels: the view's ruling kept in the core and checked by every write (chosen), or the agent's answer asked at every write

The ruling rests on the provenance call (which file the agent reads as its user settings), a
sidecar call of up to 10 s. Asking it at each write would slow every save; keeping the overview's
answer for the run, and asking once when a write comes before any overview, holds every path to
the view's ruling at the cost of one call per run.

## Research

Read on 2026-12-27 from the agent's documentation of plugins, memory imports, skills and
keybindings, from Plan 3's and Plan 8's probes (`docs/spikes/s4-cli-shapes.md`,
`docs/spikes/s9-config-probe.md`) and from Peroun's code. P8-S2 confirms every row against the
installed agent with a temporary home and config directory and the fake model service (Plan 8's
P8-S1 Rules 3 to 5), and against the hosted Windows runner for the Windows rows; a row it changes
is amended here. `<config>` is the agent's config directory and `<project>` a known folder.

### Plugins (P8-S2 E3)

| Fact | As read |
| --- | --- |
| Which plugins | `plugin list --json` (Plan 3's C1): one row per plugin per scope, with `id`, `scope` (`user`, `project`, `local`, `managed`), `enabled`, `installPath` and, for project and local rows, `projectPath`; built-in rows (`<name>@builtin`) have no `installPath` |
| Loaded for a folder | a row that reads `enabled: true` in the listing run with the folder as `cwd` (P8-S2 E3: the listing answers per folder; run elsewhere, a project or local row reads `false`) |
| Layout | `<installPath>/.claude-plugin/plugin.json` (the manifest: `name`, `version`, `description`, and optional `agents`, `commands`, `skills`, `hooks` naming paths relative to the folder, or for `hooks` an inline event map); a manifest's `agents`, `commands` or `skills` replace the default folder `agents/*.md`, `commands/**/*.md` or `skills/<name>/SKILL.md`; its `hooks` add to `hooks/hooks.json`, which is always read; a plugin may have no manifest; a path leaving the folder fails the install; the plugin's `CLAUDE.md` is not read (P8-S2 E3) |
| Hooks file | `{ "hooks": { "<Event>": [ { "matcher": "…", "hooks": [ … ] } ] } }`, the settings file's `hooks` shape one level down; the manifest's inline object is the event map itself (`{ "<Event>": [ … ] }`; one wrapped in `hooks` runs nothing); commands may use `${CLAUDE_PLUGIN_ROOT}` |
| Names | every item a plugin brings is offered as `<plugin>:<name>`: agents, skills and commands, a command in a subfolder with its folders joined by `:` (`<plugin>:nested:x`); a level's item of the same name is offered beside it (P8-S2 E3) |
| Where | `installPath` lies under `<config>/plugins/` (Plan 3's C1 fixture); Peroun reads a plugin folder only there |

### Imports and a skill's files (P8-S2 E4)

| Fact | As read |
| --- | --- |
| Syntax | `@path` in an instruction file (`CLAUDE.md`, `CLAUDE.local.md`, a rules file), at the start of a line or after a space anywhere in it; the path relative to the importing file's folder, `~/` the home folder, or absolute; it ends at an unescaped space, and a backslash before a space keeps it (`@sub\ dir/x.md`, P8-S2 E4) |
| Depth | imports are followed up to 4 hops from the file the agent loaded (P8-S2 E4; the documentation's "5" counts that file) |
| Not followed | an `@` inside a code span or a fenced code block; a path that does not exist is skipped without a message; a file that is not text (any text file loads: `.md`, `.txt`, `.json`, `.sh`, no extension); `@` lines in a `SKILL.md` |
| Outside the project | from a project file, an import outside the project (`~/` included) waits for the owner's answer and is not loaded in a headless run; from a user-level file it is loaded (P8-S2 E4) |
| A skill's files | only `SKILL.md` is read at the start; other files of the folder are read or run when the skill's text asks for them, under the permission rules |

### Keyboard settings (P8-S2 E9)

| Fact | As read |
| --- | --- |
| Where | `<config>/keybindings.json`, user level only |
| Shape | `{ "bindings": [ { "context": "Chat", "bindings": { "<chord>": "<action>" or null } } ] }`; the action `command:<name>` runs the slash command `/<name>` as if typed; no action runs a shell command (P8-S2 E9) |
| When it applies | now: a running session takes a change within seconds (P8-S2 E9) |

### Shells (P8-S2 E1)

| System | The default | `shell: "bash"` | `shell: "powershell"` |
| --- | --- | --- | --- |
| macOS, Linux | `/bin/sh -c <command>` (P8-S1 E5) | `/bin/sh -c <command>` too: `bash` on `PATH`, `SHELL` and `CLAUDE_CODE_SHELL` change nothing (P8-S2 E1) | `pwsh`, else `powershell`, found on `PATH`, with `-NoProfile -NonInteractive -ExecutionPolicy Bypass -Command` and the command followed by a line end and `; if (-not $?) { if ($LASTEXITCODE -eq 2) { exit 2 } }`; neither: the hook fails and the session goes on (P8-S2 E1) |
| Windows | `git`'s `bash.exe`: `CLAUDE_CODE_GIT_BASH_PATH` when it names a fixed absolute path to a bash or sh program (else the agent falls back), else found from `git.exe` on `PATH` (the pattern `^(.+?)([\\/]usr)?[\\/]bin[\\/]bash\.exe$`), else `C:\Program Files\Git\bin\bash.exe`, then `C:\Program Files (x86)\Git\bin\bash.exe` (P8-S2 read the folders from the bundled library; the runner test confirms the order); without `git`, PowerShell | `git`'s `bash.exe` the same way | `pwsh.exe` from `PATH`, else `C:\Program Files\PowerShell\7\pwsh.exe`, `C:\Program Files\PowerShell\7-preview\pwsh.exe`, `C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe`, with the Unix arguments (the runner test confirms) |

### Hunk headers (P8-S2 E2)

| Fact | As read from git's documentation (`gitattributes`, "Defining a custom hunk-header") |
| --- | --- |
| Rule without a diff driver | the text after the second `@@` is the nearest line before the hunk's first line, in the old text, that begins with a letter, `_` or `$` |
| Length | at most 80 bytes, a UTF-8 character that would be cut dropped whole; trailing whitespace, a CRLF line's CR included, dropped (P8-S2 E2: git 2.54.0 and 2.39.5 agree) |
| Which git | `git diff --no-index` as Plan 8's previews run it, no attributes |

### A session's last input (P8-S2 E6)

| Event | From the session's history (`AgentHost::history`) | Fields the agent adds that history lacks |
| --- | --- | --- |
| `PreToolUse`, `PermissionRequest` | the newest tool call whose tool the matcher names: `tool_name`, `tool_input`, `tool_use_id` (the `toolUse` block's `id`; `PermissionRequest` has none); `model` (the newest `ready`), `permission_mode` (the newest `ready` or `modeChanged`, or `LiveSession`'s), `effort` (`{ "level": <the newest models event's effort> }`), `context_window` (`{ "context_window_size": <the newest contextUsage.windowTokens> }`) | `prompt_id`, `permission_suggestions` |
| `PostToolUse`, `PostToolUseFailure` | the same call and its result: `tool_response` (for `Bash` `{ "stdout": <text>, "stderr": "", "interrupted": false, "isImage": false, "noOutputExpected": false }`, for other tools the result's text), or `error` (the text of a result with `isError`) | `duration_ms`, `is_interrupt` |
| `UserPromptSubmit` | the newest prompt the owner sent: `prompt` | `prompt_id`, `permission_mode` |
| `Stop`, `SubagentStop` | `Stop`: the newest `turnEnd.text` as `last_assistant_message`; `SubagentStop`: the newest completed subagent task's `taskId`, `subagentType` and `summary` as `agent_id`, `agent_type`, `last_assistant_message` | `stop_hook_active` (`false`), `background_tasks`, `session_crons` (empty); `agent_transcript_path` (`<scratch>/subagents/agent-<agent_id>.jsonl`) |
| any other event | — (the recorded sample stays) | — |

`session_id` is the agent's session id, the `ready` event's `agentSessionId`; `cwd` and
`transcript_path` stay in the scratch folder (P8-S2 E6).

### Files the agent writes itself (P8-S2 E7)

| File | Written when | Plan 8b's notice |
| --- | --- | --- |
| `<project>/.claude/settings.local.json` (`permissions.allow`) | the owner answers "Always allow" | none: permissions apply at once |
| `<config>/projects/<slug>/memory/*` | the agent saves a memory | none: memory is left out |
| `<project>/.claude/settings.local.json` (`outputStyle`) | the session's `/output-style` (P8-S2 E7; the other commands a headless session takes, and Peroun's mode, model and effort controls, write no settings file) | none: it applies now |
| `<config>/.claude.json`, `<config>/projects/**`, `<config>/sessions/**`, `<config>/shell-snapshots/**`, `<config>/backups/**`, `<config>/plugins/**`, `<config>/todos/**` | state, transcripts and plugin caches | none: not config files |
| the scope's `settings.json` or `settings.local.json` (`enabledPlugins`, `extraKnownMarketplaces`) | Plan 3's Plugins view runs `plugin enable`, `disable`, `install`, `uninstall` or `marketplace add`, `remove`; a failed install rewrites `<config>/settings.json` with the same bytes (P8-S2 E7) | none: `SERVER_KEYS` are left out of the comparison, and an equal value is no change |

### Other agents' files (P8-S2 E8)

As P8-S2 read them on 2026-12-28 from the makers' pages and the packages' own sources
(`docs/spikes/s11-config-follow-up-probe.md`, E8); no agent moved out. `<home>` is the home folder
from the agent host's environment; a variable names the override the maker documents, read when it
is an absolute path; project paths are below `<project>`; system files lie below the system root,
with the folder name macOS uses and the one the other systems use. Level `system` is read-only
system policy. The last column's names are `SECRET_ONLY_FILES`; a folder of that name is never
entered.

| Agent (Plan 6 id) | User level | Project level | System level | Never listed |
| --- | --- | --- | --- | --- |
| `codex-acp` | `CODEX_HOME`, else `<home>/.codex`: `config.toml` (TOML), `AGENTS.md` | `.codex/config.toml`, `AGENTS.md` | — | `auth.json` |
| `gemini` | `GEMINI_CLI_HOME`, else `<home>`: `.gemini/settings.json` (JSON), `.gemini/GEMINI.md`, `.gemini/commands/**/*.toml` | `.gemini/settings.json` (JSON with comments), `GEMINI.md`, `.gemini/commands/**/*.toml` | `GEMINI_CLI_SYSTEM_SETTINGS_PATH`, else `GeminiCli/settings.json` (macOS) or `gemini-cli/settings.json`; `GEMINI_CLI_SYSTEM_DEFAULTS_PATH`, else `system-defaults.json` in the same folder | `.env`, `oauth_creds.json`, `google_accounts.json`, `gemini-credentials.json`, `mcp-oauth-tokens.json` |
| `qwen` | `QWEN_HOME`, else `<home>/.qwen`: `settings.json`, `QWEN.md` | `.qwen/settings.json`, `QWEN.md` | `QWEN_CODE_SYSTEM_SETTINGS_PATH`, else `QwenCode/settings.json` (macOS) or `qwen-code/settings.json`; `QWEN_CODE_SYSTEM_DEFAULTS_PATH`, else `system-defaults.json` in the same folder | `.env`, `oauth_creds.json`, `mcp-oauth-tokens.json`, `subscription_credentials.json`, `installation_id` |
| `opencode` | `OPENCODE_CONFIG` (a file), else `<home>/.config/opencode/`: `opencode.json`, `opencode.jsonc` (JSONC), `AGENTS.md` | `opencode.json`, `opencode.jsonc`, `.opencode/opencode.json`, `.opencode/opencode.jsonc`, `AGENTS.md`, `.opencode/agent/*.md`, `.opencode/command/*.md` | `opencode/opencode.json`, `opencode/opencode.jsonc` | `auth.json` |
| `copilot` | `COPILOT_HOME`, else `<home>/.copilot`: `settings.json`, `mcp-config.json`, `lsp-config.json` (JSON), `copilot-instructions.md`, `instructions/*.instructions.md`, `agents/*.agent.md`, `skills/*/SKILL.md` | `.github/copilot-instructions.md`, `AGENTS.md`, `.github/copilot/settings.json`, `.github/copilot/settings.local.json`, `.github/mcp.json` | — | `config.json` (sign-in data), `providers.json`, `mcp-oauth-config`, `mcp-secrets` |
| `vibe-acp` | `VIBE_HOME`, else `<home>/.vibe`: `config.toml`, `AGENTS.md` | `.vibe/config.toml`, `AGENTS.md` | — | `.env`, `oidc_tokens.json`, `oidc_tokens.sealed.json`, `mcp_oauth_tokens.json`, `auth_mechanism.json` |
| `kimi` | `KIMI_CODE_HOME`, else `<home>/.kimi-code`: `config.toml`, `mcp.json`, `AGENTS.md`; `<home>/.agents/AGENTS.md` | `.kimi-code/AGENTS.md`, `.kimi-code/mcp.json`, `AGENTS.md`, `agents.md` | — | `credentials`, `device_id` |

## Design

### Architecture

```text
Webview (lazy)                          Rust core (config/)                       peroun-config
Files tab: plugin rows, skill files, ─► config_plugin_items {folder}  ──────────► plugins: layout scan
  imports, Keyboard, Deleted files      (Plan 3's plugin list job)                imports: @path follow
                                    ─► config_overview (rows added)  ───────────► scan: skill files,
                                    ─► config_deleted, config_restore_deleted        keybindings
Other agents tab (OtherAgentsTab)   ─► config_other_agents, config_other_text ──► others: files, masks
Hooks tab: plugin hooks read-only       hooks::Hook::run_shell (one rule) ◄─────── hooks
Test-run panel: sample source       ─► config_sample_sessions, config_hook_session_sample (history)
                                    ─► config_hook_run: Shell per system, job object on Windows
Env form: Move to a profile         ─► config_move_key → Preview → save: keychain, then the file
Open sessions                       ◄── watch: stamp poll → notice (outside Peroun)  ◄─ stamps
```

Nothing new crosses the sidecar's pipe and the protocol does not change.

### 1. Plugin items

- **Which plugins.** `config_plugin_items(folder)` runs Plan 3's plugin listing (the same job
  runner, timeout and flag as the Plugins view, with the folder's canonical path as `cwd`) and keeps
  the installed rows that the agent loads for the folder (Research): `enabled: true` in that
  listing (which already answers for the `cwd`; for "Everywhere" an empty scratch folder is the
  `cwd`, so only user and managed rows read `true`, P8-S2 E3), and an `installPath` whose
  canonical form lies inside `<config>/plugins/`; a row
  outside that folder is left out and counted ("1 plugin folder outside the agent's folders was not
  read"). At most `MAX_PLUGINS` plugins, in the listing's order.
- **What each brings.** `peroun_config::plugins::scan_plugin(root)` reads the manifest (at most
  `MAX_SETTINGS_BYTES`, JSON; a folder without one is read by its default folders), takes its
  `agents`, `commands` and `skills` members when they name paths inside the plugin folder (a path
  that leaves it is a problem, not followed) in place of the default folder, else the default
  folders, and lists agents, commands, skills and hooks with Plan 8's scanner rules: names,
  descriptions cleaned and cut, caps, links out of the plugin folder read-only, front matter
  problems. Hooks come from `hooks/hooks.json` by Plan 8's `hooks_of` rule one level down, and
  also from the manifest's `hooks`: a path inside the folder (the same rule) or an inline event
  map (`hooks_of` on the object itself; a member named `hooks` inside it is not an event).
- **Rows.** Each item is a `ConfigItem` with `plugin` set to the plugin's id and `readOnly` "Part of
  plugin `<id>`; change it through the plugin" and the level of its install's scope (`user`,
  `project`, `local`, `managed`); each hook a `HookRow` with `plugin`, `editable: false`,
  `runnable: false`, its command masked word by word. Agent, command and skill rows show the name
  the agent offers (`<plugin>:<name>`, a command's subfolders joined by `:`, Research). Plugin
  rows never shadow a level's item and are never shadowed, as the agent offers both (P8-S2 E3);
  the view lists them after the levels' rows.
- **Ids.** A plugin's item and hooks file get ids of their own, `plg-<n>`, kept for the run in
  `ConfigState.plugin_files` apart from Plan 8's `ConfigIds` (which never holds a plugin file or an
  unrouted import, Decision 41), as other agents' `oth-` ids are; a plugin hook row is
  `plg-<n>/<hook key>`. Every
  id-based write path (delete, restore, backups, the hook edits, switches and run, the key move)
  resolves through `ConfigIds` only, so it answers an unknown item for a plugin's id before it
  touches a file (Decision 41).
- **Opening.** A plugin item opens in an editor tab through `config_open`, the one path that
  resolves `plg-` ids, read-only with its line: the grant is the file itself, as Plan 8's `Config`
  grants are, so the editor's open shows "Part of plugin `<id>`" rather than Plan 5's plain
  "cannot be saved" line, and the editor never saves it.
- **When.** The Files and Hooks tabs ask `config_plugin_items` when the view opens, when the folder
  changes and on Refresh, never on the 5 s stamp poll; a failed listing gives one status line
  ("Plugin items could not be read: …", redacted as Plan 3's errors are) and no plugin rows.

### 2. A skill's other files, imports and keyboard settings

- **A skill's files.** For each skill folder the scan lists every other file in it (not `SKILL.md`),
  at most `MAX_SKILL_FILES`, folders at most `MAX_SKILL_DEPTH` deep, links out of the level's root
  read-only, as `ConfigItem`s of kind `skillFile` with `parent` the skill's item id and the name
  the path inside the skill folder (`scripts/check.sh`). `config_route` routes every file of a
  `skills/<name>/` folder: `SKILL.md` and Markdown as Plan 8 does, any other file as `skillFile`.
  A `skillFile` save goes through the config write rule (roots, hash check again, backup, the
  writer lock, notices for "skills" with a restart); it has no keys, so no code comparison and no
  native dialog, as Plan 8 said of a hook's script (editing a file the agent runs is the owner's
  act). A file that is not text opens as the viewer opens any file, read-only.
- **Imports.** For each instruction file the scan lists (and each rules file), the core follows its
  `@path` imports by the Research rules with `peroun_config::imports::follow`: outside code spans
  and fenced blocks, at a line's start or after whitespace, ending at an unescaped space (a
  backslash before a space keeps it), relative to the importing file, `~/` from the agent host's
  home, at most `MAX_IMPORT_DEPTH` hops and `MAX_IMPORTS` in all per file, each file read once (a
  cycle is listed once with "Already imported"), each read at most `TEXT_LIMIT` and all of one
  overview's reads at most `MAX_IMPORT_BYTES_TOTAL` (past it the rest are listed, not read, and the
  overview's status says "Imports past 16 MiB were listed, not read", `TEXT_IMPORT_BUDGET`). Each
  import is a `ConfigItem` of kind `instructions` with `parent` the importing item's id and
  `importSpec` the `@…` text (cleaned, cut to `MAX_PATH_CHARS`, masked word by word as Plan 8's
  values); its `problem` is "Not found; the agent skips it" when the file does not exist. An import
  whose path routes to no config root has the `readOnly` "Outside the agent's folders; open it from
  the file tree", an id `imp-<n>` that resolves nowhere (never a `ConfigIds` id), and does not open
  from the view (Decisions 8 and 41); when it also lies outside the known folder it is listed one
  hop deep and nothing more: Peroun neither reads it, follows its own imports, nor checks that it
  exists (the agent asks the owner before it loads such a file; Peroun has no one to ask). "Outside"
  is decided lexically first, with `.` and `..` folded and no file-system call, against each root
  both as the environment names it and in canonical form (component-wise, the Windows `\\?\` prefix
  removed and case ignored there), so a config directory reached through a link or a temporary home
  under `/var` still counts as inside; only a path lexically inside is canonicalised, and one whose
  link leads out is treated as outside and not read. Only Markdown imports (`.md`) are read and
  followed, though the agent loads any text file (P8-S2 E4); any other inside file is listed and
  opens by its route, unread. An import inside a root opens and saves as that file's route says.
- **Keyboard settings.** `<config>/keybindings.json` is listed at the user level as kind
  `keybindings` in a "Keyboard" group of the Files tab and routes as `keybindings`: its save is
  checked to parse as JSON (Plan 8's parser, `MAX_SETTINGS_BYTES`, no duplicate keys), backed up,
  written by the write rule. It applies now (P8-S2 E9), so a save adds no restart notice and the
  outside-change poll never announces it. Its "New…" creates `{}` plus a final line end. No member
  is a code key: the one action that runs something, `command:<name>`, runs a slash command the
  owner could type, so no native confirmation is asked.

### 3. Other agents

- **The table.** `peroun_config::others::AGENT_FILES` holds, per Plan 6 agent id, the files of the
  Research table as P8-S2 rules them: level (`user`, `project`, `system`), the base (the home
  folder, a documented variable read from the agent host's environment, the project), the relative
  path or a folder with its pattern (`commands/**/*.toml`, `agent/*.md`), and the notation (`json`,
  `jsonc`, `toml`, `markdown`). An agent P8-S2 moves out has no row and its line (Not in this plan).
  The names in "Never listed" are never read, whatever a pattern matches.
- **The tab.** "Other agents" (the lazy `OtherAgentsTab`) lists each agent of Plan 6's table by its
  program in code style (`gemini`), whether Plan 6 found it installed, and its files for the chosen
  folder ("Everywhere": the user and system levels only): label, level, path, "Not present" or its
  size. System files lie below a system root the command passes (`PROGRAMDATA` on Windows,
  `/Library/Application Support` on macOS, `/etc` on Linux) and tests replace with a temporary
  folder, or at a documented variable's path (`gemini`'s `GEMINI_CLI_SYSTEM_SETTINGS_PATH`). Files
  come from `config_other_agents(folder)`, each with an id of its own (`oth-<n>`, kept
  for the app run, at most `MAX_CONFIG_IDS`) that no write path and no `config_open` knows, so a
  file such as `<project>/AGENTS.md` is read here as text only, whatever lies beside it.
- **The text.** Selecting a present file opens its masked text in the drill-down, read-only:
  `config_other_text(itemId)` reads at most `MAX_OTHER_FILE_BYTES` (the rest "cut"), decodes UTF-8
  with or without a BOM (any other bytes: "This file is not text"), and masks with
  `others::masked_lines(text, notation)`: for JSON that parses, Plan 8's `masked_text`; for every
  notation, each line through Plan 8's word rule, then any `"name": value`, `name = value` or
  `NAME=value` whose name is secret-looking (`is_secret_name`) has its value replaced by the mask up
  to the line's end or the value's closing quote. The answer carries the masked text, how many
  values were masked and whether it was cut; the text renders as text nodes with hidden characters
  shown, as Plan 8's Other keys do.
- **Nothing else.** No edit, no "Open in editor", no copy of a masked value; the line under the tab
  says "Read-only. Peroun shows these files; each agent reads them itself."

### 4. Hidden characters

- `peroun_cli::text::is_invisible_format` adds U+E0000 to U+E007F to its ranges. Every caller then
  strips (`clean`, `clean_line`), refuses (`peroun-agents`' program check, `mcp_spec`) or shows them
  as codes (the native confirmations) by the one list. `config/confirm.rs` and `config/consent.rs`
  drop their own range and call it alone, and their output is unchanged for every character
  (`<U+E0041>` for a tag letter) but one: U+061C (the Arabic letter mark, a direction control)
  joins the shared list, so the confirmations show it as `<U+061C>` instead of raw, and the
  program check, server names and command sources refuse or strip it like the other direction
  controls (amendment from the lane A review).
- The UI keeps its own wider list (`changes/visible.tsx`, U+E0000 to U+E0FFF), which already holds
  these.

### 5. Test-runs: one rule and Windows

- **One rule.** `peroun_config::hooks::Hook::run_shell(&self) -> Result<HookShell, &'static str>`
  decides: a hook that is not a `command` hook, has no command, is of an event not in `HOOK_EVENTS`
  or has `args` is refused with its line; `shell` absent is `HookShell::Default`, `"bash"` is
  `Bash`, `"powershell"` is `PowerShell`, any other value is refused ("This hook sets a `shell`
  Peroun does not run"). `Hook::run_refusal` is `run_shell().err()`; the host's own `run_refusal`
  goes, and the overview's `runnable` and `hook_run_with` both call the crate's. The crate's
  `TEXT_RUN_SHELL` and the host's go with them; lane A updates the two Plan 8 tests that expected
  `powershell` refused (`zsh` is the refused case now). Whether the shell
  exists is decided at the run, with its line (`TEXT_NO_SHELL`), so a row can say "Test run" on a
  machine that later lacks the program.
- **The program.** `config::run::hook_shell(env, kind)` answers the program and its arguments:
  - macOS and Linux (P8-S2 E1): `Default` and `Bash` are `/bin/sh -c`, as the agent runs both;
    `PowerShell` is `pwsh`, else `powershell`, found on the environment's `PATH`, with
    `-NoProfile -NonInteractive -ExecutionPolicy Bypass -Command` and the command followed by a
    line end and `; if (-not $?) { if ($LASTEXITCODE -eq 2) { exit 2 } }`; `TEXT_NO_SHELL` when
    neither is found. The agent refuses no `shell` the rule lets through, so `TEXT_SHELL_REFUSED`
    is the stub's answer only, until lane B.
  - Windows: `Default` and `Bash` are `git`'s `bash.exe` found in E1's order (the variable
    `CLAUDE_CODE_GIT_BASH_PATH` from the agent host's environment, an existing absolute file; else
    from `git.exe` on its `PATH`; else `Git\bin\bash.exe` under `ProgramFiles`, then under
    `ProgramFiles(x86)`), with `-c`; `Default` without `git`, and `PowerShell`, are `pwsh.exe` from
    `PATH`, else `PowerShell\7\pwsh.exe` and `PowerShell\7-preview\pwsh.exe` under
    `ProgramFiles`, else `System32\WindowsPowerShell\v1.0\powershell.exe` under `SystemRoot`, with
    the Unix arguments (P8-S2 E1 read the folders from the bundled library; the runner test
    confirms the order and the arguments, and a different answer is amended before P8-T17).
    `TEXT_NO_WINDOWS_RUN` goes: P8-T14 moves it out of the frozen `types.rs` into lane B's `run.rs`,
    and lane B deletes it with the Plan 8 test that expects it.
- **The run on Windows.** The same `run_with` as on Unix: the scratch folder, the sample on standard
  input, the cleaned environment (`run_vars`, with the Windows names matched without regard to
  case), `CLAUDE_PROJECT_DIR`, the output caps and the limit. The shell starts in no new window
  (`CREATE_NO_WINDOW`) and is assigned at once to a job object that kills its tree on close
  (`peroun_winproc::Job::kill_on_close`); at the limit, or after the shell exits, the job is
  terminated and closed, as Unix ends the group, and `guard::kill_tree` (Plan 8's `taskkill /T /F`)
  ends whatever the shell started before the assignment took hold. Paths in the sample keep Windows
  separators.
- **What the owner sees.** The native confirmation's text gains one line, "Shell: `<program>`"
  (`run_text(command, shell)`) with the program's full path, since `CLAUDE_CODE_GIT_BASH_PATH` can
  name any absolute file, and the result names it by its short label (`HookRun.shell`, `bash.exe`),
  so a `pwsh` run is never mistaken for a bash one. The dialog's cap and Plan 8's other wording
  stay.

### 6. Samples from a session

- **Which sessions.** `config_sample_sessions(hookId)` lists the open default-agent sessions the
  hook's level reaches by Plan 8's Section 9 rule (`notice::reached` on the hook's file): every one
  for the user level, those in the folder (or below it, as that rule says) for the project and local
  levels; each as `{ key, label }`, the label the session's folder name and the first 8
  characters of its key (no start time: the list reads no history). A
  managed hook, a turned-off record and a plugin hook list none, as they are not runnable.
- **The sample.** `config_hook_session_sample(hookId, sessionKey)` reads that session's history
  (`AgentHost::history`, its newest `MAX_SAMPLE_HISTORY` entries) and builds the event's input by
  the Research table: the newest matching entry's fields, the agent's session id (the `ready`
  event's `agentSessionId`) as `session_id`, its permission mode, model, effort and context window
  as the table says, and every field the history lacks as the recorded sample has it; `cwd` and
  `transcript_path` stay `<scratch>` and `<scratch>/transcript.jsonl`, so the run's promise (an
  empty scratch folder, no real transcript) holds. For the tool events the newest call whose tool
  name the matcher names: a plain name or names joined by `|` match exactly, an absent, empty or `*`
  matcher matches every call, and any other matcher takes the newest call of any tool and says so in
  the answer's `note` ("This matcher is a pattern; the newest call was taken"). An event the table
  does not cover, or a session with no matching entry, answers "This session has nothing to sample
  for `<Event>` yet" and the panel keeps the recorded sample.
- **What it carries.** The sample holds what the session's history holds, which the chat already
  showed the owner, unmasked (Decision 34): a token in a tool input stays as it was, so the hook
  gets the input a session gives it; it is never logged. It is pretty-printed JSON, at most
  `MAX_SAMPLE_BYTES` ("This sample is too large to run; edit it" past that), editable in the panel
  like the recorded one, and checked again by `hook_run_with` as any sample is. Nothing is read from
  the transcript file.

### 7. Hunk headers

`config::diff::line_diff` (moved from `write.rs`) writes each hunk's header as git does: after
`@@ -a,b +c,d @@`, a space and the function context when there is one, by the Research rule: the
nearest line before the hunk's first line, in the old text, whose first character is an ASCII
letter, `_` or `$`, its line end and trailing whitespace dropped, cut to `MAX_FUNC_CONTEXT_BYTES`
bytes at a character boundary, hidden characters kept as they are (the Changes view shows them).
P8-S2's E2 records git's headers for the synthetic pairs in `fixtures/config/diff/`, and the tests
compare the two byte for byte.

### 8. Read-only levels

- **The ruling.** `config::rulings::Rulings` (in `ConfigState`) keeps, for the app run, the
  read-only lines the overview gave the user level (`TEXT_OTHER_CONFIG_DIR`) and each folder's
  project level (`TEXT_SAME_FILE`), keyed by the canonical settings file and the level; every
  overview replaces the user-level entries, whatever its folder, and the project entries of the
  folder it read (`overview_with` records them through `OverviewDeps.rulings`, which the app's
  `config_overview` sets and `config_stamps` and Plan 8's tests leave `None`). When
  a write reaches a user-level file before any overview of the
  run, `rulings::ensure_with` asks the provenance once (at the "Everywhere" scratch folder, as the
  overview does) and records its answer; a failed call records nothing, so the level stays writable
  as in 0.11.0 and the documented order applies. An overview whose provenance fails records no
  user entry, so it clears a user ruling, as that overview shows the level writable (Decision 50).
- **Every path.** `rulings::refusal(rulings, path, level)` answers the line for a target whose
  level the ruling names: `TEXT_OTHER_CONFIG_DIR` for a `User` target and any path under the
  config directory, `TEXT_SAME_FILE` for a `Project` target under the folder that recorded it only
  (its `CLAUDE.md` too; a `Local` target stays writable, as Plan 8's view shows it, Decision 49).
  When the known folder is the home folder, the project's settings file is the user's own, and the
  user level stays writable, as in Plan 8. Previews from forms and hook switches, saves, new files,
  deletes, restores (of a live or a deleted file), key moves and editor saves of any origin call it
  before anything else and answer the line as a problem (previews) or an error (saves); the editor
  opens such a file read-only with the line. A ruling that clears (the next overview finds the
  agent reads this folder again) lets writes through again.
- **The editor.** The editor's open and save live in Plan 5's `editor/save.rs`, which P8-T14 edits
  once, coordinated with Plan 5b, and then freezes: `editor_open_routed` takes a `refused` closure
  whose line, when any, is the open's read-only reason (the rulings', or a plugin item's
  `TEXT_PLUGIN_READ_ONLY` in place of `CANNOT_SAVE`), and `editor_open` and `editor_save` ask
  `ensure_rulings` first for a config path only, so an ordinary file never waits on the
  provenance call (Decision 37).

### 9. Moving a key to a profile

- **Offered.** In the Environment form, an entry named `ANTHROPIC_API_KEY` or
  `ANTHROPIC_AUTH_TOKEN` at a writable level shows "Move to a connection profile". It asks a profile
  name (1 to `MAX_PROFILE_NAME_CHARS` characters, no control character).
- **The preview.** `config_move_key(itemId, name, profileName)` reads the entry's value from the
  file in the core, and answers a preview that removes the entry (Plan 8's `remove` edit), with one
  warning: "Sessions that use your own settings no longer get this key; start them with the profile
  `<name>` instead." The profile is a new one, its id `key-<12 hex digits>`, of kind API key, or
  Gateway with the base URL when the same file's `env.ANTHROPIC_BASE_URL` passes the profile form's
  URL rule (https, or http for localhost only); the value is never in the preview, the webview or a
  log. A masked or missing value, a value that is empty or longer than `MAX_ENV_VALUE_CHARS`, or a
  name not of the two answers a problem.
- **The save.** `save_with` of such a preview runs the hash check, Plan 8's checks (`gate`) and
  only then the keychain step, so a changed file, an invalid text or a cancelled question leaves the
  keychain untouched. The keychain step reads the value again from the bytes the hash check read,
  saves the profile with the value through `ProfileStore::save` (the keychain), reads the entry
  back and compares; then the backup and the write of the file without the entry follow. A
  keychain failure removes the profile again (`KeyStore::forget`) and answers "The key could not
  be stored in the system keychain; nothing changed"; if the removal fails too, "… and the new
  profile `<name>` could not be removed; delete it in Connection profiles"
  (`TEXT_KEY_PROFILE_LEFT`). A failure after the keychain step (the backup, the write, or a
  conflict found at the write) answers "The profile `<name>` holds the key; the settings file still
  holds it too", so nothing is lost (Decision 43).
  The native confirmation is not asked (removing an entry adds no code), and the reach and notices
  are Plan 8's for an environment change.
- **The backups.** Plan 8's write rule backs the file up, key included, before it changes, and up
  to ten earlier backups hold it too. After the file write lands, the core removes the moved entry
  from every backup of that file whose entry holds the same value (Plan 8's `remove` edit on the
  backup's text, written back in place), so no copy in clear stays in the data folder. A backup it
  cannot read, parse or rewrite keeps the key, and the save's warning says how many ("N backups of
  this file still hold the key; delete them from Backups…", `TEXT_KEY_BACKUPS_LEFT`) (Decision
  36).

### 10. Changes made outside Peroun

- **What is watched.** While at least one open default-agent session exists, `config::watch` polls
  every `OUTSIDE_POLL_MS` the stamps (`peroun_config::stamps::stamps`: path, size, modification
  time; no file opened; it filters `scan::walk_paths`, the walk Plan 8's `stamp` makes, so the two
  never drift; the managed and user levels are walked once per poll, each folder's levels once,
  and each walk is given what is left of `MAX_WATCHED_FILES` and stops there, so a poll never walks
  more than that many files, P8-S2's M3) of
  at most `MAX_WATCHED_FILES` files those sessions read at their start: the user
  level's settings, instructions, rules, agents, commands, skills, output styles and keyboard
  settings (these once lane C's walker lists them, Decision 48), and for each session's folder (at
  most `MAX_WATCHED_FOLDERS`, the oldest session's
  first) the project and local files Plan 8's Section 9 says reach it. Memory folders are not
  watched. With no such session the poll stops, and starts again with the next session.
- **A change.** A file whose stamp differs from its baseline and is the same in
  `OUTSIDE_SETTLE_POLLS` polls in a row is a change; the first poll after the watch starts (or after
  a folder joins) sets the baselines and announces nothing. For a settings file the core then reads
  it (at most `MAX_SETTINGS_BYTES`) and compares it with the value it kept from the baseline by
  `peroun_config::applies::changed`, with every top-level `SERVER_KEYS` key removed from both
  values first (Decision 47); a file that does not parse gives `Other`. A Markdown file gives
  its kind's category. A file that appears or goes counts the same.
- **Peroun's own writes.** Every config write (forms, switches, new files, deletes, restores, editor
  saves, key moves) calls `watch::wrote(path)` after it lands, which sets that file's baseline
  (stamp and value) to what was written, so Plan 8's own notice stays the only one. Plan 3's
  plugin and marketplace commands, which the agent's command-line tool runs for Peroun, write only
  `SERVER_KEYS` keys (`enabledPlugins`, `extraKnownMarketplaces`) into the scope's settings file,
  and the comparison leaves those keys out, so they are never announced as outside changes.
- **The line.** The categories whose `applies` is `Restart` or `NewSession` are kept, the others
  (`Now`) dropped; when any remain, each session the file reaches (Plan 8's `reached`) gets one
  notice per poll, all files of that poll merged: "Agent configuration changed outside Peroun
  (instructions, commands). Restart the session to use it: Session menu, Restart session."
  (`TEXT_NOTICE_OUTSIDE`), or for new-session categories only "Agent configuration changed outside
  Peroun (model). New sessions use it; this one keeps what it started with."
  (`TEXT_NOTICE_OUTSIDE_NEW`). The categories are named in words as Plan 8's notices name them.
- **Cost.** One stat per watched file per poll; the poll runs on its own thread, never the main one.

### 11. Backups of deleted files

- `config_deleted()` lists, from the backups folder, every file whose `path` record names a file
  that no longer exists and that `config_route` places in a root today (a path no longer under any
  root, or under a level now read-only, is left out), newest first, at most `MAX_DELETED_LISTED`:
  label, level, kind, the path for display, and its backups (time, size). Each has an id.
- `config_restore_deleted(deletedId, backupId)` answers a preview that creates the file with the
  backup's bytes (base hash "absent": a file there now is a conflict at the save), checked and
  confirmed as any new file is (`bypass_set`, code keys and guards against an empty old file), and
  saved through `peroun_edit::save::create` and the write rule's folder creation.
- The Files tab's "Deleted files…" at the end of the groups opens the list; Plan 8's "Backups…" on
  a live file is unchanged.

### 12. The view

- **Files tab.** Plugin rows sit in each group after the levels' rows, with "From plugin `<id>`"
  and no Delete or Backups; a skill row expands to its files; an instruction row expands to its
  imports, each with its spec in code style and its line ("Not found; the agent skips it", "Outside
  the agent's folders; open it from the file tree", "Already imported"); a "Keyboard" group holds
  `keybindings.json`; "Deleted files…" ends the tab.
- **Hooks tab.** Plugin hooks are listed in their event with "From plugin `<id>`", no switch, no
  Edit, Remove or Test run.
- **Other agents tab.** Section 3; the line "Other agents keep their own configuration." goes.
- **Test-run panel.** "Sample" offers "Recorded" and each session `config_sample_sessions` lists;
  choosing one fills the sample (the owner may still edit it). The result names the shell. On
  Windows the panel's "not a sandbox" line stays as on Unix.
- **Environment form.** "Move to a connection profile" on the two key entries (Section 9); the
  review dialog shows the preview's warning, and a saved answer's `warning` shows under the form.
- **Read-only levels.** Forms and switches of a level the overview marks read-only are disabled with
  its line, and an answer refused by the core shows the line.
- **Text and accessibility.** As Plan 8: no product or brand name (agents by their programs in code
  style), text nodes only, hidden characters shown, WAI-ARIA for the new tab, the expanders
  (`aria-expanded`) and the sample choice, colour never the only signal.

### Limits

Each limit is a named constant of `crates/peroun-config/src/limits.rs`, or, for a row marked
(host), of `app/src-tauri/src/config/types.rs`, or (UI) of `app/ui/src/config/limits.ts`. P8-T14
extends `config_limits_match_the_spec` and `ui_limits_match_the_core` to every new row. Plan 8's
rows hold unchanged. Every limit has a test at N and N + 1 in the task that enforces it.

| What | Limit | Constant |
| --- | --- | --- |
| Plugins read for one folder | 100, then "and N more" | `MAX_PLUGINS` |
| A plugin's manifest or hooks file | 1,048,576 B | `MAX_SETTINGS_BYTES` (Plan 8) |
| A plugin's items of one kind | 1,000 | `MAX_ITEMS_PER_KIND` (Plan 8) |
| A skill's other files | 200, in folders at most 4 deep | `MAX_SKILL_FILES`, `MAX_SKILL_DEPTH` |
| Imports followed from one instruction file | 4 hops (P8-S2 E4); 100 in all; each spec at most 4,096 characters | `MAX_IMPORT_DEPTH`, `MAX_IMPORTS`, `MAX_PATH_CHARS` (Plan 8) |
| An imported file read | 10,485,760 B | `peroun_edit::text::TEXT_LIMIT` |
| Imported files read for one overview | 16,777,216 B in all, the rest listed, not read | `MAX_IMPORT_BYTES_TOTAL` (host) |
| Other agents' files for one agent | 50 | `MAX_OTHER_FILES` |
| An other agent's file read | 1,048,576 B, the rest "cut" | `MAX_OTHER_FILE_BYTES` |
| The outside-change poll | every 5,000 ms while a default-agent session is open; a change after 2 equal polls | `OUTSIDE_POLL_MS`, `OUTSIDE_SETTLE_POLLS` (host) |
| Folders watched | 64 | `MAX_WATCHED_FOLDERS` (host) |
| Files watched | 5,000, user level first, then the folders oldest session first; the walk stops there (P8-S2 M3: a poll of 64 folders then costs at most about 44 ms) | `MAX_WATCHED_FILES` |
| History read for a session sample | the newest 2,000 entries | `MAX_SAMPLE_HISTORY` (host) |
| A session sample | 65,536 B | `MAX_SAMPLE_BYTES` (Plan 8) |
| Function context in a hunk header | 80 bytes (P8-S2 E2) | `MAX_FUNC_CONTEXT_BYTES` (host) |
| Deleted files listed | 1,000 | `MAX_DELETED_LISTED` (host) |
| A profile name from a key move | 1 to 64 characters, no control character | `MAX_PROFILE_NAME_CHARS` (host; the UI mirrors it) |
| A key moved | 1 to 32,768 characters | `MAX_ENV_VALUE_CHARS` (Plan 8) |
| `keybindings.json` | 1,048,576 B, 64 levels | `MAX_SETTINGS_BYTES`, `MAX_JSON_DEPTH` (Plan 8) |
| A Windows test-run | Plan 8's time, output and grace limits | `MAX_RUN_SECS`, `MAX_RUN_OUTPUT_BYTES`, `RUN_KILL_GRACE` (host) |
| Notices for outside changes | one per session per poll | — |

**Named lists.** In `limits.rs`: `SECRET_ONLY_FILES` (the "Never listed" names of the Research
table, compared without regard to case); `MOVABLE_KEYS` (`ANTHROPIC_API_KEY`,
`ANTHROPIC_AUTH_TOKEN`). In `others.rs`: `AGENT_FILES` (Section 3). P8-T14's
`named_lists_hold_the_ruled_entries` checks each against the spec after P8-S2's rulings.

## Interfaces

The exact signatures live in the task files; P8-T14 adds every one of them as types, constants,
stubs and slots before the lanes start. Names here are binding. The sidecar protocol does not
change.

### IPC commands (Rust core)

| Command | Arguments | Answer | Task |
| --- | --- | --- | --- |
| `config_plugin_items` | `folder: string \| null` | `PluginItems` | P8-T19 |
| `config_deleted` | — | `DeletedFile[]` | P8-T16 |
| `config_restore_deleted` | `deletedId`, `backupId` | `Preview` | P8-T16 |
| `config_sample_sessions` | `hookId` | `SampleSession[]` | P8-T18 |
| `config_hook_session_sample` | `hookId`, `sessionKey` | `SessionSample` | P8-T18 |
| `config_move_key` | `itemId` (a settings item), `name`, `profileName` | `Preview` | P8-T21 |
| `config_other_agents` | `folder: string \| null` | `OtherAgents` | P8-T23 |
| `config_other_text` | `itemId` | `OtherText` | P8-T23 |

`config_overview` answers the new item kinds and fields (P8-T20); `config_hook_run` answers
`HookRun.shell` (P8-T17); every write command and `editor_save` refuse a ruled level (P8-T16).

### Shared types (TypeScript; Rust mirrors them with `serde(rename_all = "camelCase")`)

The fields added to Plan 8's types are optional in TypeScript (`?: … | null`), so Plan 8's UI
fixtures stay valid; the core always sends them, `null` when empty, and the UI reads a missing one
as `null` (Decision 42).

```ts
type ItemKind = "settings" | "instructions" | "memory" | "agent" | "command" | "skill"
  | "outputStyle" | "skillFile" | "keybindings";                     // two kinds added
type ConfigItem = { id: string; level: Level; kind: ItemKind; name: string; path: string;
  description: string | null; problem: string | null; readOnly: string | null;
  shadowedBy: Level | null;
  plugin?: string | null;       // the plugin's id for an item a plugin brings
  parent?: string | null;       // the skill's or importing file's item id
  importSpec?: string | null }; // the `@…` text of an import
type HookRow = { /* Plan 8's fields */ plugin?: string | null };
type PluginItems = { items: ConfigItem[]; hooks: HookRow[]; status: string | null };
type DeletedFile = { id: string; level: Level; kind: ItemKind; label: string; path: string;
  backups: Backup[] };
type SampleSession = { key: string; label: string };
type SessionSample = { sample: string; note: string | null };   // note: the pattern line
type OtherLevel = "system" | "user" | "project";
type OtherFile = { id: string; level: OtherLevel; label: string; path: string; exists: boolean;
  bytes: number | null; problem: string | null };
type OtherAgent = { id: string; installed: boolean; files: OtherFile[]; note: string | null };
  // note: "This agent does not document its configuration files", or null
type OtherAgents = { agents: OtherAgent[] };
type OtherText = { text: string; masked: number; cut: boolean };
type HookRun = { /* Plan 8's fields */ shell?: string };  // the program's short label
type ConfigSaved = /* Plan 8's other kinds */
  | { kind: "saved"; itemId: string; warning?: string | null };  // a key move's warning
```

### Rust (`peroun-config`, `peroun-cli`, the host)

```rust
// peroun-config
pub enum ItemKind { /* Plan 8's */ SkillFile, Keybindings }
pub enum Category { /* Plan 8's */ Keybindings }        // "keyboard settings"; applies Now (E9)
pub enum HookShell { Default, Bash, PowerShell }                                    // hooks
impl Hook { pub fn run_shell(&self) -> Result<HookShell, &'static str>;
    pub fn run_refusal(&self) -> Option<&'static str>; }       // = run_shell().err()
pub struct PluginRoot { pub id: String, pub level: Level, pub folder: PathBuf }    // plugins
pub struct PluginScan { pub items: Vec<Found>, pub hooks: Vec<Hook>, pub problems: Vec<String>,
    pub truncated: usize }
pub fn scan_plugin(root: &PluginRoot) -> PluginScan;                               // plugins
pub struct SkillFile { pub name: String, pub path: PathBuf, pub outside: bool }    // scan
pub fn skill_files(skill_dir: &Path, root: &Path) -> (Vec<SkillFile>, usize);      // scan
pub fn walk_paths(roots: &Roots, shared: bool, limit: usize) // scan; shared: managed and user too;
    -> Vec<(PathBuf, Level, ItemKind, std::fs::Metadata)>; // stops after `limit` files
pub struct Import { pub spec: String, pub path: PathBuf, pub from: PathBuf, pub depth: usize,
    pub found: bool, pub repeat: bool, pub skipped: bool }                         // imports
pub enum ImportRead { Text(String), Missing, Skipped }                             // imports
pub fn import_specs(text: &str) -> Vec<String>;            // imports: outside code spans and blocks
pub fn follow(file: &Path, home: &Path, read: &dyn Fn(&Path) -> ImportRead) -> Vec<Import>;
pub enum OtherLevel { System, User, Project }                                      // others
pub enum Notation { Json, Jsonc, Toml, Markdown }                                  // others
pub struct OtherFound { pub agent: &'static str, pub level: OtherLevel, pub label: String,
    pub path: PathBuf, pub notation: Notation, pub exists: bool, pub bytes: Option<u64> }
pub enum Base { Home(&'static str), Var { name: &'static str, home: &'static str },
    Project(&'static str), System(&'static str),
    VarOrSystem { name: &'static str, system: &'static str } }                     // others
pub fn other_files(env: &peroun_paths::Env, system: &Path, project: Option<&Path>)
    -> Vec<OtherFound>;
pub fn system_root(env: &peroun_paths::Env) -> PathBuf;              // others, real from P8-T14
pub fn masked_lines(text: &str, notation: Notation) -> (String, usize);            // others
pub struct FileStamp { pub path: PathBuf, pub level: Level, pub kind: ItemKind, pub bytes: u64,
    pub modified_ms: u64 }                                                         // stamps
pub fn stamps(roots: &Roots, folders: &[PathBuf]) -> Vec<FileStamp>;               // stamps

// peroun-cli
pub struct Plugin { /* Plan 3's */ pub install_path: Option<String> }   // never serialised
pub fn is_invisible_format(c: char) -> bool;                            // text: tag characters added
```

The host's `app/src-tauri/src/config/` gains, from P8-T14: `diff.rs` (Plan 8's `line_diff` moved
out of `write.rs`, unchanged until lane A), `rulings.rs`, `deleted.rs`, `samples.rs`,
`plugin_items.rs`, `move_key.rs`, `watch.rs` and `others.rs`, each with its entry points as stubs.
Every host entry point a command, a test or another lane calls is a named `_with` function taking
its dependencies as arguments (Plan 8's Decision 37), declared by P8-T14 with its exact signature
and copied verbatim by each consuming task:

- `config::types`: `KeyStore` (`save_key`, `read_key`, `forget`) and `ProfileKeys` over one
  `ProfileStore`, a new field `keys: &'a dyn KeyStore` in `ConfigDeps` (P8-T14 adds it to every
  construction, tests included), a new field `rulings: Option<&'a Rulings>` in
  `config::overview::OverviewDeps` (likewise), `ConfigState`'s new `rulings`, `watch`, `other_ids`
  and `plugin_files`, the new
  shared types, constants and lines; `previews::Then::MoveKey`.
- Outside `config/`, from P8-T14 and frozen: `ProfileStore::read_secret` (`profiles.rs`),
  `Backups::replace` (`config/backups.rs`), `ExtState::plugin_list_now` (`extensions/`), and
  `editor_open_routed`'s `refused` argument with the rulings in `editor_open` and `editor_save`
  (`editor/save.rs`).
- `config::diff` (lane A): `line_diff`, `function_context`; `config::rulings` (lane A): `Rulings`,
  `record`, `ensure_with`, `refusal`; `config::deleted` (lane A): `deleted_with`,
  `restore_deleted_with`.
- `config::run` (lane B): `Shell { program, args, label }`, `hook_shell(env, kind)`;
  `config::samples` (lane B): `sample_sessions_with`, `session_sample_with`.
- `config::plugin_items` (lane C): `roots_of`, `plugin_items_with`, `PluginFiles`,
  `read_only_line`; `config::overview`,
  `config::write` and `config::files` (lane C) for the new kinds, imports and skill files.
- `config::move_key` (lane D): `move_key_with`, `before_write`, `after_write_failed`,
  `after_write`; `config::watch` (lane D): `Watch`
  (`new`, `wrote`, `poll_with`), `start`.
- `config::others` (lane E): `OtherIds`, `other_agents_with`, `other_text_with`.
- Wired by P8-T14 and frozen: the commands in `config/mod.rs`, each body with its closures (the
  plugin listing, the session history, Plan 6's finder) as P8-T14 gives them; `ensure_rulings`
  before every write command; `save_with`'s calls of `move_key::before_write` (after the hash
  check, `gate` and `fits`, with the checked bytes), `after_write_failed` (any failure after it)
  and `after_write` for a `Then::MoveKey` preview; every write path's call of `rulings::refusal`;
  `overview_with`'s call of `rulings::record` when `OverviewDeps.rulings` is set; the id
  namespaces (`cfg-` never for a plugin file or an unrouted import, `plg-`, `imp-`, `oth-` resolved
  by no write path);
  every write's call of
  `state.watch.wrote`; `confirm::run_text(command, shell)` and `Consent::confirm_run(command,
  shell)`; `watch::start` in the app's setup.

## Constraints

- Plan 8's Constraints hold, with these changes.
- Initial JS: the plan adds 0 B (P8-S2's M1: P8-T14's graph is −20 B on 0.11.0's 173,178 B). The
  cap is the first chunk of the release Plan 8b starts from (0.14.0, which the orchestrator
  measures by the gate's measure before P8-T14, as 0.14.0 was not out when P8-S2 ran) plus 128 B,
  under the gate (174,080 B).
  The new commands' wrappers live in `config/configApi.ts`, which only lazy views import.
- Lazy chunks, each declared in `app/ui/lazy-chunks.d/` (KiB gzip): `OtherAgentsTab` 4 (new);
  `ConfigView` 14, `ConfigForms` 10, `HookEditor` 6 and `ConfigDiff` 4 keep their budgets (0.11.0
  built them at 6.7, 6.3, 4.3 and 1.1 KB); the shared chunks `configApi`, `configShared` and
  `text` keep 2 KiB each (P8-S2's M1 on 0.11.0: 463 B, not emitted and 669 B; with the eight
  wrappers 622 B and `text` 671 B before lane F's lines; `OtherAgentsTab`'s placeholder 270 B).
  M1's stand-in for lane F's imports made no new shared chunk, so `OtherAgentsTab.json` is the only
  new budget file.
- No new dependency in any manifest: `peroun-config` and the host use what the lock holds
  (`peroun-winproc` for the job object on Windows, already the host's). `cargo deny`, the licence
  lists and the notices pass unchanged.
- The sidecar does not change; the CSP does not change; the app opens no connection.
- Tests never read the owner's home, config directory, keychain or another agent's files: Plan 8's
  guard (`config_tests_use_their_own_env`) covers the new test files, extended to `CODEX_HOME`,
  `COPILOT_HOME`, `VIBE_HOME`, `OPENCODE_CONFIG`, `GEMINI_CLI_HOME`,
  `GEMINI_CLI_SYSTEM_SETTINGS_PATH`, `GEMINI_CLI_SYSTEM_DEFAULTS_PATH`, `QWEN_HOME`,
  `QWEN_CODE_SYSTEM_SETTINGS_PATH`, `QWEN_CODE_SYSTEM_DEFAULTS_PATH` and `KIMI_CODE_HOME`, and
  `xtask::check::test_home_env` sets each of them into the test home. Keychain tests use Plan 2's
  in-memory `SecretStore`.
- Windows-only tests (`#[cfg(windows)]`) run on the hosted Windows runner, and `cargo xtask
  windows-check` builds them on the Mac; timing assertions allow five times the measured time and
  none is under 2 s except limits under test with injected clocks.
- Blind-test TDD with the exact interfaces of each task file; task ids never in code.
- No lane edits a crate root or a shared file: `peroun-config`'s `lib.rs` declares every new module,
  the host's `config/mod.rs` registers every new command, and `app/src-tauri/src/lib.rs` lists them,
  all from P8-T14.

## Tests

Each task file lists its tests by name. In outline:

- **Shared rules:** a tag character stripped, refused and shown as a code by every caller; the
  confirmation's output unchanged; one run rule for the overview and the run, each `shell` value;
  hunk headers equal to git's for the fixture pairs; a ruled level refused on every write path,
  cleared by the next overview, asked once before any overview; deleted files listed and restored
  through the write rule.
- **Test-runs:** the Windows shell found in E1's order with each step missing, `pwsh`'s
  arguments, the job ending a grandchild, the cleaned environment with Windows names in any case,
  the time limit (hosted Windows runner); Unix shells for `bash` and `powershell` as E1 rules;
  session samples per event from synthetic histories, the matcher rule, the size cap, the scratch
  paths kept, sessions listed by reach.
- **Plugins, skill files, imports, keyboard:** loaded plugins chosen by scope, `enabled` and folder;
  the manifest's paths and the defaults; a path out of the plugin folder refused; plugin hooks
  listed masked and never runnable; plugin and unrouted import ids refused by every write path;
  caps at N and N + 1; skill files listed, routed, saved with a backup and no dialog; imports
  followed, code spans and blocks skipped, depth and count caps, cycles, missing and outside files,
  a link leading out; `keybindings.json` listed, checked and backed up.
- **Key moves:** the value never in a preview, an answer, a log or a `Debug`; the keychain written
  and read back before the file, after the checks and their question; a keychain failure writes
  nothing and leaves no profile; a failure after the keychain step keeps both; the profile's kind
  and URL rule.
- **Outside changes:** baselines without a notice; a change announced once after settling; Peroun's
  own writes never announced; apply-now categories and memory dropped; reach by folder; the poll
  stopping without sessions; stamps covering what the scan lists.
- **Other agents:** each agent's files from a synthetic home and project, overrides by variable,
  never-listed names, masks for JSON, TOML and `NAME=value` lines, the byte cap, non-text files,
  no write path accepting their ids.
- **UI:** the new rows, expanders and groups against mocked commands; the Other agents tab and its
  text pane, lazy; the sample source choice; the key move form; read-only reasons; text inert.
- **End to end and visual (P8-T26):** the cross-lane tests and the browser demo scenes listed there.

## Decisions

Made by the coordinator on 2026-12-27 under the owner's delegation; each is decision — why — cost
if wrong. P8-S2 confirms the facts they rest on.

1. **Every item of the Plan 8b list is in scope, three cut to their smallest useful form (key
   moves, outside notices, session samples) and two parts moved out with their reasons (Not in
   this plan).** — The owner asked to finish everything planned. — An item cut too far comes back
   as a row of P8-T27.
2. **Plugin items come from the agent's own `plugin list --json` and the documented plugin
   layout.** — Plan 3 already runs it, its rows carry `installPath`, and the layout is documented;
   the cache index is not. — If the layout or the field changes, plugin rows go missing with a
   status line; nothing is written.
3. **A plugin folder is read only inside `<config>/plugins/`.** — The listing is the agent's
   output, and a path elsewhere could name any folder. — A plugin installed elsewhere by a later
   release is counted as not read until the rule widens.
4. **Plugin items and hooks are read-only and never test-run.** — Plan 3's manager owns plugins, and
   their hooks run from the plugin's folder with variables the agent sets. — An owner who wants to
   try one copies it into a level.
5. **Plugin items are asked apart from the overview, on open, folder change and Refresh, never on
   the stamp poll.** — The listing starts the agent's command-line tool (about 0.1 s, Plan 3's
   C1). — Plugin rows can be up to a Refresh late after a change in the Plugins view.
6. **A skill's other files route as `skillFile` and save through the write rule without a native
   dialog.** — They are files of a config root, so backups and the writer lock apply; editing a
   script the agent runs is the owner's act, as Plan 8 ruled for a hook's script. — A malicious
   edit by another program is not caught here; it never was.
7. **Imports are followed by the agent's rule as P8-S2 measured it, up to 4 hops and 100 per
   file.** — The owner sees what the agent loads. — If the agent's rule changes, the list is wrong
   in that case until an amendment.
8. **An import outside the agent's folders is listed but not opened from the view.** — A `Config`
   grant of any file on disk would let an instruction file decide what Peroun opens. — The owner
   opens it from the file tree. Decision 35 adds that one outside the known folder too is not
   read, and Decision 41 that its id is one no write path resolves.
9. **`keybindings.json` is a config path with a parse check and a backup; no binding is a code
   key, and a change applies now.** — It is the agent's file in its config directory; P8-S2's E9
   found its only running action, `command:<name>`, runs a slash command as if typed, and a
   running session takes a change at once. — A binding written by another program can make a key
   run a command the owner did not choose, under the same permission rules as typing it.
10. **Other agents' files are shown as masked text, read-only, in the view.** — No parser per
    format, no secret in the webview. — The owner cannot edit or search them from Peroun yet.
11. **Other agents' files are an allowlist from their makers' documentation; sign-in files are never
    listed.** — A guessed path could read a token store. — An agent's undocumented file is missing
    from the tab.
12. **Agents appear by their program in code style.** — The owner's rule against brand names in the
    app. — A program name the owner does not recognise; Plan 6's table shows the same names.
13. **The tag characters join `is_invisible_format`.** — One list, as the final review asked; they
    hide text everywhere a list is used. — A legitimate tag sequence (an emoji flag's tags) is
    stripped from command-line output, which the agent never prints.
14. **One run rule in the crate, `Hook::run_shell`, used by the overview and the run.** — Two rules
    drifted in 0.11.0. — None; the host's copy goes.
15. **On Unix, `shell: "bash"` runs through `/bin/sh -c` and `shell: "powershell"` through `pwsh`,
    else `powershell`, from `PATH`, as the agent runs them (P8-S2 E1).** — A test-run must behave
    as a session does, and the agent itself runs a `bash` hook through `/bin/sh` (`dash` on
    Debian). — A hook written for bash fails its test-run on such a system as it fails in a
    session; a machine without PowerShell answers `TEXT_NO_SHELL`.
16. **On Windows the core repeats the agent's search for `git`'s `bash.exe` and its `pwsh`
    fallback.** — The run stays in the core with its job object, environment and limits. — If the
    agent changes its order, a test-run may use another shell than a session until an amendment.
17. **A Windows test-run ends its tree with a job object, and `taskkill /T /F` after.** — A job ends
    every process the shell started; the kill catches a process started before the assignment. — A
    process that leaves the job by breaking away may outlive the run, as one that leaves the group
    can on Unix.
18. **The confirmation names the shell by its full path and the result by its short label
    (`Consent::confirm_run` gains the shell).** — A `pwsh` run reads a command line differently
    from `bash`, and `CLAUDE_CODE_GIT_BASH_PATH` can name any absolute file, so the dialog shows
    which one. — One more line in the dialog's cap, a long path can wrap, and five test fakes take
    the new argument in P8-T14.
19. **A session sample takes the event's fields from the session's history and keeps `cwd` and
    `transcript_path` in the scratch folder.** — Plan 8's promise (an empty scratch folder, no real
    transcript) holds, and the history already reached the webview. — A hook that reads `cwd` from
    its input sees the scratch folder; the owner can edit the sample.
20. **Samples cover tool, prompt and stop events only.** — Their fields are in Peroun's history; the
    others' are not. — Other events keep the recorded sample.
21. **Hunk headers follow git's default function-context rule, cut to 80 bytes.** — The review
    asked for parity with git; the default rule needs no attributes. — A header that differs from
    git's in a case the fixtures miss shows a different context line, never a different change.
22. **A read-only ruling is the overview's, keyed by file and level, kept for the run and asked
    once before any overview.** — Every path then refuses what the view shows read-only, without a
    sidecar call per save; the overview records it through a new `OverviewDeps.rulings`, so the
    stamp check never does; the level in the key keeps the user file writable when the home folder
    is the known folder, and any overview clears a user-level ruling. — A
    ruling can be up to one overview old; a failed call leaves the level writable as in 0.11.0;
    eight `OverviewDeps` constructions change in P8-T14.
23. **Only `ANTHROPIC_API_KEY` and `ANTHROPIC_AUTH_TOKEN` move, into a new profile.** — A profile
    holds one key through the key helper; other variables cannot reach the agent from the keychain
    (Not in this plan). — An owner with other secrets keeps Plan 8's warning.
24. **The keychain is written and read back before the settings file changes, and a keychain
    failure removes the new profile again.** — No path loses the only copy, and none leaves a
    profile without its key, which would fail at the next session start. — A failed file write
    leaves the value in two places, said in the answer; a removal that fails too leaves the
    profile listed, said in the answer (`TEXT_KEY_PROFILE_LEFT`).
25. **The moved key's profile is of kind API key, or Gateway when the same file's base URL passes
    the profile rule.** — It keeps the endpoint the file used. — A gateway with an unusual URL gets
    an API-key profile, which the owner changes in Settings.
26. **`ConfigDeps` gains one field, `keys`, a `KeyStore` (`save_key`, `read_key`, `forget`) the
    host implements over one `ProfileStore`, which gains `read_secret`.** — The key move needs the
    keychain inside `save_with`, the read-back must ask the same handle the save wrote through, and
    a failed step must take the profile back out (`ProfileStore::delete`); tests pass one store over
    an in-memory `SecretStore`. — Seven constructions change in P8-T14, tests included, and
    `profiles.rs` gains one method.
27. **Outside changes are found by a stamp poll every 5 s while a default-agent session is open,
    after two equal polls.** — No watcher noise from transcripts, one code path per system. — A
    change is told 5 to 15 s after it settles.
28. **Outside notices only for categories that need a restart or a new session, never for memory.**
    — The rest already applies, and the agent writes memory and allow rules itself. — A change to
    permissions made by another program gets no line (it works at once).
29. **Peroun's own writes set the watch's baseline, so they are never announced twice.** — Plan 8's
    notice already told the sessions. — None.
30. **Deleted files are listed from the backups folder by their `path` records, when they still
    route to a writable root.** — Plan 8 left them reachable only while the app ran. — A backup of a
    file under a folder no longer known stays in the data folder, unlisted.
31. **"Other agents" is a fourth tab, a lazy chunk of 4 KiB.** — Its rows are not levels of the
    default agent. — One more tab in the view.
32. **The plan's initial JavaScript share is 0 B; the cap is the starting release plus 128 B.** —
    All new UI is in lazy chunks, and the follow-ups before it share the last 889 B under the gate.
    — A bundler change that moves bytes into the first chunk stops the gate, as it should.
33. **Release 0.15.0, after Plans 4b, 5b and 6b release 0.12.0 to 0.14.0.** — The order the
    follow-ups were given. — If one of them slips, Plan 8b takes the next free minor and its notes
    say so.
34. **Session samples are not masked.** — The history already reached the webview in the chat,
    and a hook given `•••` in place of a token would not run as it does in a session; the sample
    goes only to the panel and, after the native confirmation, to the hook's standard input, and is
    never logged. — A token in a tool input shows in the test-run panel as it showed in the chat;
    the owner edits it out before running if they wish.
35. **An import outside the agent's folders and the known folder is listed one hop deep, never
    read, followed or checked for existence; all import reads of one overview share a 16 MiB
    budget.** — The agent asks the owner before it loads such a file, and Peroun has no one to ask;
    without the rule a cloned project's instruction file could make Peroun read, and report, files
    under the home folder. — The view does not show what an outside import itself imports, or
    whether it exists; the owner opens it from the file tree. "Outside" is decided lexically
    before any file-system call, against each root as named and as canonical, and a link inside
    that leads out counts as outside; only Markdown imports are read, so a spec naming a
    credentials file or a transcript never makes Peroun read it.
36. **A moved key is taken out of the settings file's backups too.** — The move exists to take the
    key out of cleartext files, and Plan 8's backups would keep up to ten copies of it. — A backup
    rewritten in place no longer restores the key; one that cannot be rewritten keeps it, and the
    save says how many.
37. **P8-T14 edits Plan 5's `editor/save.rs` once, with Plan 5b, for the rulings and the read-only
    line, and freezes it.** — The editor's open and save are write paths Goal 9 names, and no lane
    may edit a shared file. — A conflict with Plan 5b's changes is resolved at P8-T14's
    rebase, keeping both.
38. **The commands' bodies, with their closures, are written by P8-T14 in `config/mod.rs`.** — Lanes
    must not edit the frozen file, and a stub command that never calls the real source would pass
    its lane's tests and fail in the app. — P8-T14 is larger; a closure found wrong at a lane's
    review is changed on `main` by the orchestrator.
39. **The stamp poll filters the scan's own walk (`walk_paths`), walks the managed and user levels
    once per poll, and watches at most 5,000 files.** — One walk means `stamps` and the scan never
    drift; walking the shared levels once and stopping each walk at what is left of the cap bound
    the poll at 64 folders near 44 ms (P8-S2's M3; without the stop, 1.9 s at the scan's caps). —
    `walk_paths` takes a `shared` flag and a `limit`; a file past the cap gets no outside notice,
    and the next overview still shows the change.
40. **`Plugin.install_path` is never serialised.** — Plan 3's Plugins view has no use for an
    absolute path in the webview. — None; the core reads it.
41. **Plugin files and unrouted imports get ids of their own (`plg-`, `imp-`), never Plan 8's
    `cfg-` ids.** — Plan 8's delete, restore, backups and hook paths resolve an id and then check
    only that the path lies inside the config directory, which a plugin's cache folder and an
    unrouted import do; an id those paths cannot resolve keeps them away without a new check in
    each. The `cfg-` ids Plan 8's overview issues for a link-out item's canonical target and for
    managed items, which no route names, stay, and `check_target` refuses their writes as in
    Plan 8. — `config_open` learns one more prefix, and a path that
    ever needs a write for such a file would have to route it first.
42. **The fields added to Plan 8's shared types are sent always (`null` when empty) and optional in
    TypeScript.** — Plan 8's UI fixtures build these types without the new fields and stay valid
    unedited; the one Rust test that lists the key sets (`config_types.rs`) is updated by P8-T14. —
    A UI reader that forgets the `?? null` sees `undefined`, which renders as nothing.
43. **A key move's save runs the hash check, the checks and their question before the keychain,
    and sends every failure after the keychain step through one answer.** — A cancelled question or
    an invalid text must not leave a profile behind, and a retry must not make a second one; a
    backup failure or a conflict found at the write is the same case for the owner as a failed
    write. — The order lives in frozen `save_with`; a change to Plan 8's save order is P8-T14's to
    make.
44. **Other agents' system files lie below a system root passed in, from the agent host's
    environment on Windows and fixed per system elsewhere.** — Tests then never ask about the
    machine's real system folders. — `other_files` and `other_agents_with` take one more argument.
45. **The plugin listing for the view takes no scheduler slot.** — Plan 3's scheduler never holds a
    read back while a write runs, so its own listing has the same exposure; the listing is a read of
    the tool's output. — A listing during an install may show a half-installed plugin or an error
    line until the next Refresh.
46. **A session sample's label is the folder's name and the session key's first 8 characters, with
    no start time.** — The list reads no history and `LiveSession` holds no start time; a local
    time would need a time-zone source. — Two sessions in one folder are told apart by their keys
    only.
47. **The outside-change poll compares settings files with every `SERVER_KEYS` key left out,
    rather than Plan 3's commands calling `watch.wrote`.** — Plan 3's plugin, marketplace and
    server commands write only those keys, its views show the result and its plugin reload brings
    open sessions up to date; leaving the keys out needs no edit to Plan 3's frozen job code and has
    no race between a job's end and a poll. — A hand edit of only those keys in another program
    gets no outside notice; Plan 3's views show it at their next open.
48. **`keybindings.json` reaches the stamps only through lane C's walker change; lane D's tests do
    not name it, and P8-T26 checks the two together.** — Lane D then needs no code from lane C, and
    P8-T14 changes no walk the overview lists items from, so no unrouted `keybindings.json` row gets
    a writable `cfg-` id before P8-T20 routes it. — An outside edit of the keyboard settings is
    announced only once both lanes have merged.
49. **A same-file ruling refuses `Project` targets under the folder that recorded it, and leaves
    `Local` writable.** — It is the line Plan 8's `level_read_only` draws: every `Project` item,
    the project's `CLAUDE.md` included, shows read-only and `Local` shows writable, so no path
    refuses what the view offers or saves what it shows read-only. — A `Local` file that the agent
    in fact reads beside the user's own settings can still be written; a later plan that marks
    `Local` read-only in the view must widen this refusal with it.
50. **An overview whose provenance fails clears a user ruling.** — That overview shows the user
    level writable (Plan 8's fallback when there are no tiers), and the ruling follows the latest
    overview so the paths never refuse what the view offers; keeping the old entry would need a
    second rule for "no answer". — After one failed call the user level is writable until the next
    overview that answers, as in 0.11.0, so a write can land in a file the agent does not read.

## Open items

None. Every Critical, Important and Minor finding of the three design reviews is fixed in this
spec, the plan or the task files; no Minor is left. The choices those reviews offered are settled
with the recommended option (Decisions 22, 35, 41, 47, 48, 49 and 50), and P8-S2's rulings may
still amend them (below).

## Amendments from P8-S2

From `docs/spikes/s11-config-follow-up-probe.md` (P8-S2, 2026-12-28); each is decision — why —
cost if wrong, with the passages, plan lines and task files it changes.

1. **The plan's first-chunk share is 0 B and its cap is measured on 0.14.0 before P8-T14 (M1).** —
   On 0.11.0 P8-T14's graph with lane F's stand-in is −20 B (173,158 of 173,178 B), no new shared
   chunk appears, and 0.14.0 was not released when the probe ran. — If 0.14.0 moved bytes into
   the first chunk the cap rises with it; a lane that adds initial bytes still fails the gate.
   Changes: Constraints (sizes); P8-T14 (the cap's number from the orchestrator's measure).
2. **The poll's walk stops at `MAX_WATCHED_FILES`: `walk_paths(roots, shared, limit)` (M3).** —
   Plan 8's walker over 64 folders at the scan's caps takes 1.9 s on macOS; with the walk stopped
   at 5,000 files a poll is at most about 44 ms, under the 50 ms the ruling allows, so
   `OUTSIDE_POLL_MS` and `MAX_WATCHED_FILES` stand. — Files past the cap get no outside notice (as
   Decision 39 already accepts); the next overview shows them. Changes: Section 10, Limits
   ("Files watched"), Interfaces (`walk_paths`), Decision 39; the plan's cross-lane facts; P8-T14
   (`walk_paths`, `walk_paths_is_the_stamps_walk`), P8-T22 (`stamps`, a test of the stop).
3. **On macOS and Linux `Bash` runs through `/bin/sh -c` and `PowerShell` through `pwsh`, else
   `powershell`, from `PATH`, with the agent's arguments; nothing is refused (E1).** — The agent
   runs a `bash` hook through `/bin/sh` whatever `PATH`, `SHELL` or `CLAUDE_CODE_SHELL` say, and
   runs PowerShell with `-NoProfile -NonInteractive -ExecutionPolicy Bypass -Command` and its exit-2
   suffix; a test-run must match a session. — A hook that needs bash fails its test-run under
   `dash`, as it fails in a session; `TEXT_SHELL_REFUSED` stays only as P8-T14's stub answer.
   Changes: Research (Shells), Section 5, Decision 15; P8-T17.
4. **On Windows the core searches `CLAUDE_CODE_GIT_BASH_PATH`, `git.exe` on `PATH`, then
   `Git\bin\bash.exe` under `ProgramFiles` and `ProgramFiles(x86)`, and for PowerShell `pwsh.exe`
   on `PATH`, then the two `PowerShell\7` folders, then Windows PowerShell 5.1 (E1, from the
   library's strings).** — Those are the folders and candidates the bundled library names; the
   order between them is compiled, so the runner test confirms it. — If the runner finds another
   order, a test-run may use another shell than a session until the amendment the orchestrator
   makes before P8-T17's tests. Changes: Research (Shells), Section 5; P8-T17 (no `LOCALAPPDATA`
   folder).
5. **Plugin items are named `<plugin>:<name>` for agents, commands and skills alike; a row loads
   when the listing run with the folder as `cwd` says `enabled: true`; manifest paths replace the
   default folders and manifest hooks add to `hooks/hooks.json` (E3).** — That is what a session
   was offered and ran; the listing already resolves the folder. — If a later agent changes the
   naming, rows show names the agent does not offer until an amendment. Changes: Research
   (Plugins), Section 1; P8-T19.
6. **`MAX_IMPORT_DEPTH` is 4; an `@` counts at a line's start or after whitespace, a backslash keeps
   a space; Peroun still reads Markdown imports only (E4).** — The agent loads four hops below the
   importing file and any text file; Decision 35's reason for reading Markdown only stands. — An
   imported `.txt` or `.json` the agent loads shows unread in the view. Changes: Research (Imports),
   Section 2, Limits, Decision 7; P8-T14 (the constant), P8-T20.
7. **A session sample takes `model`, `effort`, `context_window`, `permission_mode` and the agent's
   session id from history, `tool_response` for `Bash` in the agent's object shape, and
   `SubagentStop` from the completed subagent task (E6).** — The history holds them field for
   field (`fixtures/config/history/`); only `prompt_id`, `duration_ms`, `is_interrupt` and
   `permission_suggestions` are missing. — Another tool's `tool_response` is its text, not the
   agent's object; the owner edits the sample. Changes: Research (A session's last input),
   Section 6; P8-T18.
8. **`SERVER_KEYS` stays the poll's only filter (E7).** — Plan 3's commands write only
   `enabledPlugins` and `extraKnownMarketplaces`; the session's own `outputStyle` write applies
   now and is never announced. — None found. Changes: Research (Files the agent writes itself).
9. **`AGENT_FILES` and `SECRET_ONLY_FILES` as the Other agents table now reads; the guard and the
   test home add `GEMINI_CLI_HOME`, `GEMINI_CLI_SYSTEM_DEFAULTS_PATH`, `QWEN_HOME`,
   `QWEN_CODE_SYSTEM_SETTINGS_PATH`, `QWEN_CODE_SYSTEM_DEFAULTS_PATH` and `KIMI_CODE_HOME` (E8).**
   — The makers' pages and the packages' sources name these files and variables; `copilot`'s
   `config.json` holds sign-in data and `kimi` is `~/.kimi-code`; a system folder named differently
   on macOS is one row per system under `#[cfg]`, as P8-T23 already says. — A file a maker adds
   later is missing from the tab; a renamed sign-in file could be listed until the list grows.
   Changes: Research (Other agents' files), Constraints; the plan's Global Constraints; P8-T14
   (guard, test home, `SECRET_ONLY_FILES`), P8-T23.
10. **Keyboard settings apply now and no binding is a code key (E9).** — A running session took a
    change within 4 s, and `command:<name>` runs a slash command as if typed. — A binding written
    by another program can make a key run a command the owner did not choose. Changes: Research
    (Keyboard settings), Section 2, Interfaces, Decision 9; P8-T14 (`Category::Keybindings`
    `Now`), P8-T20, P8-T22.
11. **The rows that need a real app go to P2-T16, with a real `pwsh` on macOS or Linux (E10, E0).**
    — The probe runs headless, and the session's permission check refused the portable `pwsh`. —
    None. Changes: P2-T16.

M2 (80.8 KiB, no crate), E2 (the hunk-header rule and 80 bytes, with git's headers in
`fixtures/config/diff/`) and E5 (the job object; the runner test reports) change nothing.

## Amendments from the final review

From Plan 8b's final review (P8-T26, 2026-12-28); each is decision — why — cost if wrong, with
the passages and task files it changes.

1. **A same-file ruling covers the recording folder's own files and its `.claude` folder, followed
   through a link; a user ruling covers the config folder as named.** — Projects below the
   recorded folder have their own settings files, so they stay writable; a `.claude` folder that
   links to the config folder holds the user's own files, so its `Project` writes are refused as
   the view shows them; a link inside the config folder that leads elsewhere does not carry the
   ruling with it. — A project-level file reached some other way through a link is not refused,
   though the view shows the level read-only. Changes: Section 8 ("Every path"), Decision 49;
   P8-T16 (Refusal).
2. **A held preview's save is ruled at the level the owner aimed at as well as the routed
   file's, and a refused preview names the aimed level; new files, deletes, restores, deleted-file
   restores and the off-record switch answer a ruled line as an error, not a problem.** — A
   `Project` target whose file routes to the user level must stay refused when the ruling is
   recorded between preview and save; the error form is what those paths' tests read and what
   the view already shows as the action's line. — The two forms show the same line in different
   places. Changes: Section 8 ("Every path").
3. **A skill file whose link reaches another kind of file inside the level carries that file's
   kind and level; an import row's `path` is masked as its name is; a repeated import gets its own
   `imp-<n>` id.** — A write through the skill file's id must be reviewed as a write to the file it
   reaches; the row's title must not show what the name hides; the cycle row must show under the
   row it repeats, and sibling ids must stay unique. — A repeated row no longer opens; the row it
   repeats does. Changes: P8-T20 (Rows).
4. **Another agent's file is read only when the listing found it in place, its canonical name is
   not a sign-in file, and its canonical path stays in its base's canonical folder with no sign-in
   name below it, before and after the read.** — A file missing when listed was never checked
   against its base, a listed name may link to a sign-in file, and a link swapped in between the
   listing's check and the path it keeps could lead out of the base. — A file that appears after
   the listing reads after the next listing. Changes: P8-T23 (the text read, `oth-` ids).
5. **`masked_lines` runs the word rule on a quoted string's text, not on the whole line, wherever
   a line holds a quote outside Markdown.** — The shared word rule masks a closing quote with the
   token before it; masking inside the quotes keeps the line's syntax. — On such a line a token
   outside every quote, other than in a comment, is masked only by the name rules. Changes:
   P8-T23 (`masked_lines`, `masks_follow_the_word_rule`).

## What is left

For a later plan (`docs/tasks/P8-T27-agent-configuration-later.md`, planned), from what the owner
asks for after using 0.15.0:

- The two parts moved out (Not in this plan), when their conditions hold.
- Other agents' files edited, searched and merged into effective values with their precedence,
  where their makers document the merge.
- A plugin's hooks test-run with the plugin's folder and variables.
- Session samples for the events Peroun's history does not hold.
- Notices for changes that apply at once, if the owner wants them.
