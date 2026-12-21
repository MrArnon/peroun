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
