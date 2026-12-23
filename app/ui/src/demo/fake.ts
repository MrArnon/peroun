import { emit } from "@tauri-apps/api/event";
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import type { AgentEvent } from "../agent-types";
import type { AgentHistoryEntry, LiveSession, Profile, SessionRow } from "../api";

export type Scene = {
  live: LiveSession[];
  history: Record<string, AgentHistoryEntry[]>;
  repos: string[];
  profiles: Profile[];
  sessions: SessionRow[];
};

type Args = Record<string, unknown> | undefined;

/** Answers the app's commands from `scene` in place of the Tauri host. */
export function installFake(scene: Scene): void {
  let started = 0;
  mockWindows("main");
  mockIPC(
    (cmd, payload) => {
      const args = payload as Args;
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
        case "list_sessions":
          return scene.sessions;
        case "search_sessions":
        case "session_children":
        case "get_transcript":
        case "pty_list":
          return [];
        case "index_status":
          return {
            indexing: false,
            filesDone: scene.sessions.length,
            filesTotal: scene.sessions.length,
            sessions: scene.sessions.length,
            lastError: null,
          };
        case "worktree_create":
          return { path: "/work/alpha-worktree", branch: "demo/worktree" };
        case "plugin:window|is_focused":
          return true;
        default:
          return null;
      }
    },
    { shouldMockEvents: true },
  );
}

export const sendAgentEvent = (sessionKey: string, event: AgentEvent, seq: number) =>
  emit("agent-event", { sessionKey, event, seq });
