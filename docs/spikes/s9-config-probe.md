# Spike S9: agent configuration probe (P8-S1)

- Date: 2026-12-27. Machine: macOS 26.7.3 (25G342), arm64. Rust 1.100.1; Node.js 26.7.0; npm
  11.19.0; git 2.54.0 (Apple Git-157); Vite 8.4.5 with Rolldown 1.5.1; Vitest 5.1.2 with jsdom
  26.1.0. The agent: the installed `claude` 2.1.358 (`peroun_paths::find_claude`'s program); its
  library in `sidecar/package.json`: `@anthropic-ai/claude-agent-sdk` 0.3.353.
- The tree measured is 0.9.0 with the Plan 8 design (`lane/p8-s1`): its interface sources equal
  `v0.9.0`. Plan 7 (0.10.0) had not merged; it changes no initial code but the favicon, so M1 is
  measured here and measured again on 0.10.0 by the orchestrator if the first chunk moved.
- Owner rule, binding during the probe: the active window stays where it is. No app window, no
  visible browser, no `open -a`; no app binary ran (M2 read file sizes only).
- Scratch (ignored by git): `spike/p8/` holds the scratch worktrees `spike/p8/scratch` (branch
  `scratch/p8-s1`: P8-T02's planned graph on 0.9.0) and `spike/p8/scratch-move` (branch
  `scratch/p8-s1-move`: the moves, then the graph, then M2's crate), the size script
  `measure.mjs`, the byte attribution script `attribute.mjs`, the fake model service
  `fake-model.mjs`, the driver `run-case.sh`, the sandbox profile `probe.sb.in` and the check
  scripts named in each row. Every case ran in `/tmp/peroun-p8/<case>`, deleted after it.

## Rulings

Each ruling names the documents it changes; the spec lists them under "Amendments from P8-S1".

1. **M1: 0.9.0 leaves 479 B under the gate, so P8-T02 first moves `PermissionCard` and
   `MessageActions` into lazy chunks.** The first chunk is 173,601 B by the gate's measure (the
   spec's 248 B was 0.9.0 before its budget pass). Both moves free 917 B (172,684 B); P8-T02's
   planned graph then adds 186 B, which leaves 1,210 B under the gate. The plan cap is
   172,684 + 768 = 173,452 B. `PermissionCard` loads in `MessageList` through `lazy` inside
   `Suspense` with the fallback `<div className="card card-collapsed" role="status">Loading
   request…</div>`, as `QuestionCard` and `PlanCard` do; `MessageActions` loads through `lazy`
   inside a `Suspense` without a fallback (the row shows its button once the chunk is in).
   Budget files: `PermissionCard` 2 and `MessageActions` 2 (KiB). Fifteen existing tests render
   them at once and must wait for them (`findBy…`), as P6-T02 did for `PlanCard`:
   `tests/rewind/message-actions.test.tsx` (8), `message-actions-pointer.test.tsx` (3),
   `message-actions-focus.test.tsx` (2), `tests/chat/chat-robustness.test.tsx`
   `respond_failure_shows_notice` and `tests/agents-chat/features.test.tsx`
   `ready_without_features_keeps_everything`. Changes the plan's Global Constraints, the spec's
   Constraints and Decision 34, and P8-T02's Files and Behaviour.
2. **M1: `configShared` is not emitted by the placeholders.** `configApi.ts` lands inside the
   `ConfigView` chunk (408 B with every wrapper), since the other three views load only through
   `ConfigView`. The `configShared` budget file stays, for when lane E's views share it otherwise
   (a budget whose chunk is not built passes). Changes P8-T02's Behaviour (the UI paragraph).
3. **M2: `peroun-config` costs 16.2 KiB of binary and no new crate.** Changes nothing.
4. **E0: the isolation holds; macOS runs go through a sandbox profile.** The bundled library names
   the keychain item `Claude Code<suffix>-credentials`, with `-<first 8 hex of SHA-256 of the
   config directory>` appended when `CLAUDE_CONFIG_DIR` is set, so a temporary config directory
   names an item no one has. Each macOS run still ran under `sandbox-exec` with `probe.sb.in`
   (denies the security server's Mach services, the owner's `~/.claude`, `~/.claude.json` and
   `~/Library/Keychains`, and every outbound connection but `localhost`); a keychain lookup
   under it fails at once with exit 44 and no prompt. Changes nothing.
5. **E1: rules folders are read; they join the scan as instructions.** `<config>/rules/**/*.md`
   and `<project>/.claude/rules/**/*.md` reach the request after their level's `CLAUDE.md`.
   Changes the spec's Locations table, Non-goals, Decision 19 and Plan 8b list, the plan's Plan 8b
   line, P8-T04's scan and P8-T13.
6. **E1: the memory slug is made from the canonical folder.** On macOS a session in
   `/tmp/…/beta-project` keeps its memory under `-private-tmp-…-beta-project` (the agent resolves
   links first); the given path's slug is not read. Only `MEMORY.md` reaches the request at the
   start; topic files are read when it asks for them. In a git repository a session in a subfolder
   uses the repository's memory. Changes the spec's Locations table and P8-T02's `memory_dir`
   (the caller passes the canonical folder; `memory_dir_uses_the_slug` adds a link case).
7. **E1: both project instruction files are read, `<config>/settings.local.json` is not, a parent
   folder's `CLAUDE.md` is, and commands are read at any depth.** `<project>/CLAUDE.md` and
   `<project>/.claude/CLAUDE.md` both reach the request; a `CLAUDE.md` in the project's parent
   does too, though no level Peroun lists holds it (as with nested files); a nested folder's only
   for a session started there. A command five folders deep is read, so `MAX_LIST_DEPTH` becomes
   8. On macOS a lower-case `claude.md` is read (the file system ignores case), on Linux it is
   not. Changes the spec's Locations table and Limits, P8-T02's limits and P8-T04.
8. **E1: a session in a subfolder reads the project's `settings.json` never, and its
   `settings.local.json` only when the project is a git repository.** It reads the subfolder's
   own `.claude/settings.json` instead, and the agents, commands, skills, rules and `CLAUDE.md`
   files of every folder up to the project and beyond. So a project-level settings write reaches
   the sessions in the project folder itself, a local one also those below it in a repository,
   and Markdown items and memory every session in or below the folder. The library's
   `resolveSettings` for a subfolder reads the user level only, so `config/resolve` is asked with
   the project folder. Changes the spec's Precedence table and Section 9, and P8-T07's Reach and
   its test.
9. **E2: precedence holds as read, except for names and `disableAllHooks`.** Local over project
   over user for `model`, `permissions.defaultMode`, `outputStyle` and each `env` variable;
   managed over all and the command line over the settings; `env.ANTHROPIC_MODEL` at any level
   over `model` at any level; deny over ask over allow across levels; every level's hooks run, and
   with `allowManagedHooksOnly` only managed ones. Of one name, agents and output styles take the
   project's, commands and skills the user's; no clash is refused. `disableAllHooks` is one value
   decided by the highest level that sets it: `false` locally turns the user's `true` off, and
   managed hooks run whatever a lower level says. Changes the spec's Precedence table, the Guard
   keys table, Decision 16 and P8-T04's shadowing.
10. **E3: `config/resolve` maps tiers from `sources`, as P8-T07 says; the managed tier has no
    path.** `sources` lists `user`, `project`, `local` and then `managed` (low to high), each with
    its raw settings and `path`, except `managed`, which names `policyOrigin` instead;
    `provenance` names one source per top-level key even when several add to it (`permissions`).
    The library leaves out a file that does not parse or has a key of the wrong type. First call
    14 ms, later ones 1.5 ms (macOS); 27 ms then 2 to 8 ms in the container. Changes P8-T07 (the
    managed tier's `path` is `null`; the call names the project folder).
11. **E4: the table P8-T07's `applies` encodes, with a third answer for model and agents.**
    Permissions, environment, hooks and the `outputStyle` setting apply now (the agent re-reads
    its settings file within 3 s and reports a new init). Instructions, memory, rules, commands,
    skills and output style files need a restart (a resumed session reads them again). The model
    and agents reach new sessions only: a resumed session keeps the model its transcript records
    (a changed `env.ANTHROPIC_MODEL` does apply, a changed `model` does not) and keeps the agents
    listing its history holds. The status line cannot be seen headless, so it restarts.
    `Applies` gains `NewSession`, with the notice line `TEXT_NOTICE_NEW`; "Restart session" still
    passes no model. Changes the spec's "When a change reaches" table, Section 9, Decision 25 and
    Interfaces; P8-T02 (the enum, the line); P8-T07 (`applies`, the notice choice); P8-T11.
12. **E5: `HOOK_EVENTS` is the library's list of 35; samples for the 16 the probe fired.** The
    events, matcher values, input fields and shells are in the hooks table below. Hooks run
    through `/bin/sh` on macOS (bash 3.2 in its `sh` mode) and Linux (`dash`), the agent their
    parent, `CLAUDE_PROJECT_DIR` the session's canonical folder; a command with `args` runs without
    a shell. Exit 0 continues and its output (plain, or JSON `additionalContext`) joins the
    context for `UserPromptSubmit` and `SessionStart`; exit 2 blocks the tool call (standard error
    to the model) or the prompt (it never reaches the model); exit 1 continues. `timeout: 1` ends
    the hook at 1 s; with no timeout a `PreToolUse` hook was waited for 75 s, and a
    `UserPromptSubmit` hook of 70 s was left behind at 30 s. Hook types: `command`, `prompt`,
    `agent`, `http`, `mcp_tool`; only `command` is edited. On Windows the runner test found Git
    Bash by default and `pwsh` for `shell: "powershell"`; Peroun's Windows test-run is refused in
    0.11.0 and moves to P8-T13. Changes the spec's
    Hooks table, P8-T02 (`HOOK_EVENTS`), P8-T06 (samples for the other events: the four common
    fields only).
13. **E6: Decisions 13 and 15 stand; a wrong-typed key is a problem.** The agent takes the last of
    two duplicate keys, ignores an unknown top-level key, and silently ignores a whole file that
    does not parse or holds a known key of the wrong type, reporting nothing in the session.
    P8-T03's `settings` reports a known key of the wrong type as "The agent ignores this whole
    file: `<key>` is not <kind>". Changes Decision 13's reason and P8-T03.
14. **E7: the named lists.** In the code keys and guard keys tables below; `ASKING_MODES` stays
    `["plan", "default"]` (`dontAsk` turns prompts into refusals, so it does not ask; `auto`
    approves by itself). Changes the spec's Code keys and Guard keys tables, its Settings keys row
    for `permissions.defaultMode`, P8-T02's lists and `BUILT_IN_STYLES` (`default`, `Explanatory`,
    `Learning`, `Proactive`).
15. **E8: the scan passes 200 ms at its caps; nothing changes.** 4,000 files at one level take
    0.32 to 0.41 s; P8-T04 already runs it off the main thread and the view shows "Loading…"; the
    poll's stamp takes 12 to 14 ms. Changes nothing.
16. **E9: the real-app rows go to P2-T16.** Changes P2-T16.

## Measurements

### M1: chunks and room

Sizes are `zlib` gzip level 9 of the files on disk, as `cargo xtask check`'s budget gate reads
them, from the gate's own build (`npx vite build app/ui --outDir …` at the repository root; a
build inside `app/ui` comes out 11 B smaller); "initial" is what `index.html` references. The
scratch branch applies P8-T02's planned graph: the activity bar item `"config"` ("Agent
configuration", after "Plugins and MCP") with a 27th icon `config`; `Shell` keeping the view
mounted like the others; `ConfigViewSlot` in the sidebar loading `ConfigView` through `lazy` in
`Suspense` with a "Loading…" status, with the workspace's folders, its visibility and an
`openEditor` that opens with `{ edit: true, config: true }`; `ConfigFormsSlot`, `HookEditorSlot`
and `ConfigDiffSlot` inside the placeholder, each the same `lazy` wrapper; `config/configApi.ts`
(the 17 wrappers) imported by the placeholders only; the `configShared` chunk name in
`vite.config.ts`; `OpenFileOptions.config` carried on the viewer tab; `EditorProps.beforeSave`
awaited before the save; `useSessionMenu(onRestart)` handing `onRestart` to `SessionMenu`, with a
stub from the workspace through `LiveSessions`. The types alone add no bytes.

| Build | Initial JS | Initial CSS | Change |
| --- | --- | --- | --- |
| 0.9.0 (this branch, interface sources equal to `v0.9.0`) | 173,601 B | 9,578 B | 479 B under the gate |
| P8-T02's graph on 0.9.0 | 173,813 B | 9,578 B | +212 B |
| 0.9.0 with `PermissionCard` lazy (built inside `app/ui`) | 173,087 B | 9,578 B | −503 B |
| 0.9.0 with `PermissionCard` and `MessageActions` lazy | 172,684 B | 9,578 B | −917 B: ruling 1 |
| and P8-T02's graph | 172,870 B | 9,578 B | +186 B (guidance 450 B); 1,210 B under the gate |
| plan cap | 173,452 B | — | the moved build plus 768 B |

The candidates came from a byte attribution of 0.9.0's first chunk through its source map
(`attribute.mjs`; minified bytes per source): `Workspace.tsx` 19,605, `store.ts` 12,207,
`Composer.tsx` 10,288, `SessionSidebar.tsx` 7,491, `chat/reducer.ts` 5,807, `ChatView.tsx` 4,666,
`MessageList.tsx` 4,096, `tabDrag.ts` 3,356, `icons.tsx` 3,243, `api.ts` 2,863, `ToolCard.tsx`
2,863, `TabStrip.tsx` 2,623, `EmptyState.tsx` 2,201, `PermissionCard.tsx` 2,150, `keyboard.ts`
2,098, `LiveSessions.tsx` 1,980, `MessageActions.tsx` 1,614. The two chosen render only inside a
session's messages, after the first paint: a permission request (its siblings `QuestionCard` and
`PlanCard` are lazy already) and a message's action menu. `BlockedPrompt` (370 B) was tried and
saves 31 B once wrapped; the larger parts are on the first paint (`EmptyState`, `TabStrip`) or
in the middle of a gesture (`tabDrag`).

