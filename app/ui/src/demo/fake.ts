import { emit } from "@tauri-apps/api/event";
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import type {
  AccountStatus,
  AgentAccountRow,
  AgentEvent,
  AuthStatus,
  Interrupted,
  NodeStatus,
  PowerView,
} from "../agent-types";
import type {
  AgentHistoryEntry,
  LiveSession,
  NotifyOutcome,
  Profile,
  SessionRow,
  TranscriptItem,
} from "../api";
import { type AgentsFake, agentsCommand, isAgentsCommand } from "./fakeAgents";
import { type ComposerFake, composerCommand, notHandled } from "./fakeComposer";
import { type ConfigFake, isConfigCommand } from "./fakeConfig";
import { makeConfigCommand } from "./fakeConfigCore";
import { type EditorFake, isEditorCommand, makeEditorCommand } from "./fakeEditor";
import { extCommand } from "./fakeExt";
import { makeRelease11Command, type Release11Fake, release11NotHandled } from "./fakeRelease11";
import { isViewerCommand, makeViewerCommand, type ViewerFake } from "./fakeViewer";
import { EMPTY_EXT, type ExtScene } from "./manager";

export type Scene = {
  live: LiveSession[];
  history: Record<string, AgentHistoryEntry[]>;
  repos: string[];
  profiles: Profile[];
  sessions: SessionRow[];
  /** Files that exist, for file links. */
  files: string[];
  /** localStorage entries set before the app starts. */
  storage: Record<string, string>;
  /** The Plugins and MCP manager; empty when not given. */
  ext?: ExtScene;
  /** What the system answers to a session's notification; a test is always sent. */
  notify?: NotifyOutcome;
  composer?: ComposerFake;
  /** The files the viewer commands open; without it they are not answered. */
  viewer?: ViewerFake;
  /** The editor, file, search, git and language commands, the viewer's among them. */
  editor?: EditorFake;
  /** Other agents: their list, listing, sign-in, modes and options. */
  agents?: AgentsFake;
  /** The agent configuration: its files, turned-off hooks and a test-run's result. */
  config?: ConfigFake;
  /** What `navigator.platform` reads (and the user agent names), for another system's look. */
  platform?: string;
  /** Past sessions' transcripts, by session id. */
  transcripts?: Record<string, TranscriptItem[]>;
  /** The 1.1 release's commands: source control, file actions, terminals, folder states. */
  release11?: Release11Fake;
  /** The Node status; found and supported when not given. */
  node?: NodeStatus;
  /** The keep-awake hold; not held when not given. */
  power?: PowerView;
  /** Turns a quit or a crash cut off; none when not given. */
  interrupted?: Interrupted[];
  /** The rows and the connection kind each offers; none when not given. */
  accountRows?: AgentAccountRow[];
  /** An own sign-in row's status, by row id. */
  ownStatus?: Record<string, AuthStatus>;
  /** A default-agent connection's status, by connection id; signed in when not given. */
  connectionStatus?: Record<string, AccountStatus>;
};

const NOT_MINE = Symbol("not mine");
const SIGNED_OUT: AccountStatus = { state: "signedOut", kind: null, routed: null };
const SIGNED_IN: AccountStatus = { state: "signedIn", kind: "subscription", routed: null };

// The connection rows, the own sign-in's tab and statuses, and an agent connection's status.
function connectionsCommand(scene: Scene, cmd: string, args: Args, tabs: { n: number }): unknown {
  switch (cmd) {
    case "agents_account_rows":
      return scene.accountRows ?? [];
    case "agents_own_sign_in": {
      const row = scene.accountRows?.find((r) => r.id === args?.id);
      return { ptyId: `demo-own-${++tabs.n}`, title: `Sign in: ${row?.command ?? args?.id}` };
    }
    case "agents_auth_status":
      return scene.ownStatus?.[String(args?.id)] ?? NOT_MINE;
    case "account_auth_status": {
      const p = scene.profiles.find((x) => x.id === args?.connection);
      if (p?.kind.type === "agentAccount") return SIGNED_OUT;
      // The core always answers; a scene with no account seed has the default agent signed in.
      if (scene.release11?.account) return NOT_MINE;
      return scene.connectionStatus?.[String(args?.connection)] ?? SIGNED_IN;
    }
    default:
      return NOT_MINE;
  }
}

const NODE_OK: NodeStatus = {
  state: "ok",
  path: "/usr/local/bin/node",
  version: "24.1.0",
  major: 24,
  endOfLife: "2028-04-30",
  searched: [],
};

