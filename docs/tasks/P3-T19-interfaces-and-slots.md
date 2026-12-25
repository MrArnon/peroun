---
id: P3-T19
title: "Interfaces and slots"
plan: plan-3c-composer-and-sessions
status: done
depends_on: [P3-S2, P3-T18]
test_commit: 509d9b27945c8de3d3e50a2b6563a67a8b91e0b0
feat_commit: 440594a3237e68c5deb45a550a41bb2d99e07297
---

# P3-T19: Interfaces and slots

Lane 0, after P3-S2 and after 0.5.1. Every interface of Plan 3c lands here as types, stubs,
registrations and slots, so the nine lanes never edit a shared file. It adds no feature: every
new command answers the fixed error `"Not available yet"` until its lane replaces the stub, and
the UI shows nothing new except the send button while the agent works.

After this task, `app/ui/src/{api,agent-types}.ts`, `app/src-tauri/src/lib.rs` and
`app/ui/src/chat/outgoing.ts` are frozen: a lane that needs a change there reports it, and the
orchestrator makes it on `main`.

## Files

- Modify: `sidecar/src/protocol.ts`, `sidecar/src/backend.ts`, `app/ui/src/agent-types.ts`,
  `app/ui/src/api.ts`, `app/ui/src/chat/reducer.ts` (types only), `app/ui/src/chat/Composer.tsx`,
  `app/ui/src/chat/ChatView.tsx`, `app/ui/src/SessionSidebar.tsx` (the prop type only),
  `app/src-tauri/src/lib.rs`, `app/src-tauri/src/ipc.rs`, `xtask/src/budget.rs`,
  `xtask/src/check.rs`
- Create: `app/ui/src/chat/outgoing.ts`, `app/ui/src/chat/glyphs.tsx`,
  `app/ui/src/changes/{types.ts,ChangesSlot.tsx,ChangesView.tsx,touched.ts}` (placeholders),
  `app/ui/lazy-chunks.d/ExtensionsView.json`, `app/src-tauri/src/agent/answers.rs`,
  `app/src-tauri/src/{attachments,known_folder,files,changes,shell}.rs` (stubs)
- Tests: `xtask/tests/lazy_budgets_dir.rs`, `app/ui/tests/interfaces/api-wrappers.test.ts`,
  `app/ui/tests/interfaces/composer-contract.test.tsx`
- Changelog: none (nothing a user sees except the send button while running, which P3-T31
  describes)

## Behaviour

- **Lazy chunk budgets from a folder.** `cargo xtask check` reads every
  `app/ui/lazy-chunks.d/<ChunkName>.json` (`{ "kb": <number> }`) as a lazy chunk budget, in name
  order, replacing the `LAZY_BUDGETS_KB` constant. `ExtensionsView.json` holds `{ "kb": 30 }`. A
  file that does not parse, or whose `kb` is not a positive number, fails the check with its path.
  An empty or missing folder means no lazy budgets. Lanes add their own files.
