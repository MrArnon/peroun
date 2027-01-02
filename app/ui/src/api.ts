import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  ActivityReport,
  AgentEvent,
  AgentResponse,
  Attachment,
  Interrupted,
  NodeStatus,
  PowerView,
  SentImage,
} from "./agent-types";

export type SessionRow = {
  id: string;
  parentId: string | null;
  title: string;
  cwd: string | null;
  projectCwd?: string | null;
  gitBranch: string | null;
  updatedMs: number | null;
  userMessages: number;
  childCount: number;
  // The core always sends these four; rows made in the webview may leave them out.
  /** The agent the session belongs to; the default agent's is "claude-code". */
  agent?: string;
  agentSessionId?: string;
  /** Known from the agent's own list only, so it has no transcript here. */
  listed?: boolean;
  /** The connection whose folder holds the transcript; "inherit" for the owner's own. */
  connection?: string;
};

export type MatchField = "title" | "prompt" | "file";

export type SessionSearchHit = {
  session: SessionRow;
  matchedIn: MatchField;
  viaChild: string | null;
};

export type IndexStatus = {
  indexing: boolean;
  filesDone: number;
  filesTotal: number;
  sessions: number;
  lastError: string | null;
};

export type ListQuery = {
  repo: string | null;
  limit: number;
  offset: number;
  agent?: string | null;
};

export type TranscriptItem =
  | { kind: "user"; text: string; ts: number | null }
  | { kind: "assistant"; text: string; ts: number | null }
  | { kind: "toolCall"; name: string; summary: string; ts: number | null }
  | { kind: "toolResult"; text: string; isError: boolean }
  | { kind: "malformed" };

export const listSessions = (q: ListQuery): Promise<SessionRow[]> => invoke("list_sessions", { q });

export const searchSessions = (text: string, limit: number): Promise<SessionSearchHit[]> =>
  invoke("search_sessions", { text, limit });

export const sessionChildren = (id: string): Promise<SessionRow[]> =>
  invoke("session_children", { id });

export const getTranscript = (id: string): Promise<TranscriptItem[]> =>
  invoke("get_transcript", { id });

export const sessionParent = (id: string): Promise<string | null> =>
  invoke("session_parent", { id });

export const indexStatus = (): Promise<IndexStatus> => invoke("index_status");

export function onIndexUpdated(cb: () => void): () => void {
  return onPlainEvent("index-updated", cb);
}

export function onOutsideFiles(cb: () => void): () => void {
  return onPlainEvent("outside-files", cb);
}

function onPlainEvent(name: string, cb: () => void): () => void {
  let active = true;
  let unlisten: (() => void) | null = null;
  listen(name, () => {
    if (active) cb();
  })
    .then((fn) => {
      if (active) unlisten = fn;
      else fn();
    })
    .catch(() => {});
  return () => {
    active = false;
    unlisten?.();
  };
}

export type PtyData = { id: string; dataBase64: string };
export type PtyExit = { id: string; code: number | null };

type Rect = { cols: number; rows: number };
export const ptyOpenResume = (sessionId: string, { cols, rows }: Rect) =>
  invoke<string>("pty_open_resume", { sessionId, cols, rows });
export const ptyWrite = (id: string, dataBase64: string) =>
  invoke<void>("pty_write", { id, dataBase64 });
export const ptyResize = (id: string, cols: number, rows: number) =>
  invoke<void>("pty_resize", { id, cols, rows });
/** Command terminals have an empty `sessionId` and carry a `title`. */
export type Quoting = "posix" | "fish" | "powershell" | "cmd" | "dquote" | "plain";
export type PtyInfo = {
  id: string;
  sessionId: string;
  exited: number | null;
  title?: string;
  // the core always sends it; optional for values written before it
  quoting?: Quoting;
};
export const ptyList = () => invoke<PtyInfo[]>("pty_list");
export const ptyClose = (id: string) => invoke<void>("pty_close", { id });
export const onPtyData = (cb: (p: PtyData) => void) =>
  listen<PtyData>("pty-data", (e) => cb(e.payload));