New chunks of the final build, bytes gzip -9:

| Chunk | Size | Budget (KiB) |
| --- | --- | --- |
| `ConfigView` (with `configApi.ts`) | 408 | 14 |
| `ConfigForms` | 98 | 10 |
| `HookEditor` | 98 | 6 |
| `ConfigDiff` | 98 | 4 |
| `configShared` | not emitted | 2: ruling 2 |
| `PermissionCard` (moved) | 966 | 2: ruling 1 |
| `MessageActions` (moved) | 909 | 2: ruling 1 |
| `EditorView` (was 12,062) | 12,115 | 16 |

Every other emitted file is 0.9.0's with a size within 20 B of it. Every emitted JavaScript file
of the final build:

| File | Gzip -9 (B) | Loads |
| --- | --- | --- |
| `pdf.worker.min-[hash].mjs` | 378377 | lazy |
| `index-[hash].js` | 172870 | initial |
| `pdfLibrary-[hash].js` | 131570 | lazy |
| `editorLibrary-[hash].js` | 120713 | lazy |
| `pdf-decoders/openjpeg_nowasm_fallback.js` | 89512 | lazy |
| `xterm-[hash].js` | 81495 | lazy |
| `docxLibrary-[hash].js` | 48186 | lazy |
| `pdf-decoders/jbig2_nowasm_fallback.js` | 41678 | lazy |
| `codeTokens-[hash].js` | 28702 | lazy |
| `ExtensionsView-[hash].js` | 19563 | lazy |
| `EditorView-[hash].js` | 12115 | lazy |
| `editorLanguage-[hash].js` | 6034 | lazy |
| `CodeView-[hash].js` | 5344 | lazy |
| `ExplorerPanel-[hash].js` | 5171 | lazy |
| `TableView-[hash].js` | 4816 | lazy |
| `ViewerView-[hash].js` | 4294 | lazy |
| `PdfView-[hash].js` | 4273 | lazy |
| `AgentSettings-[hash].js` | 3190 | lazy |
| `ChangesView-[hash].js` | 3102 | lazy |
| `SettingsView-[hash].js` | 2878 | lazy |
| `NewSessionDialog-[hash].js` | 2593 | lazy |
| `SessionMenu-[hash].js` | 2376 | lazy |
| `viewerShared-[hash].js` | 2372 | lazy |
| `SearchPanel-[hash].js` | 2151 | lazy |
| `ProfileForm-[hash].js` | 2132 | lazy |
| `ImageView-[hash].js` | 2111 | lazy |
| `DocxView-[hash].js` | 2059 | lazy |
| `TasksPanel-[hash].js` | 1965 | lazy |
| `QuickOpen-[hash].js` | 1843 | lazy |
| `attaching-[hash].js` | 1564 | lazy |
| `NotebookView-[hash].js` | 1557 | lazy |
| `dropping-[hash].js` | 1395 | lazy |
| `PptxView-[hash].js` | 1272 | lazy |
| `DiffView-[hash].js` | 1180 | lazy |
| `editorShared-[hash].js` | 1048 | lazy |
| `QueueList-[hash].js` | 1016 | lazy |
| `TranscriptView-[hash].js` | 984 | lazy |
| `PermissionCard-[hash].js` | 966 | lazy |
| `QuestionCard-[hash].js` | 966 | lazy |
| `MarkdownView-[hash].js` | 965 | lazy |
| `viewerShared-[hash].js` | 945 | lazy |
| `MessageActions-[hash].js` | 909 | lazy |
| `UnsavedDialog-[hash].js` | 894 | lazy |
| `library-[hash].js` | 877 | lazy |
| `dirty-[hash].js` | 848 | lazy |
| `edits-[hash].js` | 832 | lazy |
| `viewerShared-[hash].js` | 823 | lazy |
| `LanguageSettings-[hash].js` | 816 | lazy |
| `closedTabs-[hash].js` | 743 | lazy |
| `terminalAttach-[hash].js` | 697 | lazy |
| `sessionMeta-[hash].js` | 682 | lazy |
| `SignInCard-[hash].js` | 638 | lazy |
| `HooksItem-[hash].js` | 624 | lazy |
| `ListedSession-[hash].js` | 609 | lazy |
| `PlanCard-[hash].js` | 597 | lazy |
| `AgentOptions-[hash].js` | 592 | lazy |
| `HtmlView-[hash].js` | 576 | lazy |
| `viewerShared-[hash].js` | 549 | lazy |
| `notify-[hash].js` | 540 | lazy |
| `editorShared-[hash].js` | 518 | lazy |
| `ImagePreview-[hash].js` | 509 | lazy |
| `addon-fit-[hash].js` | 494 | lazy |
| `viewerShared-[hash].js` | 484 | lazy |
| `viewerShared-[hash].js` | 472 | lazy |
| `useModal-[hash].js` | 467 | lazy |
| `AgentPlan-[hash].js` | 460 | lazy |
| `ConfigView-[hash].js` | 408 | lazy |
| `wordDiff-[hash].js` | 390 | lazy |
| `field-[hash].js` | 279 | lazy |
| `dist-js-[hash].js` | 161 | lazy |
| `ConfigDiff-[hash].js` | 98 | lazy |
| `ConfigForms-[hash].js` | 98 | lazy |
| `HookEditor-[hash].js` | 98 | lazy |

