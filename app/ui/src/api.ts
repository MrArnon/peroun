import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type SessionRow = {
  id: string;
  parentId: string | null;
  title: string;
  cwd: string | null;
  gitBranch: string | null;
  updatedMs: number | null;
  userMessages: number;
  childCount: number;
};

export type MatchField = "title" | "prompt" | "file";

export type SearchHit = {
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
};

export type TranscriptItem =
  | { kind: "user"; text: string; ts: number | null }
  | { kind: "assistant"; text: string; ts: number | null }
  | { kind: "toolCall"; name: string; summary: string; ts: number | null }
  | { kind: "toolResult"; text: string; isError: boolean }
  | { kind: "malformed" };

export const listSessions = (q: ListQuery): Promise<SessionRow[]> => invoke("list_sessions", { q });

export const searchSessions = (text: string, limit: number): Promise<SearchHit[]> =>
  invoke("search_sessions", { text, limit });

export const sessionChildren = (id: string): Promise<SessionRow[]> =>
  invoke("session_children", { id });

export const getTranscript = (id: string): Promise<TranscriptItem[]> =>
  invoke("get_transcript", { id });

export const sessionParent = (id: string): Promise<string | null> =>
  invoke("session_parent", { id });

export const indexStatus = (): Promise<IndexStatus> => invoke("index_status");

export function onIndexUpdated(cb: () => void): () => void {
  let active = true;
  let unlisten: (() => void) | null = null;
  listen("index-updated", () => {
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
export type PtyInfo = { id: string; sessionId: string; exited: number | null };
export const ptyList = () => invoke<PtyInfo[]>("pty_list");
export const ptyClose = (id: string) => invoke<void>("pty_close", { id });
export const onPtyData = (cb: (p: PtyData) => void) =>
  listen<PtyData>("pty-data", (e) => cb(e.payload));
export const onPtyExit = (cb: (p: PtyExit) => void) =>
  listen<PtyExit>("pty-exit", (e) => cb(e.payload));
