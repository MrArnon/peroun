---
id: P8-S1
title: "Agent configuration probe"
plan: plan-8-agent-configuration
status: done
depends_on: [P7-T01]
test_commit: null
feat_commit: ff109394bd7317857a5121d9d6ab583705c8c3b5
---

# P8-S1: Agent configuration probe

Lane 0, first. Plan: `docs/plans/plan-8-agent-configuration.md`. Plan 8 leans on facts the agent's
documentation states but that decide the interfaces the blind tests use: which files the installed
agent reads and in which order, what its library's merge answers, what reaches a running session,
what each hook event receives and through which shell it runs, and how the agent treats a file it
cannot read. Plan 8 also needs room in the first chunk. This probe measures first, then checks each
fact against the real agent in isolation, makes the synthetic fixtures the lanes share, and applies
its rulings.

**Files:** `docs/spikes/s9-config-probe.md` (the next free spike number if Plan 7 took 9, with every
reference updated); `fixtures/config/**` with `fixtures/config/README.md` (what each file is and the
script that made it): `hook-inputs/<Event>.json` per event, `settings/*.json` (every shape the
checks meet: two, four and tab indentation, CRLF, a BOM, no final line end, duplicate keys, hooks of
each type, secret-looking names and values made up for the test), `provenance/*.json` (the
library's answers for E3's layouts, with paths made synthetic), `front-matter/*.md`; throwaway
scripts under `spike/p8/` (ignored by git) or `/tmp`: the fake model service `fake-model.mjs`, the
probe driver, the scratch builds; with the rulings, the spec's "Amendments from P8-S1", the plan and
the task files they touch; the rows that need a real app window in
`docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`.

## Rules

1. Synthetic content only. Every fixture is made by a script whose source goes into the fixtures
   README; folder names, commands, values and texts are invented (`alpha/`, `beta-project/`,
   `echo sample`, `FAKE_TOKEN_…`); each committed file under 200 KB.
2. **Measurements first** (M1, M2), before any check, so a ruling on room or size reaches P8-T02
   before anything is built on it.
