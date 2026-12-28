---
id: P8-S2
title: "Agent configuration follow-up probe"
plan: plan-8b-agent-configuration-follow-up
status: done
depends_on: [P8-T12, P6-T14]
test_commit: null
feat_commit: 722e6b239c262d269ebee35e23a621e756975cfd
---

# P8-S2: Agent configuration follow-up probe

Lane 0, first. Plan: `docs/plans/plan-8b-agent-configuration-follow-up.md`; spec
`docs/specs/2027-01-03-agent-configuration-follow-up.md`. Plan 8b leans on facts that decide the
interfaces the blind tests use: which shell the agent runs a hook through on each system and how it
finds it on Windows, git's function context, a plugin's layout as the agent reads it, how imports
are followed, which hook input fields a session's history holds, which config files the agent
writes itself, and where each Plan 6 agent's makers document its files. It measures first, checks
each fact in isolation, makes the synthetic fixtures the lanes share, and applies its rulings.

**Files:** `docs/spikes/s11-config-follow-up-probe.md` (S11, the next free spike number after
4b's S10, every reference to it updated); `fixtures/config/{diff,plugins,imports,history,others}/**`,
each folder described in `fixtures/config/README.md` with the script that made it:
`diff/<case>.{old,new,git}` (pairs and git's output), `plugins/` (a listing as `plugin list --json`
printed it with paths made synthetic, and plugin folders of each layout), `imports/` (instruction
trees), `history/<case>.json` (a session's history entries and the hook inputs the agent gave in the
same turns, values made synthetic), `others/<agent>/` (made-up files of every documented name and
notation); scratch under `spike/p8b/` (ignored) or `/tmp`; with the rulings, the spec's "Amendments
from P8-S2", the plan and the task files they touch; the rows that need a real app window in
`docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`.

## Rules

1. Plan 8's P8-S1 Rules 1 to 6 hold unchanged: synthetic content only, measurements first, the
   owner's configuration never read or written (every process with `HOME`, `CLAUDE_CONFIG_DIR`,
   the `XDG_*` folders, `APPDATA`, `LOCALAPPDATA` and `USERPROFILE` under `/tmp/peroun-p8b/<case>`,
   deleted after; the names-only evidence check before and after), no model or account reached
   (the fake model service on `127.0.0.1`, the proxies closed, `--network none` in the Linux
   container, the macOS sandbox profile), the installed agent only, the versions recorded.
2. **No other agent's program runs.** E8 reads documentation pages (recording each address,
   version and date) and the agents' own packages' files as text, never starts a program, and makes
   its fixtures by hand. The packages from the JavaScript registry are fetched with
   `npm pack <name>@<version> --ignore-scripts --registry https://registry.npmjs.org/` into
   `/tmp/peroun-p8b/packs/`, under
   Rule 1's temporary `HOME`, with `--cache /tmp/peroun-p8b/npm-cache` and `npm_config_userconfig`
   and `npm_config_globalconfig` naming empty files in the case folder, so the owner's `~/.npmrc`
   and its tokens are never read; the agents shipped as Python packages (`kimi`, `vibe-acp`) are
   fetched with `pip download --no-deps --no-binary :all: -d /tmp/peroun-p8b/packs/` under the
   same `HOME` with `PIP_CONFIG_FILE=/dev/null`, or read from their documentation only when no
   source archive exists. Every package is unpacked there and read as text, never installed or
   run; the fetch runs outside the `--network none` container step. The owner's installed copies
   and global folders are never read.
3. **Nothing installed globally.** E1's `pwsh` on macOS and Linux is the portable archive of a
   released `pwsh` 7 unpacked under `/tmp/peroun-p8b/pwsh/` (its address, version and SHA-256
   recorded) and put on the case's own `PATH` only; it is deleted with the case folders.
4. **Windows rows run on the hosted Windows runner only**, from a throwaway `ci/` branch the
   orchestrator pushes, as P8-S1 did; the test file stays out of `main`.