### M2: binary growth

`cargo build --release -p peroun --features tauri/custom-protocol` in `spike/p8/scratch-move`,
with M1's final interface build embedded in both, first as 0.9.0's Rust, then with
`crates/peroun-config` as P8-T02 adds it (`serde` with `derive`, `serde_json`, `peroun-paths`
by path; `limits.rs` with every constant and named list, `locations.rs` real, the Interfaces'
types with their serde derives and the stubs), by path in the app, every function kept alive by
`std::hint::black_box` in `run()`. Only file sizes were read.

| Build | `target/release/peroun` | Change |
| --- | --- | --- |
| as 0.9.0 | 14,557,984 B | — |
| with `peroun-config` | 14,574,528 B | +16,544 B (+16.2 KiB) |

New in `Cargo.lock`: `peroun-config` only. `cargo deny check`: advisories, bans, licences and
sources ok.

## Results

The agent on macOS is the installed `claude` 2.1.358; in the Linux container (Debian 12.15,
aarch64, `peroun-linux`, run with `--network none`, the fake service inside) it is 2.1.353 from
the library's own Linux package (`@anthropic-ai/claude-agent-sdk-linux-arm64` 0.3.353, unpacked
from `npm pack` into a scratch folder), since the installed build is a macOS program. Node.js
24.24.0 in the container.