export const onPtyExit = (cb: (p: PtyExit) => void) =>
  listen<PtyExit>("pty-exit", (e) => cb(e.payload));

export type AgentState = "starting" | "ready" | "running" | "waiting" | "closed";
export type AgentStartRequest = {
  cwd: string;
  resumeId?: string;
  permissionMode?: string;
  profileId?: string;
  initGit: boolean;
  /** Another agent's id; the default agent without one. */
  agentId?: string;
};
export type LiveSession = {
  key: string;
  cwd: string;
  resumeId: string | null;
  agentSessionId: string | null;
  profileId: string | null;
  /** The mode the session was started with; null when the user's settings decide. */
  permissionMode?: string | null;
  /** The model the start named; null when the owner's settings decide. */
  model?: string | null;
  state: AgentState;
  /** `null` (or absent, in sessions made in the webview) for the default agent. */
  agentId?: string | null;
};

export const agentStart = (req: AgentStartRequest) => invoke<string>("agent_start", { req });
export const agentPrompt = (
  key: string,
  text: string,
  opts?: { uuid?: string; attachments?: string[] },
) =>
  invoke<void>("agent_prompt", {
    key,
    text,
    uuid: opts?.uuid ?? null,
    attachments: opts?.attachments ?? [],
  });
export const agentInterrupt = (key: string) => invoke<void>("agent_interrupt", { key });
export const agentSetMode = (key: string, mode: string) =>
  invoke<void>("agent_set_mode", { key, mode });
export const agentSetModel = (key: string, model: string) =>
  invoke<void>("agent_set_model", { key, model });
export const agentSetEffort = (key: string, level: string) =>
  invoke<void>("agent_set_effort", { key, level });
export const agentRespond = (key: string, requestId: string, response: AgentResponse) =>
  invoke<void>("agent_respond", { key, requestId, response });
export const agentClose = (key: string) => invoke<void>("agent_close", { key });
export const agentList = () => invoke<LiveSession[]>("agent_list");

export type AgentInfo = {
  id: string;
  name: string;
  command: string;
  found: string | null;
  chosen: string | null;
  hint: string | null;
  licence: string | null;
  custom: boolean;
  consented: boolean;
};
/** `notice`: the settings could not be read and were reset. */
export type AgentList = { agents: AgentInfo[]; notice: string | null };
export type HistoryReport = {
  supported: boolean;
  count: number;
  truncated: boolean;
  dropped: number;
};

export const agentSetAgentMode = (key: string, modeId: string) =>
  invoke<void>("agent_set_agent_mode", { key, modeId });
export const agentsList = () => invoke<AgentList>("agents_list");
export const agentsRefreshHistory = (id: string) =>
  invoke<HistoryReport>("agents_refresh_history", { id });
export const agentSetConfig = (key: string, configId: string, value: string | boolean) =>
  invoke<void>("agent_set_config", { key, configId, value });
export const agentAuthenticate = (key: string, methodId: string) =>
  invoke<void>("agent_authenticate", { key, methodId });
export type AgentHistoryEntry = { seq: number; event: AgentEvent | HostEntry };
/** Entries the host records besides the agent's events: what the user did in the chat. */
export type HostEntry =
  | { kind: "userPrompt"; text: string; uuid?: string; images?: SentImage[] }
  | { kind: "promptFailed" }
  | { kind: "responded"; requestId: string; response: AgentResponse };
export const agentHistory = (key: string) => invoke<AgentHistoryEntry[]>("agent_history", { key });

export const attachmentAddImage = (
  key: string,
  mediaType: string,
  dataBase64: string,
  name: string,
) => invoke<Attachment>("attachment_add_image", { key, mediaType, dataBase64, name });
export const attachmentAddPaths = (key: string, paths: string[]) =>
  invoke<Attachment[]>("attachment_add_paths", { key, paths });
export const attachmentAddTreePaths = (key: string, paths: string[]) =>
  invoke<Attachment[]>("attachment_add_tree_paths", { key, paths });
export const attachmentPick = (key: string) => invoke<Attachment[]>("attachment_pick", { key });
export const attachmentRemove = (key: string, id: string) =>
  invoke<void>("attachment_remove", { key, id });

