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
  scratch tree `spike/p6/scratch-move` (M1's move on 0.8.0 alone), the size script `measure.mjs`,
  the byte attribution script `attribute.mjs`, the pin script `pin.mjs` and `pypin.mjs`, the
  scenario runner `try.mjs`, the probe client `probe-client.mjs` and the check scripts named in each
  row. Installed programs lived in `/tmp/peroun-p6/<row>` and were deleted after their row.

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
