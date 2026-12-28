# Spike S11: agent configuration follow-up probe (P8-S2)

- Date: 2026-12-28. Machine: macOS 26.7.3 (25G342), arm64. Rust 1.100.1; Node.js 26.7.0; npm
  11.19.0; git 2.54.0 (Apple Git-157); Vite 8.4.5 with Rolldown 1.5.1. The agent: the installed
  `claude` 2.1.358; its library in `sidecar/package.json`: `@anthropic-ai/claude-agent-sdk`
  0.3.353. Linux: the `peroun-linux` container (Debian 12.15, aarch64, Node.js 24.24.0, git
  2.39.5, `/bin/sh` is `dash`), run with `--network none`, the agent 2.1.353 from the library's
  own Linux package (`@anthropic-ai/claude-agent-sdk-linux-arm64` 0.3.353, fetched with
  `npm pack`, its integrity equal to `package-lock.json`'s).
- The tree measured is 0.11.0 with the Plan 8b design (`lane/p8b-s2`): its interface sources
  equal `v0.11.0`. 0.12.0 to 0.14.0 (Plans 4b, 5b, 6b) are not released, so M1 is measured here
  and measured again on 0.14.0 by the orchestrator before P8-T14 (ruling 1).
- Owner rule, binding during the probe: no app window, no visible browser, no `open -a`; no app
  binary ran (M2 read file sizes only). The interactive interface of E9 ran under a
  pseudo-terminal the driver opened, never in a terminal window.
- Scratch (ignored by git): `spike/p8b/` holds the scratch worktree `spike/p8b/scratch` (branch
  `scratch/p8b-s2`: P8-T14's planned graph and Rust skeleton on 0.11.0), the size script
  `measure.mjs`, the fake model service `fake-model.mjs` (Plan 8's, with one added directive,
  `%%tool|<name>|<json>`), the driver `run-case.sh`, the sandbox profile `probe.sb.in`, the file
  snapshot scripts `snap.mjs` and `snapdiff.mjs`, one folder per check (`e1/` to `e9/`, `m2/`,
  `m3/`) and `linux/` (the container's copies, `run-case-linux.sh`). Every case ran in
  `/tmp/peroun-p8b/<case>` (the container's own `/tmp` for its rows), deleted after.

## Rulings

Each ruling names the documents it changes; the spec lists them under "Amendments from P8-S2" as
decision — why — cost if wrong.

1. **M1: the plan adds 0 B; the cap is restated on 0.14.0.** On 0.11.0 the first chunk is
   173,178 B by the gate's measure (902 B under the gate); P8-T14's planned graph, with lane F's
   stand-in, is 173,158 B (−20 B, chunk names only). `OtherAgentsTab` is 270 B (budget 4 KiB),
   `configApi` 622 B and `text` 671 B (2 KiB each); `configShared` is not emitted and the stand-in
   makes no new shared chunk, so `OtherAgentsTab.json` is the only new budget file. The cap stays
   "0.14.0's first chunk plus 128 B" (173,306 B if measured on 0.11.0); the orchestrator measures
   0.14.0's first chunk before P8-T14 and writes the number into the verification record.
   Changes the spec's Constraints (the measured sizes) and P8-T14 (the cap's number comes from
   that measure).
2. **M2: P8-T14's skeleton costs 80.8 KiB of binary and no crate.** Changes nothing.
3. **M3: the poll's walk stops at `MAX_WATCHED_FILES`; the constants stand.** Plan 8's walker at
   the scan's caps costs 1.94 s for one poll of 64 folders on macOS (0.70 s in the container),
   far over 50 ms; 64 folders that share 5,120 files cost 44.0 ms (10.7 ms), and one level of
   5,000 files 9.8 to 11.3 ms. So `walk_paths` gains a `limit: usize` argument and stops once it
   has answered that many files; `stamps` passes what is left of `MAX_WATCHED_FILES` to each walk
   and stops walking folders once it is spent, which bounds a poll near 44 ms. `OUTSIDE_POLL_MS`
   (5,000) and `MAX_WATCHED_FILES` (5,000) stand. Changes the spec's Section 10, Limits,
   Interfaces and Decision 39, the plan's cross-lane facts, P8-T14 (`walk_paths`, its test) and
   P8-T22 (`stamps`, a test of the stop).
4. **E1: on macOS and Linux `shell: "bash"` runs through `/bin/sh -c` as the default does, and
   `shell: "powershell"` through `pwsh`, else `powershell`, found on `PATH`.** The agent runs a
   `bash` hook with `$0` `/bin/sh` (bash 3.2 in its `sh` mode on macOS, `dash` on Linux) whatever
   `bash` stands first on `PATH`, `SHELL` or `CLAUDE_CODE_SHELL` say. For `powershell` it takes
   `pwsh` from `PATH`, else `powershell` from `PATH`, with the arguments `-NoProfile -NonInteractive
   -ExecutionPolicy Bypass -Command` and the command followed by a line end and `; if (-not $?) { if
   ($LASTEXITCODE -eq 2) { exit 2 } }`; with neither it fails the hook (a non-blocking error: "no
   PowerShell executable (pwsh or powershell) was found on PATH") and the session goes on. So
   `hook_shell` answers `/bin/sh -c` for `Default` and `Bash` and that program and those arguments
   for `PowerShell`, and `TEXT_NO_SHELL` at the run when neither is found; no `shell` the rule lets
   through is refused on Unix, so `TEXT_SHELL_REFUSED` stays for P8-T14's stub only and P8-T17
   deletes its use. On Windows the library's own strings give the default install folders
   (`C:\Program Files\Git\bin\bash.exe`, `C:\Program Files (x86)\Git\bin\bash.exe`), the rule that
   `CLAUDE_CODE_GIT_BASH_PATH` must name a fixed absolute path to a bash or sh program (else
   "falling back to auto-detection"), the `bash.exe` path pattern
   `^(.+?)([\\/]usr)?[\\/]bin[\\/]bash\.exe$`, and the PowerShell candidates `C:\Program
   Files\PowerShell\7\pwsh.exe`, `C:\Program Files\PowerShell\7-preview\pwsh.exe`,
   `C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe`; the order between them is in
   compiled code, so P8-T17 follows the spec's order (the variable, `git.exe` on `PATH`, the two
   install folders; `pwsh.exe` on `PATH`, then the three candidates) with the Unix arguments, and
   the hosted runner test (below) confirms it before P8-T17's tests are written; a different answer
   is an amendment the orchestrator makes first. Changes the spec's Shells table, Section 5 and
   Decision 15, and P8-T17.
5. **E2: the hunk-header rule and `MAX_FUNC_CONTEXT_BYTES` (80) stand.** git 2.54.0 and 2.39.5 give
   the same headers for all 17 pairs: the nearest line before the hunk's first line, in the old
   text, starting with an ASCII letter, `_` or `$`; a Markdown heading (`#`), a digit, a space, a
   tab or a non-ASCII letter never; trailing spaces, tabs and the CR of a CRLF line dropped; at
   most 80 bytes, a UTF-8 character that would be cut dropped whole (79 bytes in
   `long-context-utf8`); no space after the second `@@` when there is none. Changes nothing; the
   pairs and git's output are in `fixtures/config/diff/`.
6. **E3: every item a plugin brings is offered as `<plugin>:<name>`, and the listing's `enabled`
   already answers "loaded for this folder".** Agents, commands and skills all carry the prefix
   (`p-local:clash-agent`, `p-user:pu-skill`), a command in a subfolder joins its folders with `:`
   (`p-user:nested:pu-deep`); a level's item of the same name is offered beside it, so nothing
   shadows, and `/pu-cmd` without the prefix is "no command with that name". Run with the folder
   as `cwd`, `plugin list --json` reads `enabled: true` exactly for the rows a session in that
   folder loads (a project or local row of the folder, a user row turned on); run with an empty
   scratch folder as `cwd` the project and local rows read `false`. A manifest's `commands`,
   `agents` or `skills` replace the default folder (the row's `notes` say so); its `hooks`, a path
   or an inline event map (`{ "UserPromptSubmit": [...] }`, not wrapped in `hooks`), add to
   `hooks/hooks.json`, which runs as well; a wrapped inline object runs nothing. A manifest path
   that leaves the plugin folder fails the install ("Validation errors: commands: Invalid
   input"), so it never reaches the listing; a plugin with no manifest installs (version
   `unknown`). A plugin's `CLAUDE.md` is not read. The scratch folder stays empty through the
   listing, so `config_plugin_items` keeps it for "Everywhere". Changes the spec's Plugins table
   and Section 1, and P8-T19.
7. **E4: imports go four hops deep; `MAX_IMPORT_DEPTH` is 4.** From a project `CLAUDE.md` and from
   the user's, the chain stops after four files below the importing one. An `@path` counts anywhere
   in the text after a space (mid-line prose too), never in a code span or fenced block; a backslash
   before a space keeps it in the path (`@sub\ dir/x.md`), an unescaped space ends it; a missing
   file is skipped without a message; a cycle loads each file once. Any text file loads (`.txt`,
   `.json`, `.sh`, no extension), a binary one does not. A project file's import outside the
   project, `~/` included, is not loaded in a headless run (no prompt can be answered); a user-level
   file's import outside every folder is. `@` lines in `SKILL.md` are not followed; a skill's other
   files are read only when the model asks. Peroun keeps reading Markdown imports only (Decision
   35); other kinds are listed unread as the spec says. Changes the spec's Imports table, Section 2,
   Limits and Decision 7, P8-T14 (the constant) and P8-T20.
8. **E5: on the hosted runner.** The job object and `taskkill /T /F` design stands until the runner
   test reports; P8-T17's Windows tests keep their wide margins.
9. **E6: a session's history holds more of a hook's input than the spec said.** `model` is the
   newest `ready` event's, `effort` is `{ "level": <the newest models event's effort> }`,
   `context_window.context_window_size` the newest `contextUsage.windowTokens`, `permission_mode`
   the newest `ready` or `modeChanged`, `session_id` the `ready` event's `agentSessionId` (not
   Peroun's key); `tool_use_id` is the `toolUse` block's `id` (a `PermissionRequest` input has
   none); `tool_response` for `Bash` is `{ stdout: <the result's text>, stderr: "", interrupted:
   false, isImage: false, noOutputExpected: false }` and for other tools the result's text;
   `error` is the text of a result with `isError`; `SubagentStop` comes from the newest completed
   subagent task (`agent_id` its `taskId`, `agent_type` its `subagentType`,
   `last_assistant_message` its `summary`, `agent_transcript_path`
   `<scratch>/subagents/agent-<taskId>.jsonl`); `Stop`'s `last_assistant_message` is the newest
   `turnEnd.text`. Only `prompt_id`, `duration_ms`, `is_interrupt` and `permission_suggestions`
   come from the recorded sample. Changes the spec's Research table "A session's last input",
   Section 6 and P8-T18; `fixtures/config/history/` holds the four turns.
10. **E7: `SERVER_KEYS` stands as the poll's filter.** Plan 3's six commands change only
    `enabledPlugins` and `extraKnownMarketplaces` in settings files, besides the agent's own state
    (`<config>/.claude.json`, `<config>/plugins/**`); a failed install rewrites
    `<config>/settings.json` with the same bytes (only its stamp changes, which the value
    comparison drops). A headless session writes `permissions` into
    `<project>/.claude/settings.local.json` for "Always allow", memory files, and `outputStyle`
    into the same file for `/output-style` (a category that applies now, so no notice), plus
    state the watch never reads. Changes the spec's Research table "Files the agent writes
    itself".
11. **E8: `AGENT_FILES` and `SECRET_ONLY_FILES` as the tables below; no agent moves out.** `copilot`
    keeps its settings in `settings.json` and its sign-in data in `config.json` (never listed);
    `kimi` (the npm program since Plan 6's ruling) lives in `KIMI_CODE_HOME`, else
    `<home>/.kimi-code`; `gemini` and `qwen` take `GEMINI_CLI_HOME` and `QWEN_HOME`. System files
    lie below folders whose names differ per system (`GeminiCli` on macOS, `gemini-cli`
    elsewhere), so `Base::System` and `Base::VarOrSystem` carry one name for macOS and one for the
    others. The tests' guard and test home add `GEMINI_CLI_HOME`, `GEMINI_CLI_SYSTEM_DEFAULTS_PATH`,
    `QWEN_HOME`, `QWEN_CODE_SYSTEM_SETTINGS_PATH`, `QWEN_CODE_SYSTEM_DEFAULTS_PATH` and
    `KIMI_CODE_HOME`. Changes the spec's Other agents table, Section 3, Constraints, Limits and
    Interfaces, the plan's Global Constraints, P8-T14 (`Base`, the guard, the test home) and
    P8-T23.
12. **E9: keyboard settings apply now, and no binding is a code key.** A running session took a
    changed `keybindings.json` within 4 s (the same key ran the newly bound command). The one
    action that runs something, `command:<name>`, runs the slash command `/<name>` as if typed, so
    it adds no code: no native confirmation. `Category::Keybindings` applies `Now`, so neither the
    write's notice nor the outside poll announces it. Changes the spec's Keyboard table, Section
    2, Decision 9, P8-T14, P8-T20 and P8-T22.
13. **E10: the real-app rows go to P2-T16.** Changes P2-T16.
14. **E0: the isolation holds; the portable `pwsh` was not run.** The session's permission check
    refused downloading and running the released `pwsh` archive, so E1's `powershell` rows used
    stand-in programs named `pwsh` and `powershell` on the case's `PATH` that record their
    arguments; a real `pwsh` on macOS or Linux is a P2-T16 row. Changes P2-T16.

## Measurements

### M1: chunks and room

Sizes are `zlib` gzip level 9 of the files on disk from the gate's own build (`npx vite build
app/ui --outDir …` at the repository root), "initial" what `index.html` references
(`measure.mjs`). The scratch branch adds P8-T14's planned graph: `configApi.ts` with the eight
wrappers; `OtherAgentsTabSlot` loading `OtherAgentsTab` (the placeholder, "Not available yet")
through `lazy` in `Suspense`; `ConfigView` with the fourth tab "Other agents"; and lane F's
stand-in: `OtherAgentsTab` importing `view/text.tsx` and the two other-agents wrappers,
`ConfigView` the other six wrappers and a line of `text.tsx` (the types add no bytes).

| Build | Initial JS | Initial CSS | Change |
| --- | --- | --- | --- |
| 0.11.0 (this branch, interface sources equal to `v0.11.0`) | 173,178 B | 9,578 B | 902 B under the gate (174,080 B) |
| P8-T14's graph with the stand-in | 173,158 B | 9,578 B | −20 B (0 B of code; chunk names) |
| plan cap | 0.14.0's first chunk + 128 B | — | 173,306 B if measured on 0.11.0 |

| Chunk | 0.11.0 | With the graph | Budget (KiB) |
| --- | --- | --- | --- |
| `OtherAgentsTab` | — | 270 | 4 (new) |
| `ConfigView` | 6,743 | 6,938 | 14 |
| `configApi` | 463 | 622 | 2 |
| `text` | 669 | 671 | 2 |
| `configShared` | not emitted | not emitted | 2 |
| `ConfigForms`, `HookEditor`, `ConfigDiff` | 6,263, 4,259, 1,060 | within 2 B | 10, 6, 4 |

Every other emitted file is within 5 B of 0.11.0's (hash and name changes).

### M2: binary growth

`cargo build --release -p peroun --features tauri/custom-protocol --locked` in the scratch
worktree with M1's graph embedded, first as 0.11.0's Rust, then with P8-T14's skeleton: the four
`peroun-config` modules with their types, `AGENT_FILES` with ten rows and the stubs; `ItemKind`'s
two kinds with their `match` arms; a host module with the eight commands' answer types (serde) and
stub commands registered in the invoke handler, every function kept alive from `run()`. Only file
sizes were read.

| Build | `target/release/peroun` | Change |
| --- | --- | --- |
| as 0.11.0 | 15,600,000 B (built twice, the same) | — |
| with the skeleton | 15,682,768 B | +82,768 B (+80.8 KiB) |

`Cargo.lock` unchanged; `cargo deny check`: advisories, bans, licences and sources ok.

### M3: poll cost

`spike/p8b/m3`, a release binary over Plan 8's `scan::stamp` (the walk `walk_paths` will run, no
file opened), median of 20 after one warm-up, on a synthetic tree under `/tmp/peroun-p8b/poll/`:
a level holds `per kind` items of each of agents, commands, skills (a folder and `SKILL.md`),
output styles and rules, plus `settings.json`, `settings.local.json` and `CLAUDE.md`; the user
level and 64 project folders each hold one. "Shared" walks the managed and user levels; a project
walk uses an empty user level. At the caps (1,000 per kind) a level holds 5,003 files.

| Per kind | Shared | One project | Poll, 1 folder | Poll, 64 folders (macOS) | Poll, 64 folders (Linux) |
| --- | --- | --- | --- | --- | --- |
| 1,000 (the caps) | 9.8 to 11.3 ms | 10.1 to 12.3 ms | 20.0 to 23.5 ms | 1,918 to 1,938 ms | 683 to 714 ms |
| 16 (5,120 files over 64 folders) | 0.55 ms | 0.76 ms | 1.31 ms | 43.95 ms | 10.74 ms |
| 13 | 0.59 ms | 0.77 ms | 1.36 ms | 41.63 ms | — |
| 10 | 0.62 ms | 0.77 ms | 1.39 ms | 39.61 ms | 7.82 ms |
| 0 (three files a level) | 0.06 ms | 0.17 ms | 0.23 ms | 12.78 ms | 1.38 ms |

A poll that stops at `MAX_WATCHED_FILES` walks at most one capped level (about 11 ms) or 5,000
files over 64 folders (about 44 ms on macOS): ruling 3.

## Results

| Check | macOS 26.7.3 arm64 | Linux container | Evidence |
| --- | --- | --- | --- |
| E0 isolation | every run under `sandbox-exec` with `probe.sb.in`; the fake service took every request | `--network none` | `run-case.sh`, `run-case-linux.sh`; ruling 14 |
| E1 shells | `/bin/sh` for no `shell` and `"bash"`; `pwsh`, else `powershell`, from `PATH` | the same, `/bin/sh` is `dash` | `e1/`; ruling 4; Windows: the runner test |
| E2 hunk headers | 17 pairs, git 2.54.0 | the same headers, git 2.39.5 | `fixtures/config/diff/`; ruling 5 |
| E3 plugins | the plugins tables below | the same | `e3/e3.sh`, `e3/e3b.sh`; ruling 6; `fixtures/config/plugins/` |
| E4 imports | the imports table below | the same | `e4/`; ruling 7; `fixtures/config/imports/` |
| E5 the Windows tree | — | — | the runner test; ruling 8 |
| E6 history and hook input | the history table below | the same 57 entries and 16 inputs | `e6/e6.mjs`; ruling 9; `fixtures/config/history/` |
| E7 files the agent writes | the files table below | the same | `e7/e7.mjs`, `e3/e3.sh`; ruling 10 |
| E8 other agents | the other agents tables below | — | packages and pages; ruling 11; `fixtures/config/others/` |
| E9 keyboard settings | applies now; `command:<name>` runs `/<name>` | — | `e9/`; ruling 12 |
| E10 real-app rows | P2-T16 | P2-T16 | ruling 13 |

Isolation, every case, as P8-S1 ran it: `env -i` with `HOME`, `USERPROFILE`, `CLAUDE_CONFIG_DIR`,
the four `XDG_*` folders, `APPDATA`, `LOCALAPPDATA`, `CLAUDE_CODE_TMPDIR` and `TMPDIR` under
`/tmp/peroun-p8b/<case>`; the traffic, update, telemetry and survey switches set to `1`;
`ANTHROPIC_BASE_URL` the fake service on `127.0.0.1`, `ANTHROPIC_API_KEY` `FAKE_KEY_sample_0000`;
the proxy variables at the closed port `127.0.0.1:9`. macOS runs went through `sandbox-exec` with
`probe.sb.in` (denies the security server's Mach services, the owner's `~/.claude`,
`~/.claude.json`, `~/.config`, `~/.npmrc` and `~/Library/Keychains`, and every outbound
connection but `localhost`). The packages of E8 and the Linux agent were fetched with `npm pack
--ignore-scripts` under a temporary `HOME`, an empty user and global configuration and the cache
`/tmp/peroun-p8b/npm-cache`; `mistral-vibe`'s source archive was downloaded from the package
index's file URL (no `pip` was installed) and checked against its listed SHA-256. Nothing was
installed or run but the default agent. The owner's config directory: the same 47 top-level names
(the same SHA-256 of the name list) before the first run and after the last, and no `projects/`
entry holding `peroun-p8b`.

### E1: shells

A `UserPromptSubmit` hook of each form recording `$0`, `BASH_VERSION`, `ZSH_VERSION` and
`CLAUDE_PROJECT_DIR`; stand-in programs named `bash`, `pwsh` and `powershell` first on the case's
`PATH` record their own name and every argument (`e1/setup.sh`).

| Case | No `shell` | `shell: "bash"` | `shell: "powershell"` |
| --- | --- | --- | --- |
| nothing on `PATH` | `/bin/sh`, bash 3.2 (Linux: `dash`) | the same | the hook fails: "has shell: 'powershell' but no PowerShell executable (pwsh or powershell) was found on PATH. Install PowerShell, or remove "shell": "powershell" to use bash."; the session goes on |
| a `bash` stand-in first | `/bin/sh` | `/bin/sh`; the stand-in never ran | — |
| `SHELL=/bin/zsh`, `SHELL=/bin/bash`, `CLAUDE_CODE_SHELL=/bin/zsh` | `/bin/sh` | `/bin/sh` | — |
| a `pwsh` stand-in | — | — | it runs, by its `PATH` path, with `-NoProfile`, `-NonInteractive`, `-ExecutionPolicy`, `Bypass`, `-Command`, `<command>` + `\n; if (-not $?) { if ($LASTEXITCODE -eq 2) { exit 2 } }` |
| a `powershell` stand-in only | — | — | it runs, with the same arguments |
| both stand-ins | — | — | `pwsh` runs, `powershell` never |

`CLAUDE_PROJECT_DIR` was the session's canonical folder in every case.

The bundled library (its strings; the order is in compiled code): the Git for Windows default
folders `C:\Program Files\Git\bin\bash.exe` and `C:\Program Files (x86)\Git\bin\bash.exe`;
"`CLAUDE_CODE_GIT_BASH_PATH` … is not a bash/sh binary", "not found, or not a fixed absolute path;
falling back to auto-detection"; the pattern `^(.+?)([\\/]usr)?[\\/]bin[\\/]bash\.exe$`; the
PowerShell candidates `C:\Program Files\PowerShell\7\pwsh.exe`,
`C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe` and
`C:\Program Files\PowerShell\7-preview\pwsh.exe`, with "PowerShell not found at any of its stock
install locations on C: (fixed absolute candidates only; PATH is never consulted)"; and the
message that the agent on Windows needs Git's bash or PowerShell.

### E3: plugins

A local directory marketplace (`e3/make-market.mjs`, `e3/make-market-b.mjs`) with eight plugins;
each item's description a unique marker read back from the fake service's first request, each
hook writing a file.

| Plugin, scope | Layout | Loaded in the folder | Offered as |
| --- | --- | --- | --- |
| `p-user`, user | default folders, `hooks/hooks.json`, a `CLAUDE.md` | agent, two commands, skill, hook; the `CLAUDE.md` not read | `p-user:pu-agent`, `p-user:pu-cmd`, `p-user:nested:pu-deep`, `p-user:pu-skill` |
| `p-proj`, project | manifest `commands: "./extra-cmds/"`, `agents: ["./extra-agents/pp-agent.md"]`, `skills: "./extra-skills/"`, `hooks: { hooks: {…} }`, and default folders beside them | the named folders only; `hooks/hooks.json` ran, the wrapped inline object did not | `p-proj:pp-cmd`, `p-proj:pp-agent`, `p-proj:pp-skill` |
| `p-local`, local | default folders, names a project item has too | all, beside the project's own | `p-local:clash-cmd` beside `clash-cmd`, and so on |
| `p-off`, user, disabled | default folders | nothing | — |
| `p-escape`, user | manifest `commands: "../../outside-cmds/"` | install refused: "invalid manifest file … Validation errors: commands: Invalid input" | — |
| `p-inline`, user | manifest `hooks: { "UserPromptSubmit": [ … ] }` | the hook ran | — |
| `p-hookpath`, user | manifest `hooks: "./extra/hooks.json"` and `hooks/hooks.json` | both ran | — |
| `p-noman`, user | no manifest | the command and hook; version `unknown` | `p-noman:noman-cmd` |

`/p-user:pu-cmd` expanded the plugin's command; `/pu-cmd` answered "no command with that name is
available"; `/clash-cmd` the project's command. Listing order in the request: agents sorted by
name with the plugin agents among them; commands and skills the levels' first, then each plugin's
in install order.

`plugin list --json`, each row in this order: `id`, `version`, `scope`, `enabled`,
`installPath` (`<config>/plugins/cache/<marketplace>/<plugin>/<version>`, as named, not
canonical), `readFromFolder`, `folderVersion` (only where the scope reaches the `cwd`),
`installedAt`, `lastUpdated`, `projectPath` (project and local rows, canonical), `notes` and
`noteDetails` (`folder-shadowed-by-manifest`), `projectEnabled`; built-in rows have no
`installPath`. With the project folder as `cwd`: `p-local` and `p-proj` `enabled: true`. With an
empty scratch folder as `cwd` (Plan 3's environment: `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC`,
`TERM=dumb`): both `false`, and the folder held no file before or after.

### E4: imports

`e4/make-tree.mjs` and `e4/e4b.sh`; the merged tree is `fixtures/config/imports/tree`, and
`e4/fixture-run.sh` ran the agent on it once: all 25 expected files loaded and none of the 10
others.

| Import | Loaded |
| --- | --- |
| relative, absolute inside the project, mid-line prose (`… an inline @x.md in …`) | yes |
| chain from a project or user file | four hops; the fifth file not |
| `~/…` and an absolute path outside the project, from a project file | no (headless; no prompt) |
| the same from the user's `CLAUDE.md` | yes |
| in a code span, in a fenced block | no |
| missing | skipped, no message |
| cycle A → B → A | each once |
| `.txt`, `.json`, no extension, `.sh` | yes |
| a PNG | no |
| `@sub dir/x.md` / `@sub\ dir/x.md` | no (the path ends at the space) / yes |
| from a rules file, from `CLAUDE.local.md` | yes |
| `@reference.md` in a skill's `SKILL.md`, after the skill ran | no; only the body of `SKILL.md` |

### E6: history and hook input

`e6/e6.mjs` drives the sidecar's own backend (built with `tsc` into `target/p8b-sidecar`) through
four turns of one session: a `Bash` call (`echo sample`, allowed without asking), a failing one
(`exit 3`, asked and allowed once), a subagent, a plain answer; hooks for the seven events save
their input. History is the backend's events with the host's `userPrompt` entries, kept as
`AgentHost::history` keeps them.

| Hook field | In history |
| --- | --- |
| `session_id` | `ready.agentSessionId` |
| `permission_mode` | `ready.permissionMode` (or the newest `modeChanged`) |
| `model` | `ready.model` |
| `effort.level` | the newest `models.effort` (`null` in the first, `medium` in the second) |
| `context_window.context_window_size` | the newest `contextUsage.windowTokens` (`null` before the first turn ends) |
| `tool_name`, `tool_input`, `tool_use_id` | the `toolUse` block of the newest `assistantMessage` |
| `tool_response` (`Bash`: `stdout`, `stderr`, `interrupted`, `isImage`, `noOutputExpected`) | `toolResult.text` only |
| `error` | `toolResult.text` with `isError: true` |
| `prompt` | `userPrompt.text` |
| `last_assistant_message` (`Stop`) | `turnEnd.text` |
| `agent_id`, `agent_type`, `last_assistant_message` (`SubagentStop`) | the completed task's `taskId`, `subagentType`, `summary` |
| `permission_suggestions` | no (`permissionRequest.canAllowAlways` only) |
| `prompt_id`, `duration_ms`, `is_interrupt`, `agent_transcript_path` | no |
| `stop_hook_active`, `background_tasks`, `session_crons` | `false`, `[]`, `[]` in every input |

### E7: files the agent writes

A snapshot (path, size, time, SHA-256, and a JSON file's top-level keys) of the config folder,
the home and the project before and after each step (`snap.mjs`, `snapdiff.mjs`). Plan 3's
commands ran with its `--json` arguments in E3's case.

| Step | Files changed (top-level keys of a settings file) |
| --- | --- |
| `plugin marketplace add <dir>` | `<config>/settings.json` (`extraKnownMarketplaces`), `<config>/plugins/known_marketplaces.json`, `<config>/.claude.json`, `<config>/backups/.claude.json.backup.*` |
| `plugin install`, user / project / local | `<config>/settings.json` / `<project>/.claude/settings.json` / `<project>/.claude/settings.local.json` (`enabledPlugins`); `<config>/plugins/installed_plugins.json`, `<config>/plugins/cache/**` |
| `plugin install` that fails | `<config>/settings.json` rewritten with the same bytes (time only) |
| `plugin enable`, `disable` | the scope's settings file (`enabledPlugins`); `<config>/.claude.json` |
| `plugin uninstall` | as install, the other way |
| `plugin marketplace remove` | `<config>/settings.json` (`enabledPlugins`, `extraKnownMarketplaces`), `installed_plugins.json`, `known_marketplaces.json`, `.orphaned_at` in each cache folder, `<config>/.claude.json` |
| a session's start | `<config>/.claude.json`, `<config>/sessions/<pid>.json` and a `.key`, `<config>/projects/<slug>/<session>.jsonl`, `<config>/plugins/store/*.json` |
| "Always allow" on a `Bash` call | `<project>/.claude/settings.local.json` (`permissions`); `<config>/shell-snapshots/*.sh` |
| a memory saved | `<config>/projects/<slug>/memory/<name>.md` |
| `setMode`, `setModel`, `setEffort` (Peroun's controls) | nothing |
| `/output-style Explanatory` | `<project>/.claude/settings.local.json` (`outputStyle`) |
| `/rename sample-name` | `<config>/projects/<slug>/<session>/custom-title.json` |
| `/model`, `/effort`, `/color`, `/fast`, `/autocompact`, `/config`, `/focus`, `/agents`, `/mcp` | the transcript and `sessions/<pid>.json` only |

### E8: other agents

Pages read on 2026-12-28; packages fetched as Rule 2 says and read as text: `@agentclientprotocol/codex-acp`
2.18.0, `@openai/codex` 0.180.0, `@google/gemini-cli` 0.74.1, `@github/copilot` 1.0.129 (its
loader only; the program is in a per-system package not fetched), `opencode-ai` 1.19.6 (likewise),
`@qwen-code/qwen-code` 0.32.0, `@moonshot-ai/kimi-code` 2.11.1 (the `kimi` program since Plan 6),
and `mistral-vibe` 3.2.9's source archive (SHA-256 `63f09c2f…ad7c2049`). Pages: the agents' own
configuration references (`learn.chatgpt.com/docs/config-file/config-basic`,
`geminicli.com/docs/reference/configuration`, `qwenlm.github.io/qwen-code-docs/en/users/configuration/settings/`,
`opencode.ai/docs/config/`, `docs.github.com/en/copilot/reference/copilot-cli-reference/cli-config-dir-reference`),
none dated or versioned on the page; `vibe-acp` and `kimi` document their files in their
packages' sources (`vibe/core/paths/_vibe_home.py`, `vibe/core/config/layers/`; `dist/main.mjs`).

| Agent | User level | Project level | System level | Never listed |
| --- | --- | --- | --- | --- |
| `codex-acp` | `CODEX_HOME`, else `<home>/.codex`: `config.toml` (TOML), `AGENTS.md` | `.codex/config.toml`, `AGENTS.md` | `/etc/codex/config.toml` (Unix only; not listed) | `auth.json` |
| `gemini` | `GEMINI_CLI_HOME`, else `<home>`: `.gemini/settings.json` (JSON), `.gemini/GEMINI.md`, `.gemini/commands/**/*.toml` | `.gemini/settings.json` (JSON with comments), `GEMINI.md`, `.gemini/commands/**/*.toml` | `GEMINI_CLI_SYSTEM_SETTINGS_PATH`, else `GeminiCli/settings.json` (macOS) or `gemini-cli/settings.json`; `GEMINI_CLI_SYSTEM_DEFAULTS_PATH`, else `system-defaults.json` beside it | `.env`, `oauth_creds.json`, `google_accounts.json`, `gemini-credentials.json`, `mcp-oauth-tokens.json` |
| `qwen` | `QWEN_HOME`, else `<home>/.qwen`: `settings.json`, `QWEN.md` | `.qwen/settings.json`, `QWEN.md` | `QWEN_CODE_SYSTEM_SETTINGS_PATH`, else `QwenCode/settings.json` (macOS) or `qwen-code/settings.json`; `QWEN_CODE_SYSTEM_DEFAULTS_PATH`, else `system-defaults.json` | `.env`, `oauth_creds.json`, `mcp-oauth-tokens.json`, `subscription_credentials.json`, `installation_id` |
| `opencode` | `OPENCODE_CONFIG` (a file), else `<home>/.config/opencode/`: `opencode.json` (JSONC), `opencode.jsonc`, `AGENTS.md` | `opencode.json`, `opencode.jsonc`, `.opencode/opencode.json`, `.opencode/opencode.jsonc`, `AGENTS.md`, `.opencode/agent/*.md`, `.opencode/command/*.md` | `opencode/opencode.json`, `opencode/opencode.jsonc` | `auth.json` (in its data folder, never under these) |
| `copilot` | `COPILOT_HOME`, else `<home>/.copilot`: `settings.json`, `mcp-config.json`, `lsp-config.json` (JSON), `copilot-instructions.md`, `instructions/*.instructions.md`, `agents/*.agent.md`, `skills/*/SKILL.md` | `.github/copilot-instructions.md`, `AGENTS.md`, `.github/copilot/settings.json`, `.github/copilot/settings.local.json`, `.github/mcp.json` | — | `config.json` (sign-in data), `providers.json`, `mcp-oauth-config`, `mcp-secrets` |
| `vibe-acp` | `VIBE_HOME`, else `<home>/.vibe`: `config.toml`, `AGENTS.md` | `.vibe/config.toml`, `AGENTS.md` | — (its managed file lives in a folder the package derives at run time) | `.env`, `oidc_tokens.json`, `oidc_tokens.sealed.json`, `mcp_oauth_tokens.json`, `auth_mechanism.json` |
| `kimi` | `KIMI_CODE_HOME`, else `<home>/.kimi-code`: `config.toml`, `mcp.json`, `AGENTS.md`; `<home>/.agents/AGENTS.md` | `.kimi-code/AGENTS.md`, `.kimi-code/mcp.json`, `AGENTS.md`, `agents.md` | — (`/Library/Application Support/Kimi/Code`, `/etc/kimi/code`, `C:\Program Files\Kimi\Code`: not below the system root on Windows; not listed) | `credentials` (a folder of token files), `device_id` |

`SECRET_ONLY_FILES` is the last column's names. The spec's "any token file" for `copilot` and
`kimi` resolves to those names; `copilot`'s `config.json`, listed as settings in the spec, holds
sign-in data and moves to the last column.

### E9: keyboard settings

The documentation (`code.claude.com/docs/en/keybindings`, read 2026-12-28, not versioned): the
file is `<config>/keybindings.json`, `{ "$schema"?, "$docs"?, "bindings": [ { "context": "<Chat,
Global, …>", "bindings": { "<chord>": "<action>" | null } } ] }`; `null` unbinds; changes apply
without a restart; one action, `command:<name>`, runs the slash command `/<name>`. The run
(`e9/pty-driver.py` in the case's home): `ctrl+u` bound to `command:cmd-a` ran `/cmd-a` (its
marker reached the fake service); the driver rebound it to `command:cmd-b` and 4 s later the same
key ran `/cmd-b`.

## Left for others

- **Windows (the orchestrator).** Two ci-only test files, to copy onto a `ci/` branch only; each
  reports its facts in a failing assertion's text (the annotation):
  `/tmp/peroun-briefs/p8b-s2-windows/probe-p8b-windows-shells.test.ts` → `sidecar/tests/` (E1:
  14 cases, one test each, `P8B-E1 {…}`) and
  `/tmp/peroun-briefs/p8b-s2-windows/probe_p8b_job_tree.rs` → `crates/peroun-winproc/tests/`
  (E5: ten runs each of a grandchild started at once and after 1 s, `P8B-E5 …`). The Rust file
  passes `cargo clippy -p peroun-winproc --tests --target x86_64-pc-windows-gnu -D warnings` in
  the `peroun-windows-check` image. A Windows answer that differs from rulings 4 or 8 is amended
  before P8-T17's tests are written.
- **Plan 6b.** M1 was measured on 0.11.0; the orchestrator measures 0.14.0's first chunk and
  writes the cap (ruling 1).