export type RewindAnswer =
  | { outcome: "cancelled" }
  | { outcome: "unavailable"; reason: string }
  | {
      outcome: "rewound";
      filesChanged: string[];
      insertions: number;
      deletions: number;
      skipped: number;
    };
export type ForkAnswer =
  | { outcome: "cancelled" }
  | { outcome: "unavailable"; reason: string }
  | { outcome: "forked"; session: LiveSession; rewound: RewindAnswer | null };
export const agentRewindFiles = (key: string, uuid: string) =>
  invoke<RewindAnswer>("agent_rewind_files", { key, uuid });
export const agentFork = (key: string, uuid: string, rewindFiles: boolean) =>
  invoke<ForkAnswer>("agent_fork", { key, uuid, rewindFiles });
export const agentStopTask = (key: string, taskId: string) =>
  invoke<void>("agent_stop_task", { key, taskId });
export const agentBackgroundTasks = (key: string, toolUseId: string) =>
  invoke<boolean>("agent_background_tasks", { key, toolUseId });

export type FileMatch = { path: string; kind: "file" | "folder" };
export type FileMatches = { files: FileMatch[]; truncated: boolean; repo: boolean };
export const workspaceFiles = (cwd: string, query: string, limit: number) =>
  invoke<FileMatches>("workspace_files", { cwd, query, limit });

export type ChangeStatus =
  "added" | "modified" | "deleted" | "renamed" | "untracked" | "typeChanged";
export type ChangedFile = {
  path: string;
  oldPath: string | null;
  status: ChangeStatus;
  additions: number | null;
  deletions: number | null;
  binary: boolean;
};
export type ChangeList = {
  repo: boolean;
  files: ChangedFile[];
  ignored: string[];
  truncated: boolean;
};
export type DiffLine = {
  op: " " | "-" | "+";
  text: string;
  oldNo: number | null;
  newNo: number | null;
};
export type Hunk = {
  // 16 hex of SHA-256 over the file header and the hunk's lines, as git printed them
  id: string;
  oldStart: number;
  oldLines: number;
  newStart: number;
  newLines: number;
  header: string;
  lines: DiffLine[];
  // the core always sends it; optional for values written before it
  changes?: Change[];
};
// One run of a hunk. oldStart: the old line of the first removed line, or with none the old
// lines before the run; fingerprint: hex SHA-256 of oldStart and the run's -/+ lines.
export type Change = {
  index: number;
  oldStart: number;
  newStart: number;
  removed: number;
  added: number;
  fingerprint: string;
};
export type ChangeRef = { oldStart: number; newStart: number; fingerprint: string };
export type RevertOutcome =
  | { kind: "reverted"; base: EditBase; before: string }
  | { kind: "moved" }
  | { kind: "changed" }
  | { kind: "refused"; line: string };
export type FileDiff = {
  path: string;
  status: ChangeStatus;
  binary: boolean;
  tooLarge: boolean;
  hunks: Hunk[];
};
export const gitChanges = (cwd: string, paths: string[] | null) =>
  invoke<ChangeList>("git_changes", { cwd, paths });
export const gitFileDiff = (cwd: string, path: string) =>
  invoke<FileDiff>("git_file_diff", { cwd, path });
export const ptyOpenShell = (cwd: string | null, { cols, rows }: Rect) =>
  invoke<string>("pty_open_shell", { cwd, cols, rows });

export type AgentEventPayload = { sessionKey: string; event: AgentEvent; seq?: number };

export function onAgentEvent(cb: (p: AgentEventPayload) => void): () => void {
  let active = true;
  let unlisten: (() => void) | null = null;
  listen<AgentEventPayload>("agent-event", (e) => {
    if (active) cb(e.payload);
  })
    .then((fn) => {
      if (active) unlisten = fn;
      else fn();
    })
    .catch(() => {});
  return () => {
    active = false;
    unlisten?.();
  };
}

export type ProfileKind =
  | { type: "inherit" }
  | { type: "anthropicApiKey" }
  | { type: "bedrock"; region: string; awsProfile: string | null }
  | { type: "vertex"; projectId: string; region: string }
  | { type: "gateway"; baseUrl: string }
  | { type: "account"; signIn: "subscription" | "organization" }
  | { type: "agentAccount"; agent: string };