5. No app window, no visible browser, no `open -a`, no built app binary run (the owner's rule).

## Checklist

Each line is a row in the results table: check, result per system, evidence.

### Measurements (first)

- [x] M1 **Room.** The first chunk of 0.14.0 by the gate's measure, and of a scratch build of
  P8-T14's planned graph (the `OtherAgentsTab` slot loading its placeholder through `lazy`, the new
  wrappers in `config/configApi.ts`, and a stand-in for lane F that imports `view/text.tsx`, the
  new types and every wrapper from `ConfigView` and `OtherAgentsTab` as P8-T24 and P8-T25 will):
  the growth (expected 0 B) and the plan cap (0.14.0 plus 128 B); every new non-initial file
  matched to a budget, `configApi`, `configShared` and `text` with their sizes against their 2 KiB
  budgets, and any new shared chunk the stand-in makes, so its budget file lands with P8-T14.
- [x] M2 **Binary.** A release build with P8-T14's skeleton against 0.14.0 on macOS arm64 (file
  sizes only; never run); `cargo deny check` passes; no crate enters the lock.
- [x] M3 **Poll cost.** A scratch test under `spike/p8b/` running Plan 8's walker (what
  `walk_paths` will run) over a synthetic tree at the scan's caps under `/tmp/peroun-p8b/poll/`:
  one walk of the managed and user levels plus 1 and 64 project walks, median of 20, on macOS and
  in the Linux container. Ruling: `OUTSIDE_POLL_MS` and `MAX_WATCHED_FILES` stand when a poll at 64
  folders costs at most 50 ms (1 % of one core at 5 s); else the spec's Limits change so it does
  (P8-T22).

### Checks

- [x] E1 **Shells.** macOS and Linux: a command hook with `shell: "bash"` and one with
  `shell: "powershell"` (with and without Rule 3's portable `pwsh` on the case's `PATH`), each
  recording `$0`, the parent and the
  arguments: which program runs, or what the agent says. Windows runner: the default hook and
  `shell: "bash"` with `CLAUDE_CODE_GIT_BASH_PATH` set to the runner's
  `<ProgramFiles>\Git\bin\bash.exe` (a copied `bash.exe` cannot start, P8-T17; a placeholder file
  is used only to see which path the agent chooses), with `git`'s folders on and off `PATH`, and
  (read from the bundled library, never run outside the runner) the full
  search order and the default install folders; `shell: "powershell"` with `pwsh` on and off
  `PATH`; the arguments each shell gets and how the command is quoted; exit codes 0, 1 and 2.
  Ruling: `hook_shell`'s table per system (P8-T17), Section 5 of the spec.
- [x] E2 **Hunk headers.** `git diff --no-index` on synthetic pairs (JSON settings, Markdown with
  headings and prose, lines starting with `_`, `$`, a digit, a space, a tab, a non-ASCII letter, a
  context line over 80 bytes, a change on the first line, two hunks): the headers, recorded into
  `fixtures/config/diff/`. Ruling: the rule and `MAX_FUNC_CONTEXT_BYTES` (P8-T15).