type Args = Record<string, unknown> | undefined;

/** Answers the app's commands from `scene` in place of the Tauri host. */
export function installFake(scene: Scene): void {
  let started = 0;
  let seq = 1000;
  const tabs = { n: 0 };
  const ext = scene.ext ?? structuredClone(EMPTY_EXT);
  const viewer = scene.viewer && makeViewerCommand(scene.viewer);
  const editor = scene.editor && makeEditorCommand(scene.editor);
  const config = scene.config && makeConfigCommand(scene.config, () => scene.live);
  const release11 = scene.release11 && makeRelease11Command(scene.release11, scene.editor);
  // The host answers a command before the agent's events about it arrive.
  const later = (key: string, event: AgentEvent) => {
    const n = ++seq;
    // A scene that ends first has taken the fake host down with it.
    setTimeout(() => sendAgentEvent(key, event, n).catch(() => {}), 30 + (n - 1000) * 10);
  };
  if (scene.platform) {
    const platform = scene.platform;
    Object.defineProperty(navigator, "platform", { configurable: true, get: () => platform });
    const agent = `Mozilla/5.0 (${platform})`;
    Object.defineProperty(navigator, "userAgent", { configurable: true, get: () => agent });
  }
  mockWindows("main");
  mockIPC(
    (cmd, payload) => {
      const args = payload as Args;
      const connections = connectionsCommand(scene, cmd, args, tabs);
      if (connections !== NOT_MINE) return connections;
      const own = release11?.(cmd, args);
      if (release11 && !release11NotHandled(own)) return own;
      switch (cmd) {
        case "agent_list":
          return scene.live;
        case "agent_history":
          return scene.history[String(args?.key)] ?? [];
        case "agent_start":
          started += 1;
          return `demo-new-${started}`;
        case "known_repos":
          return scene.repos;
        case "profiles_list":
          return scene.profiles;
        case "profile_save": {
          const p = args?.profile as Profile;
          scene.profiles = [...scene.profiles.filter((x) => x.id !== p.id), p];
          return null;
        }
        case "profile_delete":
          scene.profiles = scene.profiles.filter((x) => x.id !== args?.id);
          return null;
        case "usable_folders":
          return args?.paths ?? [];
        case "resolve_path": {
          const cwd = String(args?.cwd);
          const path = String(args?.path);
          const abs = path.startsWith("/") ? path : `${cwd}/${path}`;
          return abs.startsWith(`${cwd}/`) && scene.files.includes(abs) ? abs : null;
        }
        case "list_sessions":
          return scene.sessions;
        case "get_transcript":
          return scene.transcripts?.[String(args?.id)] ?? [];
        case "search_sessions":
        case "session_children":
        case "pty_list":
          return [];
        case "open_with_pick":
          return { outcome: "opened" };
        case "outside_files_take":
          return { paths: [], foldersSkipped: 0 };
        case "index_status":
          return {
            indexing: false,
            filesDone: scene.sessions.length,
            filesTotal: scene.sessions.length,
            sessions: scene.sessions.length,
            lastError: null,
          };
        case "worktree_create":
          return { path: "/work/demo/alpha-worktree", branch: "demo/worktree" };
        case "plugin:window|is_focused":
          return true;
        case "node_status":
          return scene.node ?? NODE_OK;
        case "power_state":
          return scene.power ?? { held: false, working: 0, note: null };
        case "interrupted_list":
          return scene.interrupted ?? [];
        case "activity_report":
        case "interrupted_dismiss":
          return null;
        case "notify_send":
          return args?.kind === "test"
            ? { outcome: "sent" }
            : (scene.notify ?? { outcome: "sent" });
        default: {
          if (config && isConfigCommand(cmd)) return config(cmd, args);
          if (editor && isEditorCommand(cmd)) return editor(cmd, args);
          if (scene.agents && isAgentsCommand(cmd))
            return agentsCommand(cmd, args, scene.agents, later);
          if (viewer && isViewerCommand(cmd)) return viewer(cmd, args);
          const answer = composerCommand(cmd, args, scene.composer ?? {}, scene.live, later);
          return notHandled(answer) ? extCommand(cmd, args, ext) : answer;
        }
      }
    },
    { shouldMockEvents: true },
  );
}

export const sendAgentEvent = (sessionKey: string, event: AgentEvent, seq: number) =>
  emit("agent-event", { sessionKey, event, seq });