export type Models = { opus: string | null; sonnet: string | null; haiku: string | null };
export type Profile = {
  id: string;
  name: string;
  kind: ProfileKind;
  models: Models | null;
  /** A model id; absent means the provider's default. */
  defaultModel?: string | null;
  hasSecret: boolean;
};
export type ProfileOption = Pick<Profile, "id" | "name">;
export type WorktreeRuleInfo = { requiresTicket: boolean };
export type WorktreeResult = { path: string; branch: string };

export const knownRepos = () => invoke<string[]>("known_repos");
export const usableFolders = (paths: string[]) => invoke<string[]>("usable_folders", { paths });
export const chooseFolder = async (): Promise<string | null> => {
  const { open } = await import("@tauri-apps/plugin-dialog");
  const picked = await open({ directory: true, multiple: false });
  return typeof picked === "string" ? picked : null;
};
export const profilesList = () => invoke<Profile[]>("profiles_list");
export const profileSave = (profile: Profile, secret: string | null) =>
  invoke<void>("profile_save", { profile, secret });
export const profileDelete = (id: string) => invoke<void>("profile_delete", { id });
export const worktreeRule = (repo: string) =>
  invoke<WorktreeRuleInfo | null>("worktree_rule", { repo });
export const worktreeCreate = (repo: string, req: { description: string; ticket?: string }) =>
  invoke<WorktreeResult>("worktree_create", {
    repo,
    description: req.description,
    ticket: req.ticket ?? null,
  });

export const resolvePath = (cwd: string, path: string) =>
  invoke<string | null>("resolve_path", { cwd, path });
export const openPath = (abs: string) => invoke<void>("open_path", { path: abs });
export const revealPath = (abs: string) => invoke<void>("reveal_path", { path: abs });

export type NotifyKind = "needsYou" | "finished" | "failed" | "test";
export type NotifyFailure = "noService" | "refused" | "timedOut";
export type NotifyOutcome =
  { outcome: "sent" } | { outcome: "blocked" } | { outcome: "failed"; reason: NotifyFailure };
export const notifySend = (kind: NotifyKind, title: string, sound: boolean) =>
  invoke<NotifyOutcome>("notify_send", { kind, title, sound });

export const activityReport = (report: ActivityReport) =>
  invoke<void>("activity_report", { report });
export const powerState = () => invoke<PowerView>("power_state");
export function onPowerState(cb: (view: PowerView) => void): () => void {
  let active = true;
  let unlisten: (() => void) | null = null;
  listen<PowerView>("power://state", (e) => {
    if (active) cb(e.payload);
  })
    .then((fn) => {
      if (active) unlisten = fn;
      else fn();
    })
    .catch(() => {});
  return () => {
    active = false;
    unlisten?.();
  };
}
export const nodeStatus = (recheck: boolean) => invoke<NodeStatus>("node_status", { recheck });
export const interruptedList = () => invoke<Interrupted[]>("interrupted_list");
export const interruptedDismiss = (agentId: string, folder: string, agentSessionId: string) =>
  invoke<void>("interrupted_dismiss", { agentId, folder, agentSessionId });
export const accountSignInUrl = (loginId: string) =>
  invoke<string | null>("account_sign_in_url", { loginId });

export type ViewKind =
  "code" | "markdown" | "html" | "image" | "pdf" | "table" | "notebook" | "docx" | "pptx" | "other";
