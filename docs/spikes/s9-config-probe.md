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