3. **The owner's configuration is never read or written.** Every process the probe starts (agent
   runs and the scratch scripts that call the library in-process, which read `os.homedir()`
   themselves) sets `HOME`,
   `CLAUDE_CONFIG_DIR`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_CACHE_HOME`, `XDG_STATE_HOME`,
   `APPDATA`, `LOCALAPPDATA` and `USERPROFILE` under `/tmp/peroun-p8/<case>`, with
   `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1`, `DISABLE_AUTOUPDATER=1`, `DISABLE_TELEMETRY=1`,
   `DISABLE_ERROR_REPORTING=1` and every other opt-out the agent documents; the folder is deleted
   after the case. The orchestrator's own session writes the owner's config directory throughout,
   so the check looks only for evidence of the probe, by names: before the first run and at the
   end the probe lists the top-level names (nothing is opened) and the names under `projects/`;
   no top-level name may be new, and no `projects/` entry's name may hold the `/tmp/peroun-p8`
   slug (`-tmp-peroun-p8`).
4. **No model or account is reached (E0).** `ANTHROPIC_BASE_URL` points at
   `spike/p8/fake-model.mjs` on `127.0.0.1`, `ANTHROPIC_API_KEY` is a made-up value, and
   `ANTHROPIC_AUTH_TOKEN` and every provider switch (the variables `profiles::PROVIDER_SWITCHES`
   names) are unset, so no stored sign-in can stand in; `HTTPS_PROXY`, `HTTP_PROXY` and `ALL_PROXY`
   point at a closed `127.0.0.1` port with `NO_PROXY=127.0.0.1`, so a connection anywhere else fails
   at once. The Linux cases run with `--network none` (the fake service inside the container). On
   macOS the connections are also watched over the run's whole process tree for its whole length
   (`lsof -i` polled every 100 ms over the tree), as a check, not the guard. A run that tries any
   other connection is stopped and recorded. The fake service answers the messages endpoint with a
   scripted reply (plain text, or one tool call of `Bash` with `echo sample` and then text) only
   when the request carries the made-up key, answers 401 otherwise, logs every request body (never
   its headers) to a file, and answers anything else 404. It has no dependencies.
5. The agent is the installed one (`peroun_paths::find_claude`'s program, its version recorded),
   started headless (`-p` with stream JSON) or through the sidecar's own library from a scratch
   script; nothing is installed globally, and no app window or browser window opens (the owner's
   window rule). The managed level is checked only in the Linux container, where writing
   `/etc/claude-code/` touches no one's system; on macOS and Windows the managed paths are read from
   the documentation and recorded as not written.
6. Record the versions: system, `node`, the agent, the agent library in `sidecar/package.json`, the
   bundler, the test DOM, git.

## Checklist

Each line is a row in the results table: check, result per system, evidence.

### Measurements (first)

- [x] M1 **Chunks and room.** The release build Plan 8 starts from (Plan 7's): initial JS and CSS
  (gzip -9, as Plan 6 measured), and the gate's measure. Then a scratch build of P8-T02's planned
  graph on a scratch branch: the activity bar item with its icon and label, the `ConfigViewSlot`
  in the sidebar loading its placeholder through `lazy`, `ConfigFormsSlot`, `HookEditorSlot` and
  `ConfigDiffSlot` inside the placeholder, `config/configApi.ts` imported by placeholders only,
  `OpenFileOptions.config`, `EditorProps.beforeSave` and the session menu slot's `onRestart`. List
  every emitted JavaScript file with its gzip -9 size and whether it is initial; the initial growth
  (guidance 450 B); every non-initial file matched to a budget the spec names. Then name the parts
  of the first chunk to move into lazy chunks so that at least 1,024 B are free under the gate
  after the planned growth, measure the build with them moved, and state the plan cap (that build
  plus 768 B).
- [x] M2 **Binary growth.** A release build of the app with the `peroun-config` skeleton as P8-T02
  adds it, against the starting release on macOS arm64 (file sizes only; the binary is never run);
  `cargo deny check` passes; no crate enters the lock.

### Checks

- [x] E0 **Isolation.** The fake model service answers the agent; a `-p` run with a plain reply and
  one with the tool call both finish; a run without the made-up key gets 401 and reaches nothing
  else; the proxies, the unset sign-in variables and `--network none` are recorded per case; the
  connection watch shows only `127.0.0.1`; the owner's config directory shows no evidence of the
  probe (Rule 3). Before any macOS run: from the bundled library's source (read, never run), the
  keychain service name the agent uses for its sign-in and whether it follows the config directory.
  If it does not, no agent runs on macOS: those rows come from the documentation and the Linux
  container, as the managed level does; if it does, each macOS run is under a `sandbox-exec`
  profile that denies the security server's Mach service, checked by one run that tries the
  keychain and fails without a prompt (spec Decision 55).
- [x] E1 **Which files are read.** In one case per system: a unique marker line in every candidate
  file of the spec's Locations table (user, project and local instructions, `.claude/CLAUDE.md`,
  memory under `<config>/projects/<slug>/memory/` with the slug Peroun computes, rules folders,
  an agent, a command, a skill and an output style at user and project level) and in decoys
  that must not count (`CLAUDE.md.bak`, a skill folder without `SKILL.md`); also a `CLAUDE.md` in
  the
  project's parent folder and one in a nested folder of the project, and a session started in a
  subfolder of the project (does it read `<project>/.claude/settings.json` and
  `settings.local.json`, and which `CLAUDE.md` files?), and a `<project>/sub/.claude/` with its own
  settings, agent and command for a session started in `<project>/sub` (read, and above or below
  the project's?); a command file five folders deep and a skill's second Markdown file (read?);
  `<config>/settings.local.json` (read?); a lower-case `claude.md` on macOS; one run
  per layout; which markers
  the fake service's logged request holds, in which order, and where (system prompt, tool
  descriptions). In the Linux container the managed `CLAUDE.md` too. Ruling: the Locations table
  and the slug rule confirmed or amended; rules folders in or out (spec Decision 19); whether a
  session in a subfolder is reached by the project's changes (spec Section 9, P8-T07's `reached`).
- [x] E2 **Precedence.** `model`, `permissions.defaultMode`, `outputStyle` and an `env` variable set
  at user, project and local level in turn (seen as the model the request names, the mode the init
  message reports, the style's text, a hook that prints the variable); permission lists at two
  levels with a deny over an allow; hooks at all three levels (all run?); `disableAllHooks: true`
  at each level in turn and `false` at a higher level than a `true` (which hooks run: its scope);
  `env.ANTHROPIC_MODEL` and `model` at the same and at different levels (which model the request
  names); an agent, a command, a skill and an output style of one name at user and project level.
  In the Linux container: a managed file setting `model`, `allowManagedHooksOnly` and a deny rule.
  Ruling: the Precedence table confirmed or amended, including whether a command name clash is
  refused, the model rule and `disableAllHooks`'s scope (spec Decision 16).
- [x] E3 **The library's merge.** `resolveSettings` from the sidecar's own library (a scratch
  script, the same options `readAgentSettings` uses plus the registry policy on Windows) for E2's
  layouts: the shape of its answer (tiers, their names, whether each names its file, the effective
  object), its time, and whether a managed file in the container appears; record the answers into
  `fixtures/config/provenance/` with paths made synthetic. Ruling: the `config/resolve` mapping
  P8-T07 implements, and the tier names the spec lists.
- [x] E4 **What reaches a running session.** A session held open through the library from a scratch
  script; between two prompts, change each category of the spec's "When a change reaches a running
  session" table and see whether the next request (or the next hook run, or the status line's
  output) shows it; then resume the session by its id and check that every category is read again.
  Ruling: the table P8-T07's `applies` encodes, each row "now" or "restart".
- [x] E5 **Hooks.** A hook per event of the Research table, each saving its standard input to a file
  in the case folder, its arguments and `$0`, the parent process and `CLAUDE_PROJECT_DIR`; runs that
  fire each event (a tool call, a prompt, a stop, a compaction by command, a session start and end);
  the inputs recorded become `fixtures/config/hook-inputs/<Event>.json` with every value made
  synthetic (Section 6's session id, paths in a scratch folder, `echo sample`); exit 0 with JSON
  output, exit 2 and exit 1 as the agent treats them; the default timeout, and a hook that exceeds
  its `timeout`; any event or hook type the installed agent has beyond the table. On the hosted
  Windows runner (a throwaway CI test the orchestrator starts): which shell runs a hook. If no
  runner
  run reports before P8-T02, the Windows test-run is refused with "Test runs are not available on
  Windows yet" and becomes a P2-T16 row. Ruling: `HOOK_EVENTS`, the shells per system, the outcome
  mapping.
- [x] E6 **Files the agent cannot read.** A settings file with a duplicate key (which value wins),
  one
  that does not parse, one with an unknown top-level key, one with a key of the wrong type: what the
  agent does with each (ignores the file, the key, or stops), and what it reports. Ruling: whether
  Decision 13's read-only rule and Decision 15's choice stand.
- [x] E7 **Names the forms need.** From the agent's documentation, its help output and its
  library's settings schema: every settings key that makes it run a command (at least
  `apiKeyHelper`, `awsAuthRefresh`, `awsCredentialExport`, `otelHeadersHelper` and `statusLine`);
  every environment variable it reads to pick or wrap a program (at least the spec's `LOADER_ENV`
  list, `CLAUDE_CODE_SHELL_PREFIX` included); every key that enables plugins or starts project
  servers (at least `enabledPlugins`, `enableAllProjectMcpServers`, `enabledMcpjsonServers`); every
  permission-mode key (`permissions.defaultMode` and any other) and every value each accepts, with
  whether it asks at least as often as `default`; every key that turns a guard on (at least
  `disableAllHooks`, `permissions.deny`, `permissions.ask`, and any such as
  `disableBypassPermissionsMode`); the front matter fields that run
  commands or skip prompts (`hooks`, `allowed-tools`, `permissionMode`) and whether command files'
  `!` lines run a shell; its built-in output style names; the front matter fields each kind of file
  takes; whether an agent's front matter needs `name` and `description`. Ruling: the named lists in
  `peroun-config` (`COMMAND_KEYS`, `LOADER_ENV`, `SERVER_KEYS`, `MODE_KEYS`, `GUARD_KEYS`,
  `CODE_FIELDS`), never shorter than the spec's Research table, `ASKING_MODES` never longer than
  the modes shown to ask, and the spec's Research rows.
- [x] E8 **Costs.** On synthetic trees made by a script: a scan of 1,000 items of each kind at user
  and project level with descriptions; a parse and a single-value edit of a 1,048,576 B settings
  file and of one 64 levels deep; the masked text of a file with 500 environment variables. Each
  timed (median of five); a ruling if any passes 200 ms on the probe machine.
- [x] E9 **Real-app rows.** To P2-T16: the native confirmations' wording, focus and keyboard on the
  three systems (a command to save, an `env` loader variable, an allow rule, a removed deny rule,
  a secret value, a hook test-run, and a code change at `MAX_CONFIRM_CHARS` in `MAX_CONFIRM_LINES`
  lines, which must show whole); the folder dialog for extra
  folders; a real hook test-run by the owner; "Restart session" on a real session after a change;
  a settings file kept in a dotfiles folder by a link.

## Output

`docs/spikes/s9-config-probe.md` in the shape of `s8-acp-probe.md`: versions, the measurement table
first, then the results table, then a locations table (file, read or not, order, per system), a
precedence table, the "when it applies" table, the hook events table (event, matcher values, input
fields, shell per system), and one ruling per row that changes the spec, the plan or a task ("E1:
`<config>/rules/` is read; rules folders join the Files tab" or "E4: permissions need a restart; the
notice says so"). Apply each ruling to the documents it names in the same commit, and list them
under the spec's "Amendments from P8-S1".

## Steps

- [x] M1, M2; record them.
- [x] The fake model service and the driver under `spike/p8/`; E0.
- [x] E1–E8 headlessly on macOS, in the Linux container and, for E5, on the Windows runner; E9 to
  P2-T16.
- [x] Fixture scripts and fixtures; each fixture read once by a small script to show it parses.
- [x] Write the spike document and the rulings; amend the spec, the plan and the tasks.
- [x] `cargo xtask tasks`; `cargo xtask check --fast`.
- [x] Commit `docs(P8-S1): …` with the fixtures; set this task `done` with the commit.