export type ViewerFile = {
  id: string;
  path: string;
  name: string;
  kind: ViewKind;
  bytes: number;
  modifiedMs: number;
  mediaType: string | null;
  // A hint from the name ("ts", "dockerfile"), not a grammar.
  language: string | null;
  tooLarge: boolean;
  repo: { cwd: string; path: string } | null;
  // From the root, with "/"; path has no "\\?\" prefix.
  relative: string | null;
  quickLook: boolean;
};
export type TextContent = {
  text: string;
  encoding: "utf-8" | "utf-8-bom" | "utf-16le" | "utf-16be" | "lossy";
  crlf: boolean;
  // hex SHA-256 of the bytes read, as EditBase.hash; the core always sends it
  hash?: string;
};
export type FileStamp = { bytes: number; modifiedMs: number };
export type ColumnType = "text" | "number" | "date" | "bool" | "mixed";
export type TableFormat = "csv" | "tsv" | "xlsx" | "xlsm" | "xls" | "xlsb" | "ods" | "parquet";
export type TableInfo = {
  tableId: string;
  format: TableFormat;
  sheets: string[];
  sheet: number;
  columns: { name: string; type: ColumnType }[];
  rows: number;
  counting: boolean;
  header: boolean;
  delimiter: string | null;
  encoding: string | null;
  sort: { column: number; descending: boolean } | null;
  note: string | null;
  // the core always sends these three
  isolated?: boolean;
  filtered?: number | null;
  filtering?: boolean;
};
// numbers: each row's row in the file
export type TableRows = { offset: number; rows: (string | null)[][]; numbers?: number[] };
export type FilterOp =
  | "contains"
  | "notContains"
  | "equals"
  | "notEquals"
  | "startsWith"
  | "empty"
  | "notEmpty"
  | "eq"
  | "ne"
  | "lt"
  | "le"
  | "gt"
  | "ge"
  | "between";
export type ColumnCondition = {
  column: number;
  op: FilterOp;
  value: string | null;
  value2: string | null;
};
export type TableFilter = { any: string | null; columns: ColumnCondition[] };
export type QueryTool = {
  found: boolean;
  path: string | null;
  version: string | null;
  usable: boolean;
  line: string | null;
  chosen: boolean;
  spreadsheet: boolean;
};
export type QueryOutcome =
  | { kind: "result"; table: TableInfo; cut: boolean }
  | { kind: "error"; text: string }
  | { kind: "stopped" }
  | { kind: "refused"; line: string };
export type CellRef = { row: number; column: number };
export type NotebookImage = {
  mediaType: "image/png" | "image/jpeg" | "image/gif" | "image/svg+xml";
  dataBase64: string;
};
// fg, bg: 0-15
export type AnsiSpan = {
  text: string;
  fg: number | null;
  bg: number | null;
  bold: boolean;
  italic: boolean;
  underline: boolean;
};
export type NotebookOutput =
  | {
      kind: "text";
      stream: "stdout" | "stderr" | null;
      text: string;
      spans?: AnsiSpan[] | null;
    }
  | ({ kind: "image" } & NotebookImage)
  | { kind: "html"; html: string }
  | { kind: "markdown"; text: string }
  | {
      kind: "error";
      name: string;
      value: string;
      traceback: string[];
      tracebackSpans?: AnsiSpan[][] | null;
    }
  | { kind: "omitted"; mediaTypes: string[] }
  | { kind: "widget"; widget: WidgetNode | null; reason: string | null };
// shown false: "Widget not shown: model"
export type WidgetNode = {
  model: string;
  label: string | null;
  value: string | number | boolean | null;
  min: number | null;
  max: number | null;
  options: string[];
  selected: number[];
  orientation: "horizontal" | "vertical" | null;
  titles: string[];
  image: NotebookImage | null;
  html: string | null;
  outputs: NotebookOutput[];
  children: WidgetNode[];
  shown: boolean;
};
export type NotebookCell =
  | { kind: "markdown"; source: string; attachments: Record<string, NotebookImage> }
  | { kind: "code"; source: string; executionCount: number | null; outputs: NotebookOutput[] }
  | { kind: "raw"; source: string };
export type Notebook = { language: string | null; cells: NotebookCell[]; truncated: boolean };
export type SlideBlock =
  | { kind: "text"; paragraphs: { level: number; bullet: boolean; text: string }[] }
  | { kind: "table"; rows: string[][] }
  | { kind: "picture"; name: string | null };