| Check | macOS 26.7.3 arm64 | Linux container | Evidence |
| --- | --- | --- | --- |
| E0 isolation | a plain reply and a `Bash` call of `echo sample` both finish; a wrong key gets 401 on every retry and reaches nothing else (stopped at the run's 60 s limit); no key at all: "Not logged in", no request | the same runs, with `--network none` | `run-case.sh`, `fake-model.mjs`, ruling 4 |
| E1 files read | the locations table | the same, and the managed `CLAUDE.md` first | `e1-layout.sh`, `markers.mjs`; rulings 5 to 8 |
| E2 precedence | the precedence table | managed rows | `e2.sh`; ruling 9 |
| E3 the library's merge | `sources` per tier, 1.5 ms after the first call | and `managed` last | `e3.mjs`; ruling 10; `fixtures/config/provenance/` |
| E4 a running session | the "when it applies" table | — | `e4.mjs`, `e4-read.mjs`; ruling 11 |
| E5 hooks | the hooks table | `dash` | ruling 12; `fixtures/config/hook-inputs/` |
| E6 unreadable files | duplicate: last wins; unknown key ignored; does not parse or wrong type: the file is ignored, nothing reported | — | `e2.sh` cases `e6*`; ruling 13 |
| E7 names | the code keys table | — | the library's `sdk.d.ts` settings schema and the agent's documentation, runs in `e7`; ruling 14 |
| E8 costs | the costs table | — | `e8/` (a scratch Rust crate, release build); ruling 15 |
| E9 real-app rows | P2-T16 | P2-T16 | ruling 16 |

Isolation, every case: `env -i` with `HOME`, `USERPROFILE`, `CLAUDE_CONFIG_DIR`, the four `XDG_*`
folders, `APPDATA`, `LOCALAPPDATA`, `CLAUDE_CODE_TMPDIR` and `TMPDIR` under `/tmp/peroun-p8/<case>`;
`CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC`, `DISABLE_AUTOUPDATER`, `DISABLE_TELEMETRY`,
`DISABLE_ERROR_REPORTING`, `DISABLE_BUG_COMMAND`, `DISABLE_COST_WARNINGS`,
`DISABLE_NON_ESSENTIAL_MODEL_CALLS`, `CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY`,
`CLAUDE_CODE_IDE_SKIP_AUTO_INSTALL`, `CLAUDE_CODE_DISABLE_TERMINAL_TITLE` and
`CLAUDE_CODE_DISABLE_OFFICIAL_MARKETPLACE_AUTOINSTALL` set to `1`; `ANTHROPIC_BASE_URL` the fake
service on `127.0.0.1`, `ANTHROPIC_API_KEY` `FAKE_KEY_sample_0000`, and since the environment
starts empty, `ANTHROPIC_AUTH_TOKEN` and every `profiles::PROVIDER_SWITCHES` variable unset; the
three proxy variables (both cases) at the closed port `127.0.0.1:9` with `NO_PROXY=127.0.0.1`. The
init message reported `apiKeySource` `ANTHROPIC_API_KEY`, `analytics_disabled` and
`product_feedback_disabled` `true`. The connection watch (`lsof -i` over the run's tree every
100 ms) saw no connection open at any poll (the runs last about a second), and the system log
showed no sandbox denial of a connection. The owner's config directory: the same 47 top-level
names before the first run and after the last, and no `projects/` entry holding
`-tmp-peroun-p8` or `-private-tmp-peroun-p8`; nothing in it was opened.

### Locations

A unique marker in every candidate file; "order" is where the marker stands in the first request
(all in the messages, as system reminders; agents, commands and skills as their listings).

| File | Read, macOS | Read, Linux | Order |
| --- | --- | --- | --- |
| managed `CLAUDE.md` | not written (documentation) | yes | 1 |
| `<config>/CLAUDE.md` | yes | yes | 2 |
| `<config>/rules/**/*.md` | yes | yes | 3 |
| `CLAUDE.md` in the project's parent | yes | yes | 4 |
| `<project>/CLAUDE.md` | yes | yes | 5 |
| `<project>/.claude/CLAUDE.md` | yes | yes | 6 |
| `<project>/.claude/rules/**/*.md` | yes | yes | 7 |
| `<project>/CLAUDE.local.md` | yes | yes | 8 |
| `<sub>/CLAUDE.md`, session in `<sub>` | yes | yes | 9 |
| `<project>/nested/CLAUDE.md`, session in the project | no (read for a session started there) | no | — |
| memory `MEMORY.md`, canonical slug | yes | yes | 10 |
| memory `MEMORY.md`, the given path's slug (macOS `/tmp` is a link) | no | the same as canonical | — |
| memory topic file | no (on demand) | no | — |
| agents, user and project | yes, project first | yes | listing |
| skills, user and project | yes, user first | yes | listing |
| commands, user, project and five folders deep (`a:b:c:d:e:deep-cmd`) | yes | yes | listing |
| a skill's second Markdown file | no | no | — |
| `CLAUDE.md.bak`, a skill folder without `SKILL.md` | no | no | — |
| `<config>/settings.json`, `<project>/.claude/settings.json`, `settings.local.json` | yes (their hooks ran) | yes | — |
| `<config>/settings.local.json` | no | no | — |
| lower-case `claude.md` alone in a folder | yes | no | — |
| session in `<project>/sub`: project `settings.json` / `settings.local.json` | no / no; in a git repository no / yes | the same | — |
| session in `<project>/sub2` with its own `.claude/`: its settings, agent, command | yes, with the project's agents and commands too; the project's settings not | the same | — |

Session folders under `<config>/projects/` use the canonical path with every character outside
`[A-Za-z0-9-]` replaced by `-`; the init message's `memory_paths.auto` names the same folder.

### Precedence

| What | Measured |
| --- | --- |
| `model`, user/project/local | `m-local`; without local `m-project`; user alone `m-user` |
| `permissions.defaultMode` | local over project over user; `acceptEdits` from a project file is honoured in `-p`; `default`, `acceptEdits`, `plan`, `auto`, `dontAsk` and `bypassPermissions` are taken; an unknown value gives `default` |
| `outputStyle` | project over user; a style file of one name: the project's text |
| `env` variable | local, then project, then user, per variable (the library merges `env` by name) |
| permission lists | a deny at any level over an allow at any level; an ask over an allow; managed deny over local allow |
| hooks | every level's run (order user, local, project on macOS; local, project, user on Linux) |
| `disableAllHooks` | `true` at any one level: no hooks; `true` at user or project and `false` locally: all run; `false` at user and `true` locally: none; managed hooks run with a user `true` |
| `allowManagedHooksOnly` (managed) | only managed hooks run |
| `env.ANTHROPIC_MODEL` and `model` | the variable wins at the same level and across levels; `--model` wins over both; a managed variable over a local `model` |
| managed `model` | over user and local |
| one name at user and project | agents: project; output styles: project; commands: user; skills: user; no error |

### When a change reaches a running session

A session held open through the library (`e4.mjs`); the change between two prompts, 3 s before
the second; then the session resumed by its id for a third. Without the pause the second prompt
still saw the old settings.

| Category | Second prompt | Resumed | Ruling |
| --- | --- | --- | --- |
| Permissions (a deny added) | denied | denied | now |
| Environment (a variable a hook prints) | new value | new value | now |
| Hooks (one added) | ran | ran | now |
| `outputStyle` setting | new style, new init message | new style | now |
| Model (`model` changed) | old | old (the transcript's); `--model` on resume or a new session takes it | new session |
| Model (`env.ANTHROPIC_MODEL` changed) | — | new | new session (the category is one) |
| Instructions (`CLAUDE.md`, user and project), rules, memory | old | new | restart |
| Commands, skills (descriptions) | old | new | restart |
| Output style file (the active style's text) | old | new | restart |
| Agents (a description) | old | old (the history's listing) | new session |
| Status line | not shown headless | — | restart (not settled) |

### Hooks

| Event | Fired by | Matcher values seen | Input fields beyond `session_id`, `transcript_path`, `cwd`, `hook_event_name` |
| --- | --- | --- | --- |
| `SessionStart` | every start, a resume, a compaction | `source`: `startup`, `resume`, `compact` | `source`, `model`, `prompt_id`, `seconds_since_last_response`, `context_tokens`, `prompt_cache_likely_expired`, `estimated_cache_write_usd` |
| `InstructionsLoaded` | a project `CLAUDE.md` at start | — | `file_path`, `memory_type` (`Project`), `load_reason` (`session_start`) |
| `UserPromptSubmit` | each prompt | — | `prompt_id`, `permission_mode`, `prompt` |
| `UserPromptExpansion` | a slash command | — | `prompt_id`, `permission_mode`, `expansion_type` (`slash_command`), `command_name`, `command_args`, `command_source`, `prompt` |
| `PreToolUse` | a tool call | tool names (`Bash`, `Agent`) | `prompt_id`, `permission_mode`, `effort`, `model`, `context_window`, `tool_name`, `tool_input`, `tool_use_id` |
| `PermissionRequest` | a call that needs approval | tool names | the same as `PreToolUse` without `tool_use_id`, with `permission_suggestions` |
| `PostToolUse` | a call that succeeded | tool names | the same as `PreToolUse`, with `tool_response`, `duration_ms` |
| `PostToolUseFailure` | a call that failed | tool names | `error`, `is_interrupt`, `duration_ms` and the `PreToolUse` fields |
| `PostToolBatch` | after each batch of calls | — | `tool_calls` (name, input, id, response) and the state fields |
| `MessageDisplay` | each shown message | — | `prompt_id`, `turn_id`, `message_id`, `index`, `final`, `delta` |
| `SubagentStart`, `SubagentStop` | a subagent | agent types (`general-purpose`) | `agent_id`, `agent_type`; Stop adds `agent_transcript_path`, `last_assistant_message`, `stop_hook_active`, `background_tasks`, `session_crons` |
| `Stop` | each turn's end | — | `stop_hook_active`, `last_assistant_message`, `background_tasks`, `session_crons` and the state fields |
| `PreCompact`, `PostCompact` | `/compact` | `trigger`: `manual` | `custom_instructions` (`null`); `compact_summary` |
| `SessionEnd` | the end | — | `reason` (`other` in `-p`) |
| the other 19 of the library's list (`StopFailure`, `Interrupt`, `PreModelSwitch`, `PostModelSwitch`, `PermissionDenied`, `Setup`, `TeammateIdle`, `TaskCreated`, `TaskCompleted`, `Elicitation`, `ElicitationResult`, `ConfigChange`, `WorktreeCreate`, `WorktreeRemove`, `CwdChanged`, `FileChanged`, `DirectoryAdded`, `PreSkillShellCommand`, `Notification`) | not fired by these runs | — | — |

| Fact | macOS | Linux | Windows |
| --- | --- | --- | --- |
| Shell | `/bin/sh` (bash 3.2 as `sh`), `$0` `/bin/sh` | `/bin/sh` = `dash`, parent `claude` | the runner test: Git Bash (`/usr/bin/bash` 5.3) by default, also with Git's folders taken off `PATH` (the agent finds it elsewhere); `shell: "bash"` Git Bash; `shell: "powershell"` PowerShell 7 (`pwsh` 7.6); without Git, PowerShell as documented (not observable on the runner) |
| `args` form | the program runs without a shell (documented) | the same | the same |
| `CLAUDE_PROJECT_DIR` | the session's canonical folder | the same | set (the runner test) |
| The agent after its turn | — | — | did not exit within 120 s on the runner (a time-out of the probe, not a hook fact) |

### Code keys and guard keys (E7)

| List | Entries ruled (the spec's Research entries kept) |
| --- | --- |
| `COMMAND_KEYS` | `hooks.*.command`, `hooks.*.args`, `hooks.*.url`, `hooks.*.server`, `hooks.*.tool`, `statusLine.command`, `subagentStatusLine.command`, `fileSuggestion.command`, `apiKeyHelper`, `awsAuthRefresh`, `awsCredentialExport`, `gcpAuthRefresh`, `otelHeadersHelper`, `customHeadersHelper`, `proxyAuthHelper`, `processWrapper`, `policyHelper`, `sshHostCommands` |
| `LOADER_ENV` | `NODE_OPTIONS`, `NODE_PATH`, `BASH_ENV`, `ENV`, `ZDOTDIR`, `LD_PRELOAD`, `LD_LIBRARY_PATH`, `DYLD_INSERT_LIBRARIES`, `DYLD_LIBRARY_PATH`, `PATH`, `SHELL`, `CLAUDE_CODE_SHELL`, `CLAUDE_CODE_SHELL_PREFIX`, `CLAUDE_CODE_PROCESS_WRAPPER`, `CLAUDE_CODE_GIT_BASH_PATH`, `CLAUDE_CODE_USE_POWERSHELL_TOOL`, `CLAUDE_ENV_FILE`, `USE_BUILTIN_RIPGREP`, `CLAUDE_CODE_MANAGED_SETTINGS_PATH` |
| `SERVER_KEYS` | `enabledPlugins`, `enableAllProjectMcpServers`, `enabledMcpjsonServers`, `extraKnownMarketplaces`, `additionalMarketplaces`, `prependPlugins`, `appendPlugins` |
| `MODE_KEYS` | `permissions.defaultMode`, and the keys that skip a prompt: `skipDangerousModePermissionPrompt`, `skipAutoPermissionPrompt`, `useAutoModeDuringPlan`, `permissions.webFetchAllowRulesSkipAsk` (any value not on `ASKING_MODES`, a boolean included, is a code key) |
| `ASKING_MODES` | `plan`, `default` |
| `GUARD_KEYS` | `disableAllHooks`, `permissions.deny`, `permissions.ask`, `permissions.disableBypassPermissionsMode`, `permissions.disableAutoMode`, `disableAutoMode`, `permissions.denyInsteadOfPrompting`, `permissions.blockReadsOutsideWorkingDirectories`, `permissions.blockWritesOutsideWorkingDirectories`, `disableSkillShellExecution`, `sandbox.enabled`, `allowManagedHooksOnly` |
| `CODE_FIELDS` | `hooks`, `allowed-tools`, `permissionMode`, `mcpServers` |
| `SHELL_LINE_PREFIX` | `!`: a command's or skill's `` !`…` `` runs a shell when invoked, under the permission rules (its own `allowed-tools` approves it; `touch` ran); with `disableSkillShellExecution: true` the text becomes "[shell command execution disabled by policy]" |
| `BUILT_IN_STYLES` | `default`, `Explanatory`, `Learning`, `Proactive` (each adds its "# Output Style" text; an unknown name is echoed by the init message and adds none) |

Front matter, as documented (the listing rule seen in `e7`): an agent is listed only with both
`name` and `description`; agents take `name`, `description`, `tools`, `disallowedTools`, `model`,
`permissionMode`, `hooks`, `skills`, `mcpServers`, `memory`, `color`, `effort`, `maxTurns`; commands
`description`, `argument-hint`, `allowed-tools`, `model`, `disable-model-invocation`; skills `name`,
`description`, `allowed-tools`, `model`, `disable-model-invocation`, `user-invocable`, `context`,
`agent`, `hooks`, `argument-hint`, `paths`; output styles `name`, `description`,
`keep-coding-instructions`. Hook entries take `type` (`command`, `prompt`, `agent`, `http`,
`mcp_tool`), and a command hook `command`, `args`, `shell`, `timeout`, `if`, `onFailure`,
`statusMessage`, `once`, `async`, `asyncRewake`.

### Costs (E8)

Median of five, release build of `spike/p8/e8` on synthetic trees from `e8-tree.mjs` (warm file
cache).

| Measure | Time |
| --- | --- |
| scan, user level: 1,000 each of agents, commands, skills, output styles, with 300-character descriptions | 315.5 ms |
| scan, project level, the same | 303.4 to 414.5 ms (two runs) |
| stamp of the same (metadata only) | 11.4 to 13.7 ms |
| parse of a 1,048,024 B settings file (values and every span) | 1.3 ms |
| one value edited by span and the result parsed again | 0.9 ms |
| the same, a file nested 64 levels | under 0.05 ms |
| masked text of a file with 500 variables (40,297 B) | 0.1 ms |

### E9: real-app rows

Added to `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`: the native confirmations'
wording, focus and keyboard on the three systems (a command to save, an `env` loader variable, an
allow rule, a removed deny rule, a secret value, a hook test-run, a code change at
`MAX_CONFIRM_CHARS` in `MAX_CONFIRM_LINES` lines shown whole); the folder dialog for extra
folders; a real hook test-run by the owner; "Restart session" on a real session after a change;
a settings file kept in a dotfiles folder by a link; and the Windows hook shell if the runner test
has not reported.

## Left for others

- **Windows (the orchestrator).** `/tmp/peroun-briefs/p8-s1-windows/probe-p8-windows-hook-shell.test.ts`
  is a Windows-only test, to copy to `sidecar/tests/` on a `ci/` branch only: it runs the agent the
  library installs on Windows with a temporary home and config directory and the fake model
  service, and prints which shell runs a hook with and without Git Bash on the path. It reported
  the facts in the Hooks table's Windows column; the agent itself did not exit within 120 s after
  its turn there. The Windows test-run still refuses with
  `TEXT_NO_WINDOWS_RUN` in 0.11.0; running it moves to P8-T13.
  The macOS and Windows managed folders come from the documentation and were not written.
- **Plan 7.** M1 was measured on 0.9.0; the orchestrator measures M1's first chunk again on
  0.10.0 and restates the plan cap if it moved.
