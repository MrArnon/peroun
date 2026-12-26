# Spike S8: other providers probe (P6-S1)

- Date: 2026-12-26. Machine: macOS 26.7.3 (25G342), arm64. Rust 1.100.1; Node.js 26.7.0; npm
  11.19.0; git 2.54.0 (Apple Git-157); Vite 8.4.5 with Rolldown 1.5.1; Vitest 5.1.2 with jsdom
  26.1.0; React 19.3.1; `uv` 0.12.3.
- Linux container: Docker 29.7.2 client, 29.5.2 engine, in a Colima VM (aarch64); the image
  `peroun-linux` (Debian 12).
- Owner rule, binding during the probe: the active window stays where it is. No app window was
  opened, no visible browser, no `open -a`; no app binary ran (M3 read file sizes only). The checks
  that need the real app are P2-T16 rows (E8).
- Network: none beyond `127.0.0.1`, except package downloads (npm, PyPI, crates, one release
  archive) and what the agent programs did by themselves at start, recorded per row in E1.
- Content: synthetic only, from the scripts in `fixtures/acp/README.md`. No prompt reached a real
  agent program and no model was reached: real programs were asked `initialize` and `session/new`
  only.
- Scratch (ignored by git): `spike/p6/` holds the scratch worktree `spike/p6/scratch` on the local
  branch `scratch/p6-s1` (M1's import graph, M3's crate, the E4 to E9 scratch code), a second
  scratch tree `spike/p6/scratch-move` (M1's move on 0.8.0 alone, removed after M1), the size script
  `measure.mjs`, the byte attribution script `attribute.mjs`, the pin script `pin.mjs` and
  `pypin.mjs`, the scenario runner `try.mjs`, the probe client `probe-client.mjs` and the check
  scripts named in each row. Installed programs lived in `/tmp/peroun-p6/<row>` and were deleted
  after their row.

## Rulings

Each ruling names the documents it changes; the spec lists them under "Amendments from P6-S1".

1. **M1: 0.8.0 leaves 1,360 B under the gate, so P6-T02 first moves `PlanCard` and `HooksItem`
   into lazy chunks.** The 0.8.0 build's initial JS is 172,720 B (gate 174,080 B), less than the
   1,536 B the plan needs. The plan-approval card and the hooks item, both rendered by
   `MessageList` for items that a session shows rarely, become `lazy` imports inside `Suspense`
   with a one-line status fallback ("Loading plan…", "Loading hooks…"), as `QuestionCard` is. They
   free 376 B, to 172,344 B; the binding plan cap becomes 172,344 + 1,536 = 173,880 B. The new
   chunks are `PlanCard` (599 B) and `HooksItem` (628 B), each with a 2 KiB budget file. Four tests
   of `app/ui/tests/chat/hooks.test.tsx` query the hooks item at once and become async with a
   first `await screen.findBy…`: `success_hooks_collapsed_with_summary`,
   `expand_shows_context_as_plain_text`, `system_message_visible` and `failed_hook_shows_warning`
   (P6-T02 names them as tests it changes); every other chat test passes with the move unchanged.
   Moving `PlanCard` alone frees 142 B, too little. Changes the spec (Constraints), the plan
   (Global Constraints, P6-T02) and P6-T02.
2. **M1: P6-T02's graph adds 385 B, within its 0.5 KiB guidance; `agentsApi.ts` is a chunk of its
   own and is named `agentsShared`.** The five slots, the placeholders, the types and the five
   wrappers add 385 B to the moved build (172,729 B). The five wrappers are tree-shaken until
   initial code calls them; called, they cost 95 B more, which P6-T10 and P6-T11 carry in their
   shares. The bundler splits `agents/agentsApi.ts` from the five placeholders into a chunk of its
   own (48 B with the placeholders), so `vite.config.ts` names it `agentsShared` by the
   `editorShared` rule and `agentsShared.json` (2 KiB) is created. Every other budget the spec
   names holds; `SettingsView` grows by 56 B to 2,855 B of 3 KiB. Changes P6-T02.
3. **M2: Decision 2 stands, and the library is known to bound its input.** At 2.15.0
   `@agentclientprotocol/sdk` reads stdio through a line buffer with `maxMessageBytes` (default
   32 MiB, settable): 64 MiB without a newline fails with `MessageTooLargeError` after 33 MiB was
   fed, at a peak resident memory 66 MiB above its start (18 MiB above with 8 MiB set). So the
   input bound is no longer a reason against it; the other reasons stand: its client side adds
   146,868 B (37,945 B gzip) to a scratch bundle, most of it `zod`, the sidecar gains no
   dependency (Goal 7), and it released 14 versions in five weeks. A later plan may adopt it
   behind `acp/connection.ts` with `maxMessageBytes: MAX_MESSAGE_BYTES`. Changes the spec
   (Approaches considered, Research, Decision 2).
4. **M3: the skeleton adds 49,616 B to the release binary; only `peroun-agents` enters the lock.**
   No other crate is new (`dunce` 1.0.5, `tempfile` 3.27.0, `serde`, `serde_json` were in the lock
   already); `cargo deny check` passes. No change.
5. **E1: the table keeps seven rows; `goose acp` moves to Plan 6b.** With no client
   capabilities and no configuration, `goose acp` 1.63.0 answers `session/new` with `-32603`
   "Internal error" ("Failed to resolve provider and model: Configuration value not found:
   GOOSE_PROVIDER") on both systems, not the protocol's sign-in error, so Section 10's rule fails:
   Peroun would end the session with an error and never show the sign-in card. Its sign-in method
   only says to run `goose configure` in a terminal. The owner can still add it as a custom agent
   once configured. Every other row passes the rule. Changes the spec (Research, Section 1,
   Decision 6, Plan 6b), the plan (P6-T07) and P6-T07.
6. **E1: `kimi acp` is the npm program, licence MIT.** The `uv` package of the Research table
   (1.52.0, 2026-09-22, its newest) is archived by its makers: it prints a notice that it is no
   longer maintained on standard output and never answers `initialize`. Its successor, installed
   with `npm`, answers as `kimi acp` with protocol version 1 and asks to sign in. The row's hint
   becomes `npm` and its licence MIT. Changes the spec (Research, Decision 6) and P6-T07.
7. **E1: the pins.** The newest releases at least 14 days old on 2026-12-26 (on or before
   2026-12-12): `codex-acp` 2.14.1 (now published under the protocol's own scope), `gemini` 0.73.0,
   `copilot` 1.0.125, `opencode` 1.19.6, `qwen` 0.29.10 (released 2026-12-12; the spec had 0.29.9),
   `vibe-acp` 3.2.3 (2026-12-11; 3.2.9 is current) and `kimi` 2.10.0 (2026-12-10). Every row's
   arguments stand: `qwen` takes `--acp` (the older `--experimental-acp` is not needed),
   `copilot` takes `--acp --stdio`. Changes the spec (Research) and P6-T07.
8. **E1: the sign-in error is any `-32000` answer to `session/new`, `load` or `resume`.** The
   messages differ by program and two say nothing of authentication: "Authentication required"
   (`codex-acp`, `copilot`, `kimi`), "Authentication required: Use /auth to sign in or configure a
   model first." with the methods in `data` (`qwen`), "<provider> API key is missing or not
   configured." (`gemini`) and "Sign in to <provider> to continue." (`vibe-acp`). The backend reads
   the code alone. Changes the spec (Section 7) and P6-T05.
9. **E1: a sign-in method that runs in a terminal carries `terminal: true` and has no "Sign in"
   button.** Four rows offer only such a method: `kimi` (`type: "terminal"` with `args`),
   `copilot` (`_meta["terminal-auth"]` with a command), `qwen` (`_meta.type: "terminal"`) and, by
   its description, `goose`. `authenticate` with it cannot finish without a terminal (Plan 6b), so
   `AuthMethod` gains `terminal: boolean`, true when the method's `type` is `"terminal"`, its
   `_meta` holds `terminal-auth`, or its `_meta.type` is `"terminal"`; the sign-in card shows such a
   method's name and description without a button, beside the line about the agent's own command.
   Changes the spec (Section 7, Interfaces), P6-T02, P6-T05 and P6-T11.
10. **E3: the tool card gets a title fallback, no empty diff, and the note.** In the test DOM,
    `Read`, `Edit`, `Write` and `MultiEdit` show the file link, `Edit`, `Write` and `MultiEdit`
    their diffs, `Run` its command; a `Tool` (or `Search`, `Fetch`…) with only `title` shows no
    summary at all, an `Edit` whose diff was left out draws an empty diff, and the title's notes
    (" (and 1 other file)", " (diff too large to show)") never show, because the summary prefers
    `file_path`. So P6-T04 also puts the note, without its parentheses, in the input's `note`, and
    P6-T11's card falls back to `title` for the summary, draws a diff only for an `Edit` with a
    string `old_string` or `new_string` and a `Write` with a string `content`, and shows `note` in
    parentheses after the summary. Measured: 50 B of initial JS, within P6-T11's share. Changes
    the spec (Section 4), P6-T04 and P6-T11.
11. **E4: a replay sends no text deltas, and a passed budget stays passed for its period.** On
    `session/load` the backend sends each run of agent or thought chunks as one `assistantMessage`
    and no `textDelta`, as it already sends user chunks: 10,000 replayed updates then make 2,501
    events instead of 11,001, and the host's 2,000-event history keeps 2,000 of them, where with
    deltas it kept the last 2,000 of 11,001, most of them deltas. Once a period's events pass
    `MAX_PERIOD_EVENT_BYTES` or `MAX_PERIOD_EVENTS`, every later bulk event of the period is
    counted, not sent, however small, so a tool result never arrives for a call that was dropped
    (179 did without it). `MAX_PERIOD_EVENT_BYTES` and `MAX_ACP_HISTORY_BYTES` stand: a replay of
    200 calls with 3 MiB diffs sent 63 MiB and `ready` in under a second, and the host kept all of
    it. Changes the spec (Section 4, Limits) and P6-T04.
12. **E4: `MAX_PERIOD_TOOL_STATE_BYTES` stands at 32 MiB, against the letter of the pre-set
    rule.** The scratch sidecar's peak resident memory in the 3 MiB replay was 304 to 313 MiB on
    macOS, 2.05 to 2.12 times `MAX_SESSION_KEPT_BYTES` (148.25 MiB), and 227 MiB in the Linux
    container; but the open calls' state there never passed 3 MiB and the heap in use peaked at
    87 to 116 MiB: the peak is the garbage of decoding 600 MiB of 3 MiB lines, which the state
    budget does not hold. The turn with 2,000 open 1 MiB calls, which the state budget does bound,
    peaked at 229 MiB with 32 MiB and 246 MiB with 16 MiB, so lowering it changes nothing measured;
    a lower bound would also fall further under the same peak. The owner reviews this departure.
    No change.
13. **E5 and E6: no change; two records.** A child in a group of its own outlives every stop step
    on both systems (Decision 15's known limit). `codex-acp`'s own `git` children, and on Linux its
    `node`, outlive the end of its input until the group's `SIGTERM`, which ends them, so the group
    stop is needed and suffices; every other row exits at the end of its input and leaves nothing.
    After the sidecar is killed an agent that ignores the end of its input lives on until the host
    ends its group, which took 330 ms with the recorded list.
14. **E9: the capture reads `env -0`, and the probe's output limit grows.** A scratch probe that
    prints `env -0` between markers before the existing output finds `PEROUN_PROBE_VAR` and the
    value with a newline whole (a line inside it that looks like `NAME=…` makes no variable),
    drops `CLAUDECODE`, keeps the limits all or nothing (2,001 variables or a value of 1 MiB give
    none), and the fake agent started with it sees the variable; it costs 0.1 ms over reading `PATH`
    alone with a small profile. The probe's output is read only up to 65,536 B today, and a
    full environment past that would lose the `PATH` marker as well, so P6-T08 reads up to
    `MAX_LOGIN_ENV_BYTES` + 65,536 B. On Linux a single variable over 131,072 B makes the
    probe's `exec` fail (`E2BIG`), so the whole login shell is unread and Peroun keeps the app's
    environment, as for any failed probe (a known limit). Changes the spec (Section 2) and P6-T08.
15. **E2: Section 2's Windows rule holds.** On the Windows runner (`ci/p6-s1-d3ed68d`) every
    expected answer held: a `.cmd` cannot be spawned without a shell, a shim answers through
    `cmd.exe` with a spaced argument and `taskkill /T /F` ends its tree, and the lookup prefers
    the `.cmd`. The found path carries `PATHEXT`'s case (`fake-agent.CMD`), which Windows paths
    ignore; P6-T03 compares such paths without case. No change to the spec.

## Measurements

### M1: chunks and room

Sizes are `zlib` gzip level 9 of the files on disk, as `cargo xtask check`'s budget gate reads
them; "initial" is what `index.html` references. The scratch branch applies P6-T02's planned
graph to 0.8.0's sources (the UI sources of this branch equal `v0.8.0`): `AgentSettingsSlot` in
`SettingsView` after the language servers' slot, `AgentPlanSlot` and `SignInSlot` in
`MessageList` for two new item kinds, `AgentOptionsSlot` in the composer beside the model menu,
`ListedSessionSlot` in the workspace's transcript pane; each slot a `lazy` import in `Suspense`
with a "Loading…" status; the five placeholders return `null` and import `agents/agentsApi.ts`
(the seven lazy-only wrappers); the new types and event kinds in `agent-types.ts`; `SessionRow`'s
three fields, `AgentInfo`, `AgentList`, `HistoryReport` and the five wrappers in `api.ts`.

| Build | Initial JS | Initial CSS | Change |
| --- | --- | --- | --- |
| 0.8.0 (this branch, UI sources equal to `v0.8.0`) | 172,720 B | 9,523 B | 1,360 B under the gate |
| P6-T02's graph on 0.8.0 | 173,127 B | 9,523 B | +407 B |
| 0.8.0 with `PlanCard` lazy | 172,578 B | 9,523 B | −142 B |
| 0.8.0 with `PlanCard` and `HooksItem` lazy | 172,344 B | 9,523 B | −376 B: ruling 1 |
| and P6-T02's graph | 172,729 B | 9,523 B | +385 B (guidance 0.5 KiB): ruling 2 |
| and the five wrappers called from initial code | 172,824 B | 9,523 B | +95 B more |

The candidates came from a byte attribution of 0.8.0's initial chunk through its source map
(`attribute.mjs`; minified bytes per source): `Workspace.tsx` 18,640, `store.ts` 12,205,
`Composer.tsx` 10,864, `SessionSidebar.tsx` 7,054, `reducer.ts` 5,005, `ChatView.tsx` 4,280,
`tabDrag.ts` 3,356, `MessageList.tsx` 3,139, `ToolCard.tsx` 2,592, `EmptyState.tsx` 2,197,
`PermissionCard.tsx` 2,122, `MessageActions.tsx` 1,612, `HooksItem.tsx` 1,397, `PlanCard.tsx`
1,184. The two chosen render only for items a session shows rarely (a plan to approve, a hook's
output) and have a lazy sibling already (`QuestionCard`); the larger parts are on the first paint
or behind interactions that would wait on a load.

New chunks of the final build (P6-T02's graph on the moved 0.8.0), bytes gzip -9:

| Chunk | Size | Budget |
| --- | --- | --- |
| `AgentSettings` | 97 | 4 KiB |
| `AgentPlan` | 97 | 2 KiB |
| `SignInCard` | 97 | 2 KiB |
| `AgentOptions` | 97 | 3 KiB |
| `ListedSession` | 97 | 2 KiB |
| `agentsApi` (the lazy-only wrappers, split out by the bundler) | 48 | `agentsShared` 2 KiB: ruling 2 |
| `PlanCard` (moved) | 599 | 2 KiB: ruling 1 |
| `HooksItem` (moved) | 628 | 2 KiB: ruling 1 |
| `SettingsView` (was 2,799) | 2,855 | 3 KiB |
| `NewSessionDialog` (unchanged until P6-T10) | 2,248 | 3 KiB |

Every other emitted JavaScript file is 0.8.0's with a size within 20 B of it (the renamed imports
move the minifier's names). Every emitted JavaScript file of the final build:

| File | Gzip -9 (B) | Loads |
| --- | --- | --- |
| `pdf.worker.min-[hash].mjs` | 378377 | lazy |
| `index-[hash].js` | 172729 | initial |
| `pdfLibrary-[hash].js` | 131570 | lazy |
| `editorLibrary-[hash].js` | 120715 | lazy |
| `pdf-decoders/openjpeg_nowasm_fallback.js` | 89512 | lazy |
| `xterm-[hash].js` | 81495 | lazy |
| `docxLibrary-[hash].js` | 48190 | lazy |
| `pdf-decoders/jbig2_nowasm_fallback.js` | 41678 | lazy |
| `codeTokens-[hash].js` | 28702 | lazy |
| `ExtensionsView-[hash].js` | 19569 | lazy |
| `EditorView-[hash].js` | 12072 | lazy |
| `editorLanguage-[hash].js` | 6042 | lazy |
| `CodeView-[hash].js` | 5357 | lazy |
| `ExplorerPanel-[hash].js` | 5179 | lazy |
| `TableView-[hash].js` | 4812 | lazy |
| `ViewerView-[hash].js` | 4305 | lazy |
| `PdfView-[hash].js` | 4275 | lazy |
| `ChangesView-[hash].js` | 3114 | lazy |
| `SettingsView-[hash].js` | 2854 | lazy |
| `viewerShared-[hash].js` | 2384 | lazy |
| `NewSessionDialog-[hash].js` | 2246 | lazy |
| `SearchPanel-[hash].js` | 2166 | lazy |
| `ProfileForm-[hash].js` | 2136 | lazy |
| `ImageView-[hash].js` | 2110 | lazy |
| `DocxView-[hash].js` | 2053 | lazy |
| `TasksPanel-[hash].js` | 1968 | lazy |
| `QuickOpen-[hash].js` | 1865 | lazy |
| `SessionMenu-[hash].js` | 1829 | lazy |
| `attaching-[hash].js` | 1568 | lazy |
| `NotebookView-[hash].js` | 1556 | lazy |
| `dropping-[hash].js` | 1404 | lazy |
| `PptxView-[hash].js` | 1272 | lazy |
| `DiffView-[hash].js` | 1184 | lazy |
| `editorShared-[hash].js` | 1050 | lazy |
| `QueueList-[hash].js` | 1014 | lazy |
| `TranscriptView-[hash].js` | 987 | lazy |
| `QuestionCard-[hash].js` | 970 | lazy |
| `MarkdownView-[hash].js` | 965 | lazy |
| `viewerShared-[hash].js` | 945 | lazy |
| `UnsavedDialog-[hash].js` | 895 | lazy |
| `library-[hash].js` | 877 | lazy |
| `dirty-[hash].js` | 850 | lazy |
| `viewerShared-[hash].js` | 845 | lazy |
| `edits-[hash].js` | 833 | lazy |
| `LanguageSettings-[hash].js` | 820 | lazy |
| `closedTabs-[hash].js` | 743 | lazy |
| `terminalAttach-[hash].js` | 697 | lazy |
| `sessionMeta-[hash].js` | 683 | lazy |
| `viewerShared-[hash].js` | 657 | lazy |
| `HooksItem-[hash].js` | 628 | lazy |
| `PlanCard-[hash].js` | 599 | lazy |
| `HtmlView-[hash].js` | 578 | lazy |
| `viewerShared-[hash].js` | 549 | lazy |
| `notify-[hash].js` | 541 | lazy |
| `editorShared-[hash].js` | 520 | lazy |
| `ImagePreview-[hash].js` | 511 | lazy |
| `viewerShared-[hash].js` | 500 | lazy |
| `addon-fit-[hash].js` | 494 | lazy |
| `viewerShared-[hash].js` | 474 | lazy |
| `useModal-[hash].js` | 471 | lazy |
| `wordDiff-[hash].js` | 390 | lazy |
| `field-[hash].js` | 281 | lazy |
| `dist-js-[hash].js` | 162 | lazy |
| `AgentOptions-[hash].js` | 97 | lazy |
| `AgentPlan-[hash].js` | 97 | lazy |
| `AgentSettings-[hash].js` | 97 | lazy |
| `ListedSession-[hash].js` | 97 | lazy |
| `SignInCard-[hash].js` | 97 | lazy |
| `agentsApi-[hash].js` | 48 | lazy |

### M2: the protocol library

`@agentclientprotocol/sdk` 2.15.0 (2026-12-11; Apache-2.0; 2.16.1 is current) and `zod` 4.6.7
(2026-10-12; MIT), installed with `npm install --ignore-scripts -E` into `/tmp/peroun-p6/m2`.

| Measure | Result |
| --- | --- |
| Unpacked | 5,550,982 B in 181 files (the registry's figures; 5.7 MiB on disk); `zod` 6,148,944 B |
| Peers | `zod` `^3.25.76 \|\| ^4.0.0`; `@modelcontextprotocol/server` `^2.4.0`, optional |
| Entry points | 15 exports: stable v1 (`.`), `./unstable`, the v2 preview, and experimental HTTP, WebSocket, server and MCP entries |
| Client side in a scratch `node` bundle (`client`, `methods`, the newline stream and `RequestError` from `.`; Rolldown 1.5.1, minified, ESM) | 146,868 B, 37,945 B gzip -9; `zod`'s schemas are inside (an object schema of `zod` alone bundles to 81,129 B) |
| Does the stdio stream bound a line? | Yes. The newline stream (`output`, `input`, `{ maxMessageBytes }`) keeps a line buffer that throws `MessageTooLargeError` before it grows past the limit; `DEFAULT_MAX_MESSAGE_BYTES` is 33,554,432 |
| 64 MiB with no newline, default limit | fails after 33 MiB was fed; peak resident memory 134,000 KiB, 67,456 KiB above its start with the library loaded (66,544 KiB; bare `node` 42,480 KiB) |
| 64 MiB with no newline, `maxMessageBytes: 8388608` | fails after 9 MiB; peak 84,704 KiB, 18,256 KiB above its start |

The buffer doubles up to the limit, so the peak is about twice the limit; Peroun's own reader
(spec Section 3) keeps one partial line counted before it is kept. Ruling 3.

### M3: binary growth

`cargo build --release -p peroun --features tauri/custom-protocol` on the scratch branch, with
M1's final interface build embedded in both, first as 0.8.0's Rust, then with
`crates/peroun-agents` as P6-T02 adds it (`serde` with `derive`, `serde_json`, `tempfile` 3,
`dunce` 1, `peroun-paths` and `peroun-cli` by path; the settings' types with their serde derives, a
read and an atomic write of `agents.json`, `canonical` through `dunce`, `has_hidden` through the
now public `is_invisible_format`, an empty `rows()`, and `resolve` through a `find_program` moved
into `peroun-paths`), by path in the app, every function kept alive by `std::hint::black_box` in
`run()`. Only file sizes were read.

| Build | `target/release/peroun` | Change |
| --- | --- | --- |
| as 0.8.0 | 14,160,976 B | — |
| with `peroun-agents` | 14,210,592 B | +49,616 B (+48.5 KiB) |

New in `Cargo.lock`: `peroun-agents` only. `dunce` 1.0.5, `tempfile` 3.27.0, `serde` and
`serde_json` were there already. `cargo deny check`: advisories, bans, licences and sources ok.
The host's pid guard needs no new crate; its feature flags are P6-T02's to pick from the lock.

## Results

| Check | macOS 26.7.3 arm64 | Linux container (Debian 12, aarch64) | Evidence |
| --- | --- | --- | --- |
| E1 agent rows | 7 of 8 rows answer `initialize` with protocol version 1 and `session/new` answers or asks to sign in; `goose` fails; the archived `uv` `kimi` never answers | the same | the agent rows table; `probe-client.mjs` |
| E2 Windows shims | — | — | passed on the Windows runner; path case follows `PATHEXT` (ruling 15) |
| E3 tool cards | — | test DOM (jsdom 26.1.0): no summary for title-only cards, an empty diff for a left-out one, notes never shown | ruling 10; `probe-e3.test.tsx` |
| E4 a long replay | `ready` in 0.09 to 0.96 s; peak 304 to 313 MiB | `ready` in 1.2 s; peak 227 MiB | rulings 11, 12; `e4/` |
| E5 process trees | a new group's child survives; `codex-acp`'s `git` survives the end of input until the group stop | the same, and its `node` | ruling 13; `e5.mjs` |
| E6 a sidecar crash | the agent that reads its input exits; the other lives until the host ends it; 320 ms | 329 ms | ruling 13; `e6/` |
| E7 listed rows | replace 5,000: 135 ms; folder query 0.34 ms; title search 0.37 ms (3.0 ms for 5,000 matches) | — | `crates/peroun-index/tests/e7_probe.rs` in the scratch tree |
| E8 real-app rows | P2-T16 | P2-T16 | the rows added to P2-T16 |
| E9 login environment | — | found, newline kept, nested variable dropped, limits all or nothing, agent sees it; +0.1 ms | ruling 14; `e9-linux.sh` |

### E1: agent rows

`probe-client.mjs` starts the program with the row's arguments, its working folder an empty
`/tmp/peroun-p6/<row>/work/alpha`, `HOME`, the four `XDG_*` folders, `APPDATA`, `LOCALAPPDATA`,
`USERPROFILE` and `TMPDIR` under `/tmp/peroun-p6/<row>`, a `PATH` of the row's own folders and the
system's, `DO_NOT_TRACK=1`, `NO_UPDATE_NOTIFIER=1` and the row's own opt-outs (below). It sends
`initialize` with `clientCapabilities: {}`, then `session/new` with the folder and no MCP
servers, waits 3 s for updates, answers every request from the agent "method not found", closes
the program's input and waits 5 s. It samples the process group's resident memory and sockets
(`lsof -i` on macOS; the group's socket inodes matched to `/proc/net/*` in the container) every
250 ms. No prompt was sent. Each row's folder was deleted after its row; the container held its
own copies. Licences are the files in the installed packages (`goose` and `kimi`'s archived
package: the repository's); every program's protocol mode is the one its makers document, and
each answered at that command.

| Command | Version | Licence | Terms read | Install command (probe) | Protocol | Capabilities | Sign-in | Modes and options | End of input | Ruling |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `codex-acp` | 2.14.1 | Apache-2.0 (the adapter's `LICENSE`) | the service's own terms through its login or key; nothing restricts running it from another program | `npm install --prefix /tmp/peroun-p6/codex -E @agentclientprotocol/codex-acp@2.14.1` | 1 | load, images; sessions list, resume, close, delete, fork and more; MCP over HTTP | `-32000` "Authentication required"; methods `api-key`, `chat-gpt` | none (no session) | exits; its `git` children stay until the group stop | kept |
| `gemini --acp` | 0.73.0 | Apache-2.0 | the service's own terms; usage statistics off in its settings | `npm install --prefix /tmp/peroun-p6/gemini -E @google/gemini-cli@0.73.0` | 1 | load, images; sessions close only (no list); MCP | `-32000` "<provider> API key is missing or not configured."; four methods | none (no session) | exits | kept |
| `copilot --acp --stdio` | 1.0.125 | proprietary: its `LICENSE.md` grants installing and running copies, forbids modifying, and allows redistribution only inside a larger application (Peroun does not redistribute it) | its licence's section 8: the service's terms of service and its own terms | `npm install --prefix /tmp/peroun-p6/copilot -E @github/copilot@1.0.125` | 1 | load, images; sessions list, close; MCP | `-32000` "Authentication required"; one terminal method (`copilot login`) | none (no session) | exits | kept |
| `opencode acp` | 1.19.6 | MIT | its own service's terms only when signing in | `npm install --prefix /tmp/peroun-p6/opencode -E opencode-ai@1.19.6` | 1 | load, images; sessions list, resume, close, fork; MCP | none needed: `session/new` answers; method `opencode-login` offered | `select` options `model` (12 values, category `model`) and `mode` (2 values, category `mode`); 3 commands | exits | kept; it listens on `127.0.0.1:4096` (a P2-T16 row) |
| `goose acp` | 1.63.0 | Apache-2.0 (the repository) | the provider's terms the owner configures | `curl -fsSL -o download_cli.sh https://github.com/aaif-goose/goose/releases/download/v1.63.0/download_cli.sh` then `HOME=/tmp/peroun-p6/goose/home GOOSE_VERSION=v1.63.0 GOOSE_BIN_DIR=/tmp/peroun-p6/goose/bin CONFIGURE=false bash download_cli.sh` | 1 | load, images; sessions list, delete, close; MCP | `session/new` answers `-32603` "Internal error" until `goose configure` has run; method `goose-provider` (a terminal command) | none | exits | Plan 6b (ruling 5) |
| `qwen --acp` | 0.29.10 | Apache-2.0 (the package's `LICENSE`) | the provider's terms the owner configures | `npm install --prefix /tmp/peroun-p6/qwen -E @qwen-code/qwen-code@0.29.10` | 1 | load, images; sessions list, resume; MCP | `-32000` "Authentication required: Use /auth to sign in or configure a model first."; one terminal method | none (no session) | exits | kept |
| `vibe-acp` | 3.2.3 | Apache-2.0 (the wheel's `LICENSE`) | the service's terms through its account | `HOME=/tmp/peroun-p6/vibe/home UV_TOOL_DIR=/tmp/peroun-p6/vibe/tools UV_TOOL_BIN_DIR=/tmp/peroun-p6/vibe/bin UV_CACHE_DIR=/tmp/peroun-p6/vibe/uv-cache UV_PYTHON_INSTALL_DIR=/tmp/peroun-p6/vibe/python uv tool install --no-config mistral-vibe==3.2.3` | 1 | load, images; sessions list, delete, fork, resume, close; MCP | `-32000` "Sign in to <provider> to continue."; method `browser-auth` | none (no session) | exits | kept |
| `kimi acp` (npm) | 2.10.0 | MIT (the package's `LICENSE`) | the service's terms through its login | `npm install --prefix /tmp/peroun-p6/kimicode -E @moonshot-ai/kimi-code@2.10.0` | 1 | load, images; sessions list, resume, close, delete, fork; MCP | `-32000` "Authentication required"; one terminal method (`type: "terminal"`) | none (no session) | exits | kept, with the `npm` hint (ruling 6) |
| `kimi acp` (uv) | 1.52.0 | Apache-2.0 (the archived repository; the wheel has none) | — | `uv tool install --no-config kimi-cli==1.52.0` (folders as for `vibe-acp`) | none: never answers | — | — | — | exits after printing "kimi-cli is no longer maintained…" on standard output | replaced by the npm program (ruling 6) |

Per system (macOS / Linux): time to `initialize`, peak resident memory of the group, and the
network reached at start with the opt-outs set.

| Command | `initialize` | Memory | Network at start | Opt-outs set |
| --- | --- | --- | --- | --- |
| `codex-acp` | 2,244 / 137 ms | 180 / 216 MiB | yes / yes: HTTPS to a code host from its `git` children | `CODEX_HOME` in the row's folder with `[analytics] enabled = false` |
| `gemini --acp` | 1,359 / 619 ms | 457 / 427 MiB | none / none | `privacy.usageStatisticsEnabled: false`, `telemetry.enabled: false`, `general.disableAutoUpdate: true` in the row's settings |
| `copilot --acp --stdio` | 4,612 / 780 ms | 318 / 338 MiB | none / none | `COPILOT_AUTO_UPDATE=false` |
| `opencode acp` | 451 / 397 ms | 678 / 546 MiB | yes / yes: HTTPS to a CDN; and a local server on `127.0.0.1:4096` | `OPENCODE_DISABLE_AUTOUPDATE=1` |
| `goose acp` | 2,390 / 6 ms | 158 / 140 MiB | yes / none: HTTPS to a CDN | `GOOSE_TELEMETRY_OFF=1`, `GOOSE_TELEMETRY_ENABLED=false` |
| `qwen --acp` | 1,254 / 622 ms | 397 / 357 MiB | none / none | `QWEN_USAGE_STATISTICS_ENABLED=false`, `QWEN_CODE_SKIP_UPDATE_CHECK_ONCE=1`, the same settings as `gemini` |
| `vibe-acp` | 6,998 / 2,482 ms | 249 / 213 MiB | none / none | `VIBE_ENABLE_TELEMETRY=false` |
| `kimi acp` (npm) | 1,338 / 851 ms | 448 / 457 MiB | none / none | `KIMI_DISABLE_TELEMETRY=1`, `KIMI_CODE_NO_AUTO_UPDATE=1` |

No program wrote anything but protocol messages to standard output except the archived `kimi`;
none sent a request to the client (none asked for files, though `gemini` is known to when the
client offers them); none sent `available_commands_update` without a session, and `opencode` sent
it with 3 commands. No program sent `models` (the unstable field): the only session that opened,
`opencode`'s, carries its model as a configuration option, and its mode menu comes from the
`mode` option (Decision 52's path).

### E2: Windows shims

Committed as tests that run in the normal gate on Windows only, for the controller's CI run:
`sidecar/tests/windows-shims-probe.test.ts` (`spawn` of a `.cmd` without a shell throws `EINVAL`;
a `.cmd` shim made by the test in a folder whose name holds a space, started through
`<system root>\System32\cmd.exe /d /s /c ""<shim>" "<scenario>""` with
`windowsVerbatimArguments` and `windowsHide`, answers `initialize`; `taskkill /PID <pid> /T /F`
ends the shim's `node` child; the plain path answers, and the run prints whether the `\\?\` form
does) and `crates/peroun-lsp/tests/windows_lookup_probe.rs` (with `pathext`
`.COM;.EXE;.BAT;.CMD`, the `.cmd` wins over the `.ps1` and npm's bare shell shim; a `.ps1` alone
is never found; a bare shim beside a `.ps1` is found, and Section 2's rule then refuses it). Each
prints `probe:` lines. Results (`ci/p6-s1-d3ed68d`, Windows job passed): every assertion held;
the found `.cmd` path carries `PATHEXT`'s case. The `\\?\` form's answer is printed in the job
log only, which needs a signed-in browser; P6-T03 keeps the plain path.

### E3: tool cards from mapped inputs

`ToolCard` in the test DOM with the inputs of Section 4 (`spike/p6/probe-e3.test.tsx`, run in
the scratch tree with `resolvePath` mocked to answer every path):

| Input | Summary | File link | Diffs | With ruling 10 |
| --- | --- | --- | --- | --- |
| `Read` with `title`, `kind`, `file_path` | the path | yes | 0 | unchanged |
| `Edit` with `old_string`, `new_string` | the path | yes | 1 | unchanged |
| `Write` with `content` | the path | yes | 1, numbered | unchanged |
| `MultiEdit` with two `edits` (one without old text) and the title note "(and 1 other file)" | the path; the note not shown | yes | 2 | the note shown after the path |
| `Run` with `command` | the command | no | 0 | unchanged |
| `Tool` (and `Search`) with only `title` | empty | no | 0 | the title |
| `Edit` whose diff was left out (" (diff too large to show)") | the path; the note not shown | yes | 1, empty | no diff; the note shown |

### E4: a long replay

A scratch of the backend's reading, mapping and budgets (`spike/p6/e4/sidecar.mjs`, the spec's
Limits values) between an agent and a scratch of the host (`e4/host.mjs`: a 16 MiB line limit,
a history of 2,000 events and 64 MiB, oldest dropped first), each its own `node` process. Replay
A is the fake agent's `history` of 10,000 updates (500 groups of a user chunk, 16 agent chunks, a
read tool call, its result and a closing chunk; made by `e4/make-a.mjs`); B and C come from
`e4/bulk-agent.mjs`, which writes generated updates with back pressure (a scenario file that size
would not parse).

| Run | `ready` (or turn end) | Events sent | Bytes sent | Largest event | History kept (what a reloaded webview gets) | Sidecar peak | Heap in use |
| --- | --- | --- | --- | --- | --- | --- | --- |
| A, chunks as deltas | 105 ms | 11,001 (8,500 `textDelta`) | 4,271,144 B | 3,539 B | 2,000 events, 777,937 B | 55 MiB | 5 MiB |
| A, runs only (ruling 11) | 92 ms | 2,501 | 2,135,514 B | 3,539 B | 2,000 events, 1,711,958 B | 54 MiB | 5 MiB |
| B, 200 calls with 3 MiB diffs, budget not sticky | 651 ms | 223 (21 calls, 200 results) | 66,079,460 B | 3,145,948 B | 223 events, 66,079,460 B | 314 MiB | 100 MiB |
| B, sticky (ruling 11), three runs | 539 to 960 ms | 44 (21 calls, 21 results, the notice, `ready`) | 66,066,472 B | 3,145,948 B | 44 events, 66,066,472 B | 304 to 313 MiB | 87 to 116 MiB |
| B in the Linux container | 1,187 ms | 44 | 66,066,473 B | 3,145,948 B | 44 events | 227 MiB | 80 MiB |
| C, a turn of 2,000 open calls with 1 MiB diffs | 1,463 ms | 2,002 | 33,934,760 B | 1,048,778 B | 2,000 events, 32,885,961 B | 229 MiB | 62 MiB |
| C with a 16 MiB state budget | 2,461 ms | 2,002 | — | 1,048,778 B | 2,000 events, 16,108,505 B | 246 MiB | 55 MiB |

In C the state budget kept the diffs of the first 32 calls (16 with 16 MiB) and left the rest
out as too large; no event came near the core's 16 MiB line limit. Rulings 11 and 12.

### E5: process trees (Unix)

`spike/p6/e5.mjs` starts the program as its group's leader, sends `initialize` and
`session/new`, records every descendant, then takes the stop steps 0.5 to 1 s apart:
`session/close` (only `opencode` and the fake agent had a session that offers it), end of input,
`SIGTERM` to the group, `SIGKILL` to the group. What was left after each step, the same on macOS
and in the container except where noted:

| Program | After `session/close` | After end of input | After `SIGTERM` | After `SIGKILL` |
| --- | --- | --- | --- | --- |
| fake agent, `child: true` | agent and child | the child (in the group) | nothing | nothing |
| fake agent, `child: "newGroup"` | agent and child | the child (own group) | the child | the child |
| fake agent, `ignoreTerm` and `ignoreEof` | the agent | the agent | the agent | nothing |
| `codex-acp` | (no session) | its `node`, three `git` and a `git-remote-https` (macOS); its `node` (Linux) | nothing | nothing |
| every other row | (no session; `opencode`: answered, still running) | nothing | nothing | nothing |

### E6: a sidecar crash

`spike/p6/e6/`: a scratch sidecar starts two fake agents in groups of their own (one with
`log`, one with `ignoreEof`) and reports each pid and start time; the scratch host kills it with
`SIGKILL`, waits 300 ms, then ends each recorded group whose pid still has a process started
within the tolerance of the recorded time. The first agent saw its input close and exited by
itself; the `ignoreEof` one lived until the host ended its group: both gone 320 ms (macOS) and
329 ms (container) after the kill, 300 ms of it the wait. `ps` reports start times in whole
seconds, so the guard must read the system's own start time, as P6-T08 already specifies.

### E7: listed rows at scale

A scratch `replace_listed` in the scratch tree's `Store` (delete the agent's listed rows and
their title documents, insert 5,000 with their titles, one transaction) and a timing test in
release mode on an index file holding 2,000 synthetic default-agent sessions in 20 folders:
replacing 5,000 rows over 50 folders takes 135 ms (median of 5; at most 142 ms); the sidebar's
list by folder (200 rows) 0.34 ms, with the agent filter 0.07 ms; a title search matching one
row 0.37 ms and one matching all 5,000 (50 shown) 3.0 ms. The refresh holds the write
transaction for that 135 ms. No change.

### E8: real-app rows

Added to P2-T16 under "Other providers probe (P6-S1)": the consent dialog's wording, focus and
keys on the three systems; the custom agent dialog; the program file dialog; a real turn by the
owner with each installed table program on the owner's accounts; a `.cmd` agent on Windows; an
agent that needs a variable exported only in the shell profile, with Peroun started from a file
manager or a desktop launcher; two `opencode acp` sessions at once.

### E9: the login environment

`spike/p6/e9-linux.sh` builds the scratch tree's `peroun-paths` in the container with a probe
that prints `env -0` between markers before the existing output, a parser with the limits of
P6-T02, and an output limit of 4 MiB, and runs it ten times with `HOME` holding a synthetic
`.bash_profile`:

| Profile | Variables kept | Checks | Median probe |
| --- | --- | --- | --- |
| `PEROUN_PROBE_VAR`, a value with two newlines and a `FAKE_INJECT=1` line, `CLAUDECODE=1` | 11 (612 B) | the variable found; the value whole; no `FAKE_INJECT`; `CLAUDECODE` dropped; the fake agent started with the environment logs the variable | 1.3 ms (`PATH` alone: 1.2 ms) |
| 2,001 exported variables | none (all or nothing) | `PATH` still read | 9.8 ms |
| 1,990 exported variables | 1,997 | — | 9.8 ms |
| one value of 1 MiB | none, and no `PATH` either: `exec /bin/sh` fails with `E2BIG` (a single variable is limited to 131,072 B on Linux) | the app's own environment is kept | 4.2 ms |

Ruling 14.