export type Slide = {
  number: number;
  hidden: boolean;
  title: string | null;
  blocks: SlideBlock[];
  notes: string | null;
};
export type SlideDeck = { slides: Slide[]; thumbnail: NotebookImage | null; truncated: boolean };
// 914,400 a inch
export type Emu = number;
// "#rrggbb", checked by the core
export type Colour = string;
// size in points
export type SlideRun = {
  text: string;
  size: number | null;
  bold: boolean;
  italic: boolean;
  underline: boolean;
  colour: Colour | null;
  font: string | null;
};
export type SlideLayoutParagraph = {
  align: "left" | "center" | "right" | "justify";
  level: number;
  indent: Emu;
  bullet: string | null;
  runs: SlideRun[];
};
export type SlideText = {
  insets: [Emu, Emu, Emu, Emu];
  anchor: "top" | "middle" | "bottom";
  fontScale: number;
  paragraphs: SlideLayoutParagraph[];
};
// rotation in degrees, slide EMUs; one table cell a grid column, a covered one with span and
// rowSpan 0
export type SlideShape = {
  x: Emu;
  y: Emu;
  w: Emu;
  h: Emu;
  rotation: number;
  flipH: boolean;
  flipV: boolean;
} & (
  | {
      kind: "box";
      geometry: "rect" | "roundRect" | "ellipse" | "line" | "other";
      fill: Colour | null;
      line: { colour: Colour; width: Emu } | null;
      text: SlideText | null;
    }
  | { kind: "picture"; part: string; crop: [number, number, number, number] }
  | {
      kind: "table";
      columns: Emu[];
      rows: {
        height: Emu;
        cells: { text: SlideText | null; fill: Colour | null; span: number; rowSpan: number }[];
      }[];
    }
  | { kind: "group"; shapes: SlideShape[] }
  | { kind: "missing"; label: string }
);
export type SlideLayout = {
  number: number;
  hidden: boolean;
  background: { colour: Colour } | { part: string } | null;
  shapes: SlideShape[];
  notes: string | null;
};
export type SlideLayoutDeck = {
  width: Emu;
  height: Emu;
  slides: SlideLayout[];
  truncated: boolean;
};
export type DroppedOpen = { opened: ViewerFile[]; folders: number; refused: number; more: number };

export const viewerOpen = (path: string) => invoke<ViewerFile>("viewer_open", { path });
export const viewerPick = () => invoke<ViewerFile | null>("viewer_pick");
export const viewerClose = (id: string) => invoke<void>("viewer_close", { id });
export const viewerOpenDefault = (id: string) => invoke<void>("viewer_open_default", { id });
export const viewerOpenDropped = (paths: string[]) =>
  invoke<DroppedOpen>("viewer_open_dropped", { paths });

export type OutsideFiles = { paths: string[]; foldersSkipped: number };
export type OpenWithOutcome = { outcome: "opened" | "cancelled" | "unsupported" };
export const outsideFilesTake = () => invoke<OutsideFiles>("outside_files_take");
export const viewerOpenOutside = (path: string) =>
  invoke<ViewerFile>("viewer_open_outside", { path });
export const openWithPick = (id: string) => invoke<OpenWithOutcome>("open_with_pick", { id });

export type LineEnds = "lf" | "crlf" | "mixed" | "none";
// hash: SHA-256, hex
export type EditBase = { hash: string; bytes: number; modifiedMs: number };

export type GitFailCode =
  "signIn" | "diverged" | "rejected" | "hook" | "busy" | "timeout" | "changed" | "other";
export type GitStep =
  | { kind: "done"; summary: string | null; output: string }
  | { kind: "failed"; code: GitFailCode; reason: string; hook: string | null; output: string }
  | { kind: "cancelled" };
export type RepoState = {
  repo: boolean;
  branch: string | null;
  head: string | null;
  unborn: boolean;
  upstream: string | null;
  ahead: number;
  behind: number;
  remotes: string[];
  operation: "merge" | "rebase" | "cherry-pick" | "revert" | "bisect" | null;
  lastMessage: string | null;
  mergeMessage: string | null;
};
export type BranchList = {
  branches: { name: string; current: boolean; upstream: string | null; remote: boolean }[];
  truncated: boolean;
};
export type FileOpOutcome =
  { kind: "done"; from: string | null; to: string } | { kind: "cancelled" };