- **Send while running.** The composer shows the send button and, while the agent works, the Stop
  button beside it; the send button's name is "Queue message" while running, "Send" otherwise.
  Enter sends in both cases. `onSend` receives an `OutgoingMessage`; until P3-T31, ChatView sends it
  at once even while running (the agent's own input stream takes it).
- **Message ids.** ChatView makes `crypto.randomUUID()` for every message and passes it to
  `agentPrompt`; the stubbed core ignores it until P3-T23.
- Everything else is types and stubs.

## Interfaces

### Sidecar, `sidecar/src/protocol.ts`

```ts
export type ImageMediaType = "image/png" | "image/jpeg" | "image/gif" | "image/webp";
export const IMAGE_MEDIA_TYPES: readonly ImageMediaType[];
export type PromptImage = { mediaType: ImageMediaType; data: string }; // base64, no prefix
export type PromptParams = { sessionKey: string; text: string; uuid?: string; images?: PromptImage[] };
// Method gains: "session/rewindFiles" | "session/fork" | "session/stopTask" | "session/backgroundTasks"
export type RewindResult = { canRewind: boolean; error: string | null; filesChanged: string[];
  insertions: number; deletions: number; skipped: number };
export type ForkResult = { agentSessionId: string | null };
export type TaskStatus =
  "pending" | "running" | "paused" | "completed" | "failed" | "stopped" | "killed";
export type TaskInfo = { taskId: string; status: TaskStatus; description: string;
  kind: "shell" | "subagent" | "other"; subagentType: string | null; toolUseId: string | null;
  backgrounded: boolean; lastToolName: string | null; summary: string | null;
  tokens: number | null; toolUses: number | null; durationMs: number | null };
// AgentEvent gains: | { kind: "task"; task: TaskInfo }
```

`sidecar/src/backend.ts`, `AgentSession`:

```ts
prompt(text: string, extra?: { uuid?: string; images?: PromptImage[] }): Promise<void>;
rewindFiles?(uuid: string, dryRun: boolean): Promise<RewindResult>;
fork?(uuid: string): Promise<ForkResult>;
stopTask?(taskId: string): Promise<void>;
backgroundTasks?(toolUseId?: string): Promise<boolean>;
```

The server's dispatch does not change here: the new methods answer "unknown method" until lane A.

### UI types, `app/ui/src/agent-types.ts`

`ImageMediaType`, `TaskStatus`, `TaskInfo` as above; `AgentEvent` gains `{ kind: "task"; task:
TaskInfo }`; and:

```ts
export type Attachment = { id: string; kind: "image" | "file" | "folder"; name: string;
  path: string | null; mediaType: ImageMediaType | null; bytes: number; width: number | null;
  height: number | null; previewDataUrl: string | null };
export type SentImage = { name: string; mediaType: ImageMediaType; bytes: number };
```

### UI API, `app/ui/src/api.ts`

```ts
// HostEntry's userPrompt gains: uuid?: string; images?: SentImage[]
export const agentPrompt: (key: string, text: string,
  opts?: { uuid?: string; attachments?: string[] }) => Promise<void>;
  // invoke("agent_prompt", { key, text, uuid: opts?.uuid ?? null, attachments: opts?.attachments ?? [] })
export const attachmentAddImage: (key: string, mediaType: string, dataBase64: string,
  name: string) => Promise<Attachment>;            // "attachment_add_image"
export const attachmentAddPaths: (key: string, paths: string[]) => Promise<Attachment[]>;
export const attachmentPick: (key: string) => Promise<Attachment[]>;
export const attachmentRemove: (key: string, id: string) => Promise<void>;
export type RewindAnswer = { outcome: "cancelled" } | { outcome: "unavailable"; reason: string }
  | { outcome: "rewound"; filesChanged: string[]; insertions: number; deletions: number;
      skipped: number };
export type ForkAnswer = { outcome: "cancelled" } | { outcome: "unavailable"; reason: string }
  | { outcome: "forked"; session: LiveSession; rewound: RewindAnswer | null };
export const agentRewindFiles: (key: string, uuid: string) => Promise<RewindAnswer>;
export const agentFork: (key: string, uuid: string, rewindFiles: boolean) => Promise<ForkAnswer>;
export const agentStopTask: (key: string, taskId: string) => Promise<void>;
export const agentBackgroundTasks: (key: string, toolUseId?: string) => Promise<boolean>;
  // invoke("agent_background_tasks", { key, toolUseId: toolUseId ?? null })
export type FileMatch = { path: string; kind: "file" | "folder" };
export type FileMatches = { files: FileMatch[]; truncated: boolean; repo: boolean };
export const workspaceFiles: (cwd: string, query: string, limit: number) => Promise<FileMatches>;
export type ChangeStatus =
  "added" | "modified" | "deleted" | "renamed" | "untracked" | "typeChanged";
export type ChangedFile = { path: string; oldPath: string | null; status: ChangeStatus;
  additions: number | null; deletions: number | null; binary: boolean };
export type ChangeList = { repo: boolean; files: ChangedFile[]; ignored: string[];
  truncated: boolean };
export type DiffLine = { op: " " | "-" | "+"; text: string; oldNo: number | null;
  newNo: number | null };
export type Hunk = { oldStart: number; oldLines: number; newStart: number; newLines: number;
  header: string; lines: DiffLine[] };
export type FileDiff = { path: string; status: ChangeStatus; binary: boolean; tooLarge: boolean;
  hunks: Hunk[] };
export const gitChanges: (cwd: string, paths: string[] | null) => Promise<ChangeList>;
export const gitFileDiff: (cwd: string, path: string) => Promise<FileDiff>;
export const ptyOpenShell: (cwd: string | null, rect: { cols: number; rows: number })
  => Promise<string>;                                // "pty_open_shell", { cwd, cols, rows }
```

Every wrapper passes its arguments under the camelCase names shown to `invoke` and nothing else.

### Chat contract

```ts
// app/ui/src/chat/outgoing.ts
export type OutgoingMessage = { text: string; attachments: Attachment[] };

// Composer props: onSend becomes (m: OutgoingMessage) => boolean | void, called also while
// running; when it returns false the composer keeps the text (and later the chips).
// New required sessionKey: string; new optional cwd?: string. Until P3-T28, attachments is [].

// SessionSidebar props gain (passed by the workspace from P3-T37; absent until then):
liveStates?: Readonly<Record<string, "needsYou" | "running">>;   // by agent session id

// ChatView props gain:
actions?: ReactNode;                      // rendered at the end of the chat header
onForked?: (session: LiveSession, draft: string) => void;

// reducer.ts, types only:
// ChatItem "user" gains uuid?: string; images?: (SentImage & { previewDataUrl?: string })[];
//   files?: { kind: "file" | "folder"; name: string }[]
// ChatAction "userPrompt" gains the same three optional fields
// ChatState gains tasks?: Record<string, TaskInfo>
```

ChatView's send: `uuid = crypto.randomUUID()`; dispatch `{ kind: "userPrompt", text, uuid }`;
`agentPrompt(key, text, { uuid, attachments: m.attachments.map((a) => a.id) })`; on failure as
today. The reducer keeps behaving as now (it may ignore the new fields until lane F).

`app/ui/src/chat/glyphs.tsx`: `export type GlyphName = "paperclip" | "image" | "at" | "rewind" |
"fork" | "queue" | "pin" | "archive" | "tasks" | "diff" | "unread"` and `export function
Glyph({ name }: { name: GlyphName })`, 16 px stroke icons in the style of `ui/icons.tsx`,
`aria-hidden`. The shared icon set does not change.

`app/ui/src/changes/types.ts`: `export type ChangesViewProps = { sessionKey: string; cwd: string;
store: ChatStore }`. `ChangesSlot.tsx` renders `ChangesView` through `lazy(() =>
import("./ChangesView"))` with a "Loading changes…" fallback; `ChangesView.tsx` is a placeholder
(`export default function ChangesView(_: ChangesViewProps) { return null; }`) that lane G replaces.
`touched.ts` exports `touchedFiles(items: ChatItem[], cwd: string): { inside: string[]; outside:
string[] }` answering two empty lists until P3-T34. Nothing renders the slot until P3-T36.

### Rust

`app/src-tauri/src/agent/answers.rs` (re-exported from the crate root):

```rust
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
pub enum RewindAnswer {
    Cancelled,
    Unavailable { reason: String },
    #[serde(rename_all = "camelCase")]
    Rewound { files_changed: Vec<String>, insertions: u64, deletions: u64, skipped: u64 },
}
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
pub enum ForkAnswer {
    Cancelled,
    Unavailable { reason: String },
    Forked { session: LiveSession, rewound: Option<RewindAnswer> },
}
```

Stubs (each command returns `Err(NOT_AVAILABLE.to_string())`, `pub const NOT_AVAILABLE: &str =
"Not available yet"` in `lib.rs`), with their final signatures. The named arguments and the answers
are binding; `app` stands for whatever Tauri state or `AppHandle` the implementation needs.

```rust
// attachments.rs
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Attachment { pub id: String, pub kind: AttachmentKind, pub name: String,
    pub path: Option<String>, pub media_type: Option<String>, pub bytes: u64,
    pub width: Option<u32>, pub height: Option<u32>, pub preview_data_url: Option<String> }
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AttachmentKind { Image, File, Folder }
#[tauri::command] pub fn attachment_add_image(app: tauri::AppHandle, key: String,
    media_type: String, data_base64: String, name: String) -> Result<Attachment, String>;
#[tauri::command] pub fn attachment_add_paths(app: tauri::AppHandle, key: String,
    paths: Vec<String>) -> Result<Vec<Attachment>, String>;
#[tauri::command] pub async fn attachment_pick(app: tauri::AppHandle, key: String)
    -> Result<Vec<Attachment>, String>;
#[tauri::command] pub fn attachment_remove(app: tauri::AppHandle, key: String, id: String)
    -> Result<(), String>;
pub fn on_window_event(window: &tauri::Window, event: &tauri::WindowEvent); // does nothing yet
// ipc.rs (agent_prompt keeps working; non-empty attachments answer NOT_AVAILABLE)
pub fn agent_prompt(..., key: String, text: String, uuid: Option<String>,
    attachments: Vec<String>) -> Result<(), String>;
pub async fn agent_rewind_files(app, key: String, uuid: String) -> Result<RewindAnswer, String>;
pub async fn agent_fork(app, key: String, uuid: String, rewind_files: bool)
    -> Result<ForkAnswer, String>;
pub fn agent_stop_task(app, key: String, task_id: String) -> Result<(), String>;
pub fn agent_background_tasks(app, key: String, tool_use_id: Option<String>)
    -> Result<bool, String>;
// files.rs, changes.rs, shell.rs: serde types mirroring the UI's FileMatches, ChangeList,
// ChangedFile, ChangeStatus, FileDiff, Hunk, DiffLine (camelCase; ops serialised as " ", "-", "+")
pub fn workspace_files(app, cwd: String, query: String, limit: u32) -> Result<FileMatches, String>;
pub fn git_changes(app, cwd: String, paths: Option<Vec<String>>) -> Result<ChangeList, String>;
pub fn git_file_diff(app, cwd: String, path: String) -> Result<FileDiff, String>;
pub fn pty_open_shell(app, cwd: Option<String>, cols: u16, rows: u16) -> Result<String, String>;
// known_folder.rs: check_known answers Err(NOT_AVAILABLE) and known_folders an empty list
pub fn check_known(cwd: &str, known: &[std::path::PathBuf]) -> Result<std::path::PathBuf, String>;
pub fn known_folders(app: &tauri::AppHandle) -> Vec<std::path::PathBuf>;
```

`lib.rs` declares the modules, registers the twelve new commands, manages
`attachments::AttachmentState::default()` and `files::FileListCache::default()` (empty structs
until their lanes fill them), and adds `.on_window_event(|window, event|
attachments::on_window_event(window, event))` to the builder.

## Tests

Rust, `xtask/tests/lazy_budgets_dir.rs`, on temporary folders:

- `lazy_budgets_come_from_the_folder`: files `Beta.json` `{ "kb": 6 }` and `Alpha.json`
  `{ "kb": 16 }` → `[("Alpha", 16), ("Beta", 6)]`.
- `missing_or_empty_folder_has_no_budgets`: both give an empty list.
- `bad_budget_file_names_its_path`: `{ "kb": 0 }`, `{ "kb": "x" }` and `not json` each fail with
  an error containing the file's path.
- `repository_declares_extensions_view`: the repository's own folder yields `("ExtensionsView",
  30)`.

The loader is `pub fn lazy_budgets(dir: &Path) -> Result<Vec<(String, u32)>, String>` in
`xtask/src/budget.rs`; `check_lazy` takes its result.

UI, `app/ui/tests/interfaces/api-wrappers.test.ts`, with `@tauri-apps/api/core` mocked:

- `wrappers_invoke_their_commands`: each wrapper above calls `invoke` once with its command name
  and exactly the argument object shown (including `null` for absent `uuid`, `toolUseId` and
  `paths`, and `[]` for absent `attachments`).

UI, `app/ui/tests/interfaces/composer-contract.test.tsx`, rendering `Composer` alone:

- `composer_sends_an_outgoing_message`: typing "hi" and Enter calls `onSend({ text: "hi",
  attachments: [] })` and clears the box.
- `composer_sends_while_running`: with `running`, both "Queue message" and "Interrupt" buttons
  are present; Enter and the "Queue message" button call `onSend`; "Interrupt" calls
  `onInterrupt`.
- `send_button_is_named_send_when_idle`: without `running` the button is "Send" and there is no
  "Interrupt".
- `refused_send_keeps_the_text`: `onSend` returning `false` leaves "hi" in the box.

## Steps

- [ ] Write the tests above in a sparse worktree without implementation sources.
- [ ] Run `cargo nextest run -p xtask --test lazy_budgets_dir` and `npm run --workspace app/ui
  test:run -- tests/interfaces`; they fail. Commit `test(P3-T19): …`.
- [ ] `xtask`: the budget folder and `ExtensionsView.json`; drop the constant.
- [ ] Sidecar types and the backend interface; `npm run --workspace sidecar typecheck` passes
  with no change to behaviour.
- [ ] UI types, wrappers, `outgoing.ts`, the Composer and ChatView contract, `glyphs.tsx`, the
  changes placeholder and slot.
- [ ] Rust stubs, `answers.rs`, registration and the window event hook.
- [ ] The commands pass; `cargo xtask check` passes; the initial JS grows by at most 0.2 KiB
  (record the before and after sizes in the commit message).
- [ ] `feat(P3-T19): …`.