- [x] E3 **Plugins.** With a local directory marketplace (as Plan 3's probe made it): plugins at
  user, project and local scope, one disabled, one with a manifest naming other folders and an
  inline `hooks` object, one with `hooks/hooks.json`, one with a path leaving its folder; the
  listing's rows (`installPath`, `projectPath`); which agents, commands, skills and hooks a session
  in the folder sees (markers in the fake service's request and hooks that write a file), the
  names it offers (`/<plugin>:<name>`), and which wins against a level's item of the same name.
  The same listing run through Plan 3's runner with an empty scratch folder as `cwd`, as
  `config_plugin_items` runs it for "Everywhere": every file in the scratch folder before and after,
  which must stay empty (`with_overview` refuses a non-empty one with `TEXT_NOT_EMPTY`); if it does
  not, the ruling passes Plan 3's own `cwd` for "Everywhere" instead. Ruling: the Plugins table,
  the loaded rule, the names and the listing's `cwd` (P8-T19).
- [x] E4 **Imports and a skill's files.** Instruction files importing by relative, `~/` and
  absolute paths, six hops deep, a cycle, a missing file, an `@` in a code span and in a fenced
  block, an import from outside the project (what a headless run does); a skill folder with a
  script and a resource the skill's text names. Which markers reach the request. Ruling: the
  Imports table and `MAX_IMPORT_DEPTH` (P8-T20).
- [x] E5 **The Windows tree.** On the runner, a command that starts a grandchild which outlives
  it: the job object (`peroun_winproc::Job::kill_on_close`, assigned after the start) ends both, and
  how long `taskkill /T /F` takes after; ten runs. Ruling: P8-T17's end of a run. (Written as the
  hosted runner test `probe_p8b_job_tree.rs`; S11 ruling 8.)
- [x] E6 **History and hook input.** A session held open through the library with hooks for
  `PreToolUse`, `PostToolUse`, `PostToolUseFailure`, `PermissionRequest`, `UserPromptSubmit`,
  `Stop` and `SubagentStop` saving their input; the same turns' entries in Peroun's history shape
  (the sidecar's mapped events, as `AgentHost::history` keeps them): field by field, what history
  holds and what only the hook input has. Recorded into `fixtures/config/history/`. Ruling: the
  Research table "A session's last input" (P8-T18).
- [x] E7 **Files the agent writes.** During a headless session with "Always allow" answered, a
  memory saved and the commands a headless session can use: every file under the config directory
  and the project whose stamp changes. Then each of Plan 3's management commands run once through
  its runner in the case's home (`plugin enable`, `disable`, `install`, `uninstall`, `marketplace
  add`, `remove`, against the local marketplace of E3): every file it changes and, for a settings
  file, the top-level keys that differ. A key outside `SERVER_KEYS` written by them is a ruling
  that adds it to the poll's filter. Ruling: the Research table and the watch's exclusions
  (P8-T22).
- [x] E8 **Other agents' files.** For each Plan 6 agent (`codex-acp`, `gemini`, `copilot`,
  `opencode`, `qwen`, `vibe-acp`, `kimi`): its maker's current documentation of configuration and
  instruction files (address, version, date), the variables that move them, the files that hold
  only sign-in data, the notation of each. "Any token file" in the spec's table (`copilot`,
  `kimi`) is resolved to exact file names from the documentation and the packed package's source,
  or the agent's row lists no file in that folder but the documented ones. An agent with no such
  page is moved out (the spec's Not in this plan). Ruling: `AGENT_FILES` and `SECRET_ONLY_FILES`
  (P8-T23).
- [x] E9 **Keyboard settings.** From the documentation and a run with a `keybindings.json`: its
  shape, whether any action runs a command, whether a running session reads a change (the
  interactive interface, run under a pseudo-terminal the driver opens in the case's temporary home,
  never in a terminal window; the change made by the driver, the answer read from the fake
  service's requests and the terminal's output). Ruling: the
  `Keybindings` category's `applies`, and whether a code key is added (P8-T14, P8-T20).
- [x] E10 **Real-app rows.** To P2-T16: a real Windows test-run of a bash and a `pwsh` hook with
  the native confirmation naming the shell; a key moved to a profile and a session started with it;
  an outside edit of `CLAUDE.md` while a session is open; the other agents tab on a machine with
  their files.

## Output

The spike document in the shape of `s9-config-probe.md`: versions, the measurement table, the
results table, then a table per check, and one ruling per row that changes the spec, the plan or a
task. Apply each ruling in the same commit and list it under the spec's "Amendments from P8-S2".

## Steps

- [x] M1, M2, M3; record them.
- [x] The fake model service and driver under `spike/p8b/` (Plan 8's, copied); E1 to E9 headlessly
  on macOS, in the Linux container and, for E1 and E5, on the Windows runner; E10 to P2-T16.
- [x] Fixture scripts and fixtures; each fixture read once by a small script to show it parses.
- [x] Write the spike document and the rulings; amend the spec, the plan and the tasks.
- [x] `cargo xtask tasks`; `cargo xtask check --fast`.
- [x] Commit `docs(P8-S2): …` with the fixtures; set this task `done` with the commit.