export type SavedAs =
  { kind: "saved"; id: string; path: string; base: EditBase } | { kind: "cancelled" };
export type FolderState = "known" | "temporary" | "gone" | "elsewhere";
// readOnly: the fixed line
export type EditorText = {
  text: string;
  encoding: TextContent["encoding"];
  lineEnds: LineEnds;
  base: EditBase;
  writable: boolean;
  readOnly: string | null;
};
export type SaveOutcome =
  | { kind: "saved"; base: EditBase }
  | { kind: "conflict"; disk: EditBase | null }
  | { kind: "invalid"; problems: Problem[] }
  | { kind: "cancelled" };
export type FolderEntry = {
  name: string;
  kind: "file" | "folder" | "link";
  inside: boolean;
  repo: boolean;
};
export type FolderList = {
  root: string;
  entries: FolderEntry[];
  total: number;
  unreadable: number;
};
export type SearchQuery = {
  text: string;
  matchCase: boolean;
  wholeWord: boolean;
  regex: boolean;
  include: string | null;
};
export type SearchHit = { line: number; column: number; length: number; text: string; cut: number };
export type SearchFile = { path: string; hits: SearchHit[] };
export type SearchResults = {
  files: SearchFile[];
  matches: number;
  capped: boolean;
  timedOut: boolean;
  error: string | null;
};
export type StatusMark = "added" | "modified" | "deleted" | "renamed" | "typeChanged";
export type StatusEntry = {
  path: string;
  oldPath: string | null;
  staged: StatusMark | null;
  unstaged: StatusMark | null;
  untracked: boolean;
  ignored: boolean;
  conflicted: boolean;
};
export type StatusList = {
  repo: boolean;
  branch: string | null;
  entries: StatusEntry[];
  truncated: boolean;
};
export type DiffSide = "staged" | "unstaged";
// UTF-16 code units
export type Position = { line: number; character: number };
export type Range = { start: Position; end: Position };
// range null: the whole text
export type TextChange = { range: Range | null; text: string };
export type ServerState =
  "none" | "consent" | "notFound" | "starting" | "indexing" | "ready" | "stopped";
export type ServerStatus = {
  group: string;
  folder: string;
  root: string;
  state: ServerState;
  message: string | null;
  progress: number | null;
  program: string | null;
};
export type LspDoc = { docId: string; status: ServerStatus };
export type Diagnostic = {
  range: Range;
  severity: "error" | "warning" | "information" | "hint";
  message: string;
  source: string | null;
  code: string | null;
};
export type DiagnosticsEvent = { docId: string; version: number | null; items: Diagnostic[] };
export type Hover = { markdown: string; range: Range | null };
// known: in a known folder
export type Target = { path: string; range: Range; known: boolean };
export type CompletionItem = {
  label: string;
  kind: string | null;
  detail: string | null;
  documentation: string | null;
  insert: string;
  snippet: boolean;
  range: Range | null;
  sortText: string | null;
  filterText: string | null;
  index: number;
};
export type CompletionList = { items: CompletionItem[]; incomplete: boolean };
export type LanguageInfo = {
  group: string;
  name: string;
  programs: string[];
  found: string | null;
  chosen: string | null;
  hint: string;
};

export const editorDirty = (count: number) => invoke<void>("editor_dirty", { count });
export const editorExit = () => invoke<void>("editor_exit");

// The agent configuration's shared types; the configuration views reach them through
// `config/types.ts` and call the core only through `config/configApi.ts`.
export type Level = "managed" | "commandLine" | "local" | "project" | "user";
export type ItemKind =
  | "settings"
  | "instructions"
  | "memory"
  | "agent"
  | "command"
  | "skill"
  | "outputStyle"
  | "skillFile"
  | "keybindings";
export type ConfigItem = {
  id: string;
  level: Level;
  kind: ItemKind;
  name: string;
  path: string;
  description: string | null;
  problem: string | null;
  readOnly: string | null;
  shadowedBy: Level | null;
  // the plugin's id for an item a plugin brings
  plugin?: string | null;
  // the skill's or importing file's item id
  parent?: string | null;
  // the `@…` text of an import
  importSpec?: string | null;
};
export type LevelInfo = {
  level: Level;
  root: string | null;
  readOnly: string | null;
  items: ConfigItem[];
  truncated: number;
  unreadable: number;
};
// partly: a string with its secret-looking words masked
export type Masked =
  { kind: "plain"; value: unknown } | { kind: "hidden" } | { kind: "partly"; text: string };
