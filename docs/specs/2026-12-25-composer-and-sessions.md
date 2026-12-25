# Composer and sessions (Plan 3c)

Status: decided on 2026-12-25 by the coordinator under the owner's delegation ("continue
autonomously with the recommended options"). Every call is listed with its reason in
[Decisions](#decisions); the owner reviews them later. The probe P3-S2 may amend passages; its
rulings go under [Amendments from P3-S2](#amendments-from-p3-s2).

## Intent

After 0.5.1 the owner picked four groups from the feature gap research (2026-12-25): what the
agent's editor extension and the desktop app offer daily that Peroun lacks. This plan adds them
without making Peroun heavier: images, files and @-mentions in the message box; a queue for
messages sent while the agent works, and rewind or fork from any of your messages; one review of
what a session changed; and tidy sessions with the keys people expect.

## Goals

1. **Images, files and @-mentions.** Paste or drop images, attach files and folders, and
   @-mention files and folders with a quick picker over the session's folder. Each attachment is a
   chip; images get a preview.
2. **Queue and rewind.** Sending while the agent works queues the message, shown as queued, with
   edit and remove; it goes when the agent is next ready. Stop still works. From any of your
   messages: rewind files, fork the conversation, or both. Rewinding asks in the core and lists
   the files it will change.
3. **Change review.** A Changes view per session lists every file the session changed, with a diff
   in the existing diff style.
4. **Sessions and keys.** Rename, pin, archive and unarchive, mark unread, filter by status;
   a panel of background tasks and subagents per session; Shift+Tab cycles the mode; keys for the
   next and previous session, reopening a closed tab and focusing the message box; a plain shell
   terminal tab in the session's folder.
5. **Light:** initial JavaScript stays within 170 KiB gzip -9 (it is about 165) and the plan adds
   at most 4.2 KiB of it; the Changes view, the tasks panel, the image preview and the session
   menu are lazy chunks.

## Non-goals

- Comments on diff lines sent back to the agent, and per-hunk accept or reject (later, with the
  Plan 4 code viewer).
- Line-range pickers (`@file#5-10` can still be typed), `@terminal` and browser mentions.
- PDF or other document blocks: files go to the agent as mentions, which its own tools read.
- Custom session groups (pins cover the common case), automatic archiving, deleting history.
- Rewinding the conversation in place (fork does it without losing anything).
- Continuing an interrupted turn after a reload; persisting the queue across a reload.
- A shortcut sheet, next and previous prompt keys, quote reply, side questions.

## Anti-goals

- Peroun opening a network connection. Images and mentions reach the agent, which sends them to
  its provider, only when the user sends the message.
- The core reading a file the user did not pick: dropped paths are accepted only when the core
  saw the same native drop; the attach dialog is the core's own.
- File contents in the mention list, or a file git ignores shown in the Changes view.
- Files rewound without a native confirmation in the core that lists them.
- Image data in history, logs or files Peroun writes.
- Writing to the agent's history files to keep names, pins, archive or unread marks.
- Text from files, diffs, tasks or the agent rendered as markup or links.
- A heavier first paint.

## Approaches considered

### Queue: in Peroun (chosen) or in the agent

The agent's input stream already accepts messages during a turn and may fold them into the running
turn. Holding the queue in Peroun keeps the order and timing predictable, and makes edit and
remove possible before a message is sent. The cost: the queue lives in the window's memory.

### Change review: git working tree (chosen), or the agent's checkpoints

The agent's checkpoints report which files a rewind would change but not their diffs, and exist
only for live sessions with checkpoints on. Git gives real diffs for any session in a repository.
The list of files comes from the session's own edit tools; the diff of each comes from git against
the last commit, which the view says plainly.

### Session names and marks: Peroun's own (chosen), or the agent's session files

The Agent SDK can rename and archive sessions by appending to the agent's history files. Peroun
keeps its marks in its own storage instead, so it never writes the agent's files and every mark is
undone by clearing Peroun's data.

## Design

### Architecture

```text
Webview                                   Rust core                          Sidecar (Agent SDK)
Composer: chips · @ picker · queue  ──►  attachments: drop log, picker,  ──► session/prompt
          Shift+Tab mode cycle            image check, store per session      text + images + uuid
MessageList: rewind / fork menu   ──►  agent_rewind_files: dry run,     ──► session/rewindFiles
                                          native consent, rewind              (file checkpoints on)
                                       agent_fork: consent, fork, start ──► session/fork
Tasks panel (lazy)                ◄──  agent-event "task"               ◄── task_* frames
                                  ──►  agent_stop_task / _background    ──► stopTask, backgroundTasks
Changes view (lazy tab)           ──►  git_changes, git_file_diff (peroun-git, git CLI, no hooks)
@ picker                          ──►  workspace_files (peroun-git ls-files or a bounded walk)
Terminal tab                      ──►  pty_open_shell (user's shell, existing PTY hub)
Sidebar marks                         localStorage `peroun.sessionMeta` (webview only)
```

### 1. Images, files and @-mentions

#### Behaviour

- The message box gains an attach button (**+**, "Attach files") before the mode pill. It opens
  the core's own file dialog (several files; folders come by drop or mention). Pasting an image
  (from the clipboard's files) attaches it; pasting text stays text. Dropping files on a message
  box attaches them; the box under the pointer shows a drop outline while files are dragged over
  it.
- Images (PNG, JPEG, GIF, WebP, detected from their bytes, never from the name) become image
  attachments; anything else, and every folder, becomes a file or folder attachment.
- Attachments sit in a chip row above the text: an image chip shows a 32 px thumbnail and the
  name; a file chip a file or folder glyph and the name. Each chip has a remove button. An image
  chip opens a preview dialog (the image fitted to 80% of the window, its name, size and pixel
  dimensions) by click or Enter.
- Limits: 5 MB and 8000 px a side per image, 10 attachments and 11 MB of images per message (so
  the encoded message fits the 16 MiB protocol line), 40 MB of images waiting per session and
  160 MB across sessions. Only an open session takes attachments ("The session is not open."),
  and the core keeps no preview once it has returned one. A
  dropped or picked image over a limit becomes a file attachment (the agent's own tools can read
  and shrink it); a pasted one is refused. A refused attachment shows one line under
  the box ("Images up to 5 MB.", "PNG, JPEG, GIF or WebP only.", "Up to 10 attachments a
  message.") and adds nothing. A send over 11 MB of images is refused with "Images up to 11 MB a
  message." A message may be attachments alone. A send that fails for any reason keeps its
  attachments pending in the core, under the same ids, for a retry.
- On send, images go as image content blocks before the text; file and folder attachments are
  added after the text as mentions, one per line: `@<path>`, relative to the session's folder with
  `/` separators when inside it, else absolute. A relative path whose first part starts with
  `~`, `@` or `-` is written `./<path>`, so it never reads as the home folder. A path holding a
  double quote or a name that is not UTF-8 cannot be attached ("This file name cannot be
  attached."), and the mention picker never lists one. Sent messages show their image and file chips
  (thumbnails while the window lives; names only after a reload).
- Typing `@` at the start of the text or after whitespace opens the mention picker: up to 50 files
  and folders of the session's folder matching what follows the `@`, best first. Arrow keys move,
  Enter or Tab inserts `@<path>` and a space (folders end in `/`), Escape closes. The list comes
  from the core: in a git repository the tracked and untracked-but-not-ignored files (`git
  ls-files`); outside any repository a walk that skips dot-entries and `node_modules`, at most
  12 levels and 20,000 entries. A repository git cannot read (for example one it does not trust)
  lists nothing, never a walk that would show ignored files. A path that holds whitespace is
  written `@"<path>"`, the only quoting the agent resolves.
- Attachments waiting in a box survive moving its tab to another pane (kept per session key in
  the window) and are dropped when the session closes.

#### Security

- The core reads a file only when the user picked it: from its own dialog (`attachment_pick`) or
  from a native drop it saw itself in the last 60 s (`attachment_add_paths` refuses any path not in
  such a drop, and each drop is used once). Pasted image bytes come from the user's own paste.
- Types are sniffed from magic bytes; SVG is refused (it can hold script). Width and height are read
  from the image header without decoding. Image data never enters history, logs or files; history
  keeps name, type and size. Previews are `data:` URLs, which the existing CSP allows.
- Names and paths with control or bidirectional formatting characters are refused, so a file name
  cannot inject lines into the prompt. Mentions are plain text.
- The file list holds paths only, never contents; it is limited to an open session's folder or a
  known repository. Git runs with `core.fsmonitor=false` and no hooks or external programs, so a
  repository's config cannot make Peroun run code.

**Cross-platform:** the native drop gives physical pixels; the webview divides by
`devicePixelRatio` before hit-testing. Windows paths keep their drive and backslashes when
absolute; relative mentions use `/`. Clipboard images arrive as files in all three webviews.

**Accessibility:** the chip row is a list labelled "Attachments"; remove buttons are named
"Remove <name>"; the preview is a modal dialog with focus trapped and returned. The picker follows
the slash-command combobox pattern (`aria-activedescendant`). Refusals are announced in a polite
status region.

**Themes and budget:** chips, outline and picker use existing tokens. Initial JS growth: at most
0.8 KiB for attachments and 0.7 KiB for mentions; the preview dialog is the lazy chunk
`ImagePreview`, at most 3 KiB gzip.

### 2. Queue and rewind

#### Queue

- While the agent works, the send button stays beside Stop and reads "Queue message"
  (Enter does the same). A queued message shows in a list above the box: "Queued", one line of its
  text, its chip count, and Edit and Remove. Edit turns the row into a text field with Save and
  Cancel; Remove drops the message and its attachments. At most 10 queued messages.
- When a turn ends normally and no request card is pending, the first queued message is sent.
  A turn the agent starts by itself (after a background task ends) counts as running too; the
  queue waits for its result.
  After a turn that was stopped or failed, the queue pauses: "Queue paused" with "Send next" and
  "Clear". Stop always stops the running turn and never sends a queued message by itself.
- A message sent while others are queued joins the end of the queue. The queue lives in the
  window's memory per session and is lost on a reload (a known limit).

#### Rewind and fork

- Every user message that Peroun sent in this session carries a message id (a UUID the webview
  makes and the core checks). Such a message has a "Message actions" button (shown on hover and
  focus) with: "Rewind files to here", "Fork from here", "Fork and rewind files".
- The actions are available while the session is open and idle; while it runs they are disabled
  with "Stop the agent first"; on a closed session "Restart the session first". A rewind holds
  the session from its dry run to the end of its real run: another rewind or a fork is refused
  with "Stop the agent first", and a message with "Wait for the files to be rewound."
- **Rewind files:** the core asks the agent for a dry run, then shows a native dialog: "Rewind
  files?", "Files go back to how they were before this message. 3 files will change (+12 −40):",
  up to 15 paths (relative to the folder when inside it), "and N more", and "Files created after
  it are deleted. The conversation stays as it is." Buttons "Cancel" (default, Escape) and
  "Rewind". The count is every file the dry run named, even past the 200 paths the sidecar passes
  on, or a path it leaves out (one with a control or invisible character, or over 1 KB). On
  Rewind the agent restores the files and the chat gets a notice "Files rewound: 3 files" (and
  "2 files were left as they are" when the agent skipped some). A dry run that cannot rewind
  shows its reason as a notice; one that lists no files shows "No files changed since this
  message." and asks nothing.
- **Fork:** a new session starts from the conversation before this message, in a new tab beside
  the current one, with the message's text in its box to edit and send. "Fork and rewind files"
  rewinds first, with the same dialog; Cancel forks nothing. The fork keeps the folder, profile
  and mode rule of a restart (never wider). Forking the first message starts a fresh session.
  Messages a fork inherits have no message actions: the agent gives them new ids and the fork has
  no file checkpoints; messages sent in the fork have them.
- The agent's file checkpoints are turned on for every session Peroun starts; a managed setting
  that turns them off wins, and rewind then says "File checkpoints are off for this session".

**Security:** the core runs its own dry run and shows the files from it; the webview cannot pass a
file list or skip the dialog, and the answer is the dialog's return value in the core. Paths and
the agent's reasons are cleaned (control, ANSI, bidi) and bounded before they reach the dialog or
the webview. The message id is checked as a canonical lowercase UUID, unique per session; the
webview makes a new one for every send, a retry included, because the agent drops a message whose
id it has already seen, without an answer. Queued
text stays in the window; nothing is written.

**Cross-platform:** the dialog is the one `DialogConsent` already shows on each system.

**Accessibility:** the queue is a list labelled "Queued messages"; "Message queued" and "Sending
queued message" are announced. The message actions button is a WAI-ARIA menu button named "Message
actions"; disabled items keep focus and their reason in their description.

**Budget:** queue 0.4 KiB, message actions 0.5 KiB of initial JS.

### 3. Change review

- A chat's header gains "Changes" with the count of files the session touched. It opens a
  Changes tab for that session in the same pane (one per session; pressing again focuses it).
- **Files:** the paths of the session's file edits (its write, edit, multi-edit and notebook-edit
  tool calls), relative to the folder; "All changes in this folder" switches to every change git
  sees. Each row: status letter and word (Added, Modified, Deleted, Renamed, Untracked), path,
  `+N −M`, or "Binary". Files that git ignores are listed under "Not shown: ignored by git" and never
  read; outside a repository the view lists the touched files and says "Diffs need a git
  repository".
- **Diff:** choosing a file shows its diff against the last commit (untracked files as all added),
  in the existing diff colours with line numbers and word marks on paired lines; at most 20,000
  lines or 2 MiB, else "Too large to show". A line above the list says "Compared with the last
  commit". "Open" opens the file with the system's default app (the Plan 4 code viewer replaces it
  once it exists). Refresh is a button, and runs by itself when the tab becomes visible and when
  the session ends a turn.
- Bidirectional and zero-width characters in diff text are shown as visible `<U+202E>` marks, so
  hidden reordering cannot slip through review.

**Security:** `git_changes` and `git_file_diff` accept a folder that is an open session's folder
or a known repository, and paths that stay inside it after resolving `..` and symlinks. Git runs as
an argument list with `GIT_OPTIONAL_LOCKS=0`, `GIT_TERMINAL_PROMPT=0`, `-c core.fsmonitor=false`,
`--no-ext-diff`, `--no-textconv` and a 10 s limit, so no repository config runs a program and the
index is never locked under the agent. Diff text is rendered as React text.

**Cross-platform:** paths cross IPC with `/`; CRLF lines are shown without the `\r`; git comes from
the existing `peroun_git::git_program` lookup.

**Accessibility:** the file list is a list of buttons with `aria-current` on the shown file; the
diff marks added and removed lines with hidden text, as the chat's diffs do.

**Budget:** the Changes view is the lazy chunk `ChangesView`, at most 16 KiB gzip; the header
button and tab entry add at most 0.2 KiB initial.

### 4. Sessions and keys

#### Session marks

- A session row in the history list, and a Live row once its session id is known, opens a menu on
  right-click, Shift+F10 or the context-menu key: "Rename…", "Pin" or "Unpin", "Mark as unread" or
  "Mark as read", "Archive" or "Unarchive".
- **Rename** opens a small dialog with a "Session name" field (Enter saves, Escape cancels, empty
  restores the agent's title). The name shows in the history list, the Live row and the session's
  tabs. It is matched by the sidebar search as well as the agent's titles.
- **Pin** puts the session in a "Pinned" group at the top of the history list.
- **Unread** shows a dot and the word "Unread" in the row's description. A session becomes unread
  when it finishes or fails while out of view (the same rule as notifications), and is read again
  when its chat or transcript tab is shown.
- **Archive** hides the session from the history list; the filter shows archived ones.
- A filter button in the Sessions header offers: All, Needs you, Running, Unread, Pinned,
  Archived. Needs you and Running match live sessions by their state; the others match marks.
- Marks live in the webview's storage under `peroun.sessionMeta`, keyed by the agent's session id,
  at most 5,000 entries (the oldest unpinned dropped first); names at most 120 characters.

#### Background tasks and subagents

- When a session runs a background command or a subagent, a strip above the message box reads
  "2 tasks running" (or "1 task finished"). It toggles the tasks panel, a lazy chunk.
- Each task row: a status shape and word (Running, Finished, Failed, Stopped, Paused), its
  description, "Shell command" or "Subagent: <type>", elapsed time, tokens and tool uses when the
  agent reports them, and its summary when it ends. Running rows have "Stop"; foreground running
  rows have "Move to background" once the agent reports the task (about 3 s into a command).
  Finished rows clear with "Clear finished".

#### Keys

| Key (macOS / others) | Action |
| --- | --- |
| Shift+Tab in the message box | Next mode: Auto, Plan, Accept edits, Manual, then Auto again; Don't ask goes to Auto |
| ⌃Tab / Ctrl+Tab | Next session tab (chat tabs across panes, in pane and tab order) |
| ⌃⇧Tab / Ctrl+Shift+Tab | Previous session tab |
| ⌘⇧T / Ctrl+Shift+T | Reopen the last closed tab (up to 10 remembered) |
| ⌘L / Ctrl+L | Focus the message box of the focused pane's chat, else the most recent chat |
| ⌃\` / Ctrl+\` | New terminal tab in the focused chat's folder, else the home folder |

- Shift+Tab cycling announces "Mode: Plan" in a polite region. Settings → Sessions has "Shift+Tab
  in the message box changes the mode" (on by default); off, Shift+Tab moves focus as usual.
- Reopening a chat tab resumes its session (as Continue does) when it closed with the tab;
  transcript and Changes tabs reopen as they were; terminal tabs are not remembered.
- **Terminal tab:** "Terminal" in a chat's header, the key above, or the File menu opens the
  user's shell in that folder through the existing PTY hub, titled "Terminal — <folder name>".
  Unix: `$SHELL` when it is an absolute executable, else `/bin/sh`, with `-l` for bash, zsh, fish,
  ksh and tcsh. Windows: `pwsh.exe` on the path, else `powershell.exe`, else `%ComSpec%`. The
  environment is the user's own less the nested-session markers; no profile values are added.

**Security:** marks never leave the webview's storage; names are cleaned of control and bidi
characters. `pty_open_shell` accepts only an open session's folder or a known repository, else
the home folder. Task text is cleaned and bounded in the sidecar and rendered as text.

**Accessibility:** the row menu and the filter are WAI-ARIA menus; the rename dialog's field is
labelled "Session name"; the task strip is a disclosure button; every new key also has a menu item
where the system menu allows it.

**Budget:** marks and filter 0.7 KiB, keys 0.25 KiB, terminal 0.15 KiB initial; the row menu and
rename dialog are the lazy chunk `SessionMenu` (at most 4 KiB gzip), and the tasks panel the lazy
chunk `TasksPanel` (at most 6 KiB gzip), with a 0.3 KiB strip in the initial chunk.

## Interfaces

The exact signatures live in the task files; P3-T19 adds every one of them as types, stubs and
slots before the lanes start. Names here are binding.

### IPC commands (Rust core)

| Command | Arguments | Answer | Task |
| --- | --- | --- | --- |
| `agent_prompt` (changed) | `key`, `text`, `uuid: Option<String>`, `attachments: Vec<String>` | `()` | P3-T23 |
| `attachment_add_image` | `key`, `mediaType`, `dataBase64`, `name` | `Attachment` | P3-T23 |
| `attachment_add_paths` | `key`, `paths: Vec<String>` | `Vec<Attachment>` | P3-T23 |
| `attachment_pick` | `key` | `Vec<Attachment>` | P3-T23 |
| `attachment_remove` | `key`, `id` | `()` | P3-T23 |
| `agent_rewind_files` | `key`, `uuid` | `RewindAnswer` | P3-T24 |
| `agent_fork` | `key`, `uuid`, `rewindFiles: bool` | `ForkAnswer` | P3-T24 |
| `agent_stop_task` | `key`, `taskId` | `()` | P3-T24 |
| `agent_background_tasks` | `key`, `toolUseId: String` | `bool` | P3-T24 |
| `workspace_files` | `cwd`, `query`, `limit` | `FileMatches` | P3-T25 |
| `git_changes` | `cwd`, `paths: Option<Vec<String>>` | `ChangeList` | P3-T26 |
| `git_file_diff` | `cwd`, `path` | `FileDiff` | P3-T26 |
| `pty_open_shell` | `cwd: Option<String>`, `cols`, `rows` | pty id | P3-T27 |

### Sidecar protocol

| Method | Params | Result |
| --- | --- | --- |
| `session/prompt` (changed) | `sessionKey`, `text`, `uuid?`, `images?: {mediaType, data}[]` | `{}` |
| `session/rewindFiles` | `sessionKey`, `uuid`, `dryRun` | `RewindResult` |
| `session/fork` | `sessionKey`, `uuid` | `{ agentSessionId: string \| null }` |
| `session/stopTask` | `sessionKey`, `taskId` | `{}` |
| `session/backgroundTasks` | `sessionKey`, `toolUseId` | `{ moved: boolean }` |

New event: `{ kind: "task", task: TaskInfo }`. `session/start` sets `enableFileCheckpointing: true`.

### Shared types (TypeScript; Rust mirrors them with `serde(rename_all = "camelCase")`)

```ts
type ImageMediaType = "image/png" | "image/jpeg" | "image/gif" | "image/webp";
type Attachment = {
  id: string; kind: "image" | "file" | "folder"; name: string; path: string | null;
  mediaType: ImageMediaType | null; bytes: number; width: number | null; height: number | null;
  previewDataUrl: string | null;
};
type SentImage = { name: string; mediaType: ImageMediaType; bytes: number };
type RewindResult = { canRewind: boolean; error: string | null; filesChanged: string[];
  filesTotal: number; insertions: number; deletions: number; skipped: number };
type RewindAnswer = { outcome: "cancelled" } | { outcome: "unavailable"; reason: string }
  | { outcome: "rewound"; filesChanged: string[]; insertions: number; deletions: number;
      skipped: number };
type ForkAnswer = { outcome: "cancelled" } | { outcome: "unavailable"; reason: string }
  | { outcome: "forked"; session: LiveSession; rewound: RewindAnswer | null };
type TaskStatus = "pending" | "running" | "paused" | "completed" | "failed" | "stopped" | "killed";
type TaskInfo = { taskId: string; status: TaskStatus; description: string;
  kind: "shell" | "subagent" | "other"; subagentType: string | null; toolUseId: string | null;
  backgrounded: boolean; lastToolName: string | null; summary: string | null;
  tokens: number | null; toolUses: number | null; durationMs: number | null };
type FileMatches = { files: { path: string; kind: "file" | "folder" }[]; truncated: boolean;
  repo: boolean };
type ChangeStatus = "added" | "modified" | "deleted" | "renamed" | "untracked" | "typeChanged";
type ChangedFile = { path: string; oldPath: string | null; status: ChangeStatus;
  additions: number | null; deletions: number | null; binary: boolean };
type ChangeList = { repo: boolean; files: ChangedFile[]; ignored: string[]; truncated: boolean };
type DiffLine = { op: " " | "-" | "+"; text: string; oldNo: number | null; newNo: number | null };
type Hunk = { oldStart: number; oldLines: number; newStart: number; newLines: number;
  header: string; lines: DiffLine[] };
type FileDiff = { path: string; status: ChangeStatus; binary: boolean; tooLarge: boolean;
  hunks: Hunk[] };
```

History entries: `userPrompt` gains `uuid?: string` and `images?: SentImage[]`.

## Constraints

- Initial JS ≤ 170 KiB gzip -9 and CSS ≤ 20 KiB (the existing gate); this plan adds at most
  4.2 KiB initial JS. Lazy chunks, enforced by the gate: `ChangesView` 16 KiB, `TasksPanel` 6 KiB,
  `ImagePreview` 3 KiB, `SessionMenu` 4 KiB.
- No new runtime dependency in the UI or the crates. New glyphs live in `app/ui/src/chat/glyphs.tsx`;
  the shared icon set does not grow.
- Light and dark themes from existing tokens, no new hex colours; AA contrast (4.5:1 text, 3:1
  graphics); colour is never the only signal.
- macOS, Windows and Linux; paths through `Path`; CRLF tolerated in git output and diffs.
- In-app text names no product or brand: "the agent".
- Synthetic test data only. Tests never run the real agent against the user's configuration; the
  probe and the end-to-end checks use a temporary config folder, home and scratch repository, and a
  local fake model service, so no model is called.
- Blind-test TDD with the exact interfaces of each task file; task ids never in code.

## Tests

Each task file lists its tests by name. In outline:

- **Sidecar:** prompt params validation and the user message shape (text, image blocks, uuid);
  checkpoints on at start; rewind and fork calls and their cleaned results; task frame mapping
  from the probe's recorded shapes; stop and background calls.
- **Core:** image sniffing, header dimensions, limits and refusals; drop log matching and single
  use; prompt assembly (blocks, mentions, history without data); rewind consent with a fake
  consent and a fake sidecar (cancel runs nothing; the dialog lists the dry run's files); fork
  then start; git file list and change list against temporary repositories, including ignored
  files, renames, untracked files, a repository with no commits, a hostile `core.fsmonitor` and
  `diff.external` that must not run; shell choice per system.
- **UI:** paste, drop and pick flows with mocked API; chips, preview and refusals; the mention
  picker's keys and insertion; queue send, pause, edit and remove; message actions availability
  and calls; the tasks strip and panel; the Changes view list, diff rendering and visible bidi
  marks; session marks, filter, rename and unread rules; each new key; lazy chunk boundaries.
- **End to end (P3-T38):** with the built sidecar, the installed agent CLI in a temporary config
  folder and the probe's fake model service: an image reaches the model request; a scripted edit
  is rewound; a fork resumes without the later turn; a background task is stopped.

## Decisions

Made by the coordinator on 2026-12-25 under the owner's delegation; each has its reason.

1. **The queue lives in Peroun, not in the agent's input stream.** Edit and remove need it, and the
   agent may fold a mid-turn message into the running turn, which would change the order.
2. **The queue pauses after a stopped or failed turn.** Someone who pressed Stop wants control
   back, not the next message sent at once.
3. **The queue is not kept across a reload.** Like the unsent draft today; keeping it would mean a
   new store in the core for a rare case.
4. **The webview makes the message id; the core checks it.** The chat shows the message before the
   core answers, so the id must exist first; a canonical-UUID check and per-session uniqueness
   keep it safe.
5. **Rewind and fork only while the session is open and idle.** The agent's checkpoints belong to
   the running agent process, and rewinding under a running turn would race its edits.
6. **Three actions: rewind files, fork, fork and rewind.** Rewinding the conversation in place is
   left out: a fork does the same without discarding anything.
7. **A fork opens in a new tab with the message in its box.** It matches the agent's own rewind,
   which puts the message back to edit, and keeps the original session intact.
8. **File checkpoints are on for every session Peroun starts.** Rewind needs them, the agent's own
   tools have them on by default, and a managed setting can still turn them off.
9. **Only images become content blocks; files and folders become mentions.** The agent's own tools
   read files, PDFs included, and it keeps prompts small; images have no other way in.
10. **Dropped paths count only when the core saw the drop; attach uses the core's dialog.** A
    script in the webview cannot make the core read and send an arbitrary file.
11. **Image limits: PNG, JPEG, GIF, WebP; 5 MB and 8000 px a side; 10 and 11 MB per message;
    40 MB waiting per session; SVG refused.** They follow what model services accept, without an
    image decoder.
12. **@-mentions are inline text; attached files are chips.** Typing keeps the agent's own syntax;
    chips are for what came from a drop or the dialog.
13. **The mention list is git-aware (tracked plus untracked, not ignored); outside git a bounded
    walk skips dot-entries and `node_modules`.** It hides secrets such as ignored `.env` files.
14. **The Changes view lists the session's edited files and diffs them against the last commit.**
    Git gives real diffs; checkpoints give no diffs; "All changes in this folder" covers commands
    that changed files outside the edit tools.
15. **Files git ignores are never read for the Changes view.** They often hold secrets.
16. **Bidi and zero-width characters show as visible marks in diffs.** Reviewing changes is where
    hidden reordering must be seen.
17. **"Open" in the Changes view uses the system's default app.** There is no code viewer yet; the
    Plan 4 viewer takes over later.
18. **Session names, pins, archive and unread are Peroun's own, in the webview's storage.** Peroun
    never writes the agent's history files; group preferences already live there.
19. **Pins instead of custom groups.** They cover the common need with one menu item; groups can
    follow.
20. **Unread is set automatically when a session finishes or fails out of view**, with the same
    rule as notifications, and by hand from the menu.
21. **Row actions open from the context menu, Shift+F10 and the context-menu key.** The history list
    is a listbox, whose options cannot hold buttons.
22. **Shift+Tab cycles the mode in the message box, with a setting to turn it off.** It matches the
    agent's tools; the setting gives keyboard users their usual focus order back.
23. **Keys: ⌃Tab and ⌃⇧Tab for sessions, ⌘⇧T reopen, ⌘L focus, ⌃\` terminal (Ctrl on other
    systems).** They match the desktop app and editors; Ctrl+Esc was avoided because Windows takes it.
24. **The terminal tab runs the user's shell with the user's own environment, less the nested
    markers; no profile values.** It is a plain shell, as in a terminal app.
25. **Four lazy chunks (Changes view, tasks panel, image preview, session menu) and a 4.2 KiB cap on
    initial growth.** Headroom under the 170 KiB gate is about 5 KiB.
26. **A first task (P3-T19) adds every interface as types, stubs and slots, with wiring tests
    only.** It lets nine lanes run without sharing a file; lazy chunk budgets move to one file per
    chunk so each lane declares its own.
27. **A probe (P3-S2) runs first, against the real agent CLI with a fake model service.** Image
    blocks, message ids, rewind across a resume, fork points and task frames are not documented
    well enough to write blind tests from.
28. **The visual check of 0.6.0 uses the browser demo with Playwright**, as for 0.5.1.
29. **Version 0.6.0 after verification.** New features, no breaking change to stored data.

## Amendments from P3-S2

Made on 2026-12-25 from the probe's rulings ([spike S5](../spikes/s5-composer-probe.md)); each
names the passage it changed.

1. **Images: decision 11 stands.** The agent takes images far over Peroun's limits and re-encodes
   them itself (JPEG above about 400 KB; at most 2000 px a side and about 3.7 megapixels), sniffs
   the type from the bytes, and drops one it cannot decode with a text note. Peroun's limits stay
   its own bounds on memory and IPC. The agent keeps image data in its transcript and writes a copy
   to its temporary folder; Peroun's history reader never renders or copies that data.
2. **Mentions: `@"<path>"` for whitespace.** Double quotes are the only quoting the agent resolves;
   relative, `./` and absolute paths and folders (`@dir/`, expanded to a listing) work, also one
   per line after a blank line, so attached files stay mentions. (Images, files and @-mentions.)
3. **Message ids: never sent twice.** The agent keeps any string as the id and silently drops a
   message whose id it has seen, also after a resume, so every send, a retry of a failed one, a
   queued-message edit and a fork draft gets a new id, and the core refuses a reuse within a live
   session. (Rewind and fork, Security.)
4. **Rewind: deletions and empty dry runs.** A dry run lists files created after the message,
   which the rewind deletes, so the dialog says "Files created after it are deleted."; a dry run
   with no files shows "No files changed since this message." and asks nothing. Paths come
   absolute and canonical; the core makes them relative to the canonical session folder.
   Checkpoints survive a restart, so the actions work after "Restart the session" for messages
   sent before it too: in a resumed session the core passes their ids to the agent's dry run.
   (Rewind files.)
5. **Fork: new ids, no checkpoints.** The fork point is the entry just before the user message;
   the fork's entries get new ids and the fork has no checkpoints, so inherited messages have no
   message actions. (Fork.)
6. **Queue: agent-started turns.** After a background task ends the agent runs a turn by itself,
   with no message id; the core marks the session running from that turn's start (its `ready`
   event while idle) to its end, so the queue, rewind and fork wait for it. A message pushed
   mid-turn would be folded into the running turn and get no checkpoint, which confirms decision 1.
   (Queue.)
7. **Tasks: Move to background after the task is reported.** A foreground command is reported
   about 3 s after it starts; before that the agent cannot move it, and `backgroundTasks()` with
   no id always answers `true`, so the UI moves one task by its tool use id only. (Background
   tasks and subagents.)