export type SettingRow = { path: string; level: Level; value: Masked; overridden: boolean };
export type SettingsView = {
  level: Level;
  itemId: string | null;
  baseHash: string | null;
  rows: SettingRow[];
  problem: string | null;
  secret: boolean;
};
// id: "<settings item id>/<key>", or "<settings item id>/off-<key>" for a hook turned off;
// command masked word by word
export type HookRow = {
  id: string;
  level: Level;
  event: string;
  matcher: string | null;
  type: string;
  command: string;
  commandHidden: boolean;
  timeout: number | null;
  on: boolean;
  editable: boolean;
  runnable: boolean;
  plugin?: string | null;
};
// allHooksOff: every level whose file sets disableAllHooks: true
export type ConfigOverview = {
  folder: string | null;
  levels: LevelInfo[];
  settings: SettingsView[];
  effective: SettingRow[];
  hooks: HookRow[];
  allHooksOff: Level[];
  provenance: string | null;
  status: string | null;
  commandLine: { model: string | null; mode: string | null; profile: string | null } | null;
};
export type ConfigTarget = { level: Level; folder: string | null };
// no value may hold the mask; at a masked path only remove, removeAt, move and replaceHidden
export type SettingsEdit =
  | { op: "set"; path: string[]; value: unknown }
  | { op: "remove"; path: string[] }
  | { op: "insert"; path: string[]; index: number; value: unknown }
  | { op: "removeAt"; path: string[]; index: number }
  | { op: "move"; path: string[]; from: number; to: number }
  | { op: "replaceHidden"; path: string[]; value: string };
export type Problem = { path: string; message: string };
export type Reach = { sessions: number; restart: number; categories: string[] };
// previewId null: there are problems, or the preview is an editor check;
// commands: each code change as "<place>: <text masked word by word>"
export type Preview = {
  previewId: string | null;
  label: string;
  path: string;
  diff: FileDiff;
  problems: Problem[];
  warnings: string[];
  commands: string[];
  reach: Reach;
};
export type ConfigSaved =
  // warning: a key move's warning
  | { kind: "saved"; itemId: string; warning?: string | null }
  | { kind: "conflict" }
  | { kind: "cancelled" }
  | { kind: "invalid"; problems: Problem[] };
export type Backup = { id: string; ms: number; bytes: number };
// command null: keep the hook's command as the file holds it
export type HookInput = {
  event: string;
  matcher: string | null;
  command: string | null;
  timeout: number | null;
};
// stillOpen: an output was still held open after the exit; reading stopped
export type HookRun = {
  code: number | null;
  timedOut: boolean;
  ms: number;
  stdout: string;
  stderr: string;
  stdoutCut: number;
  stderrCut: number;
  outcome: "continues" | "context" | "blocks" | "error";
  decision: string | null;
  stillOpen: boolean;
  // the shell's short label
  shell?: string | null;
};
export type PluginItems = { items: ConfigItem[]; hooks: HookRow[]; status: string | null };
export type DeletedFile = {
  id: string;
  level: Level;
  kind: ItemKind;
  label: string;
  path: string;
  backups: Backup[];
};
export type SampleSession = { key: string; label: string };
// note: the pattern line
export type SessionSample = { sample: string; note: string | null };
export type OtherLevel = "system" | "user" | "project";
export type OtherFile = {
  id: string;
  level: OtherLevel;
  label: string;
  path: string;
  exists: boolean;
  bytes: number | null;
  problem: string | null;
};
// note: the agent documents no configuration files, or null
export type OtherAgent = {
  id: string;
  installed: boolean;
  files: OtherFile[];
  note: string | null;
};
export type OtherAgents = { agents: OtherAgent[] };
export type OtherText = { text: string; masked: number; cut: boolean };
