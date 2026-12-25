import { cleanLine, hasHidden } from "../clean.js";
import type { RewindResult } from "../protocol.js";

export type SessionEntry = { type: string; uuid: string; message?: unknown };

export type SessionFns = {
  getSessionMessages(id: string, o: { dir: string }): Promise<SessionEntry[]>;
  forkSession(
    id: string,
    o: { dir: string; upToMessageId: string },
  ): Promise<{ sessionId: string }>;
};

export const MAX_REWIND_FILES = 200;
const MAX_ERROR_BYTES = 300;
const MAX_PATH_BYTES = 1024;

export const FORK_NOT_STARTED = "The session has not started yet";
export const FORK_NOT_SAVED = "This message is not in the saved conversation yet";
export const FORK_FAILED = "Could not fork the session";

const SESSION_ID = /^[0-9a-f-]{36}$/;

type Dict = Record<string, unknown>;

const isDict = (v: unknown): v is Dict => typeof v === "object" && v !== null;

const count = (v: unknown): number =>
  Number.isSafeInteger(v) && (v as number) >= 0 ? (v as number) : 0;

// Paths pass unchanged so the core can resolve them; one it could not is left out of the list
// but still counted, so the consent dialog's count stays exact.
function listedPaths(v: unknown): { paths: string[]; total: number } {
  const paths: string[] = [];
  let total = 0;
  if (!Array.isArray(v)) return { paths, total };
  for (const p of v) {
    if (typeof p !== "string" || p === "") continue;
    total++;
    const shown = Buffer.byteLength(p, "utf8") <= MAX_PATH_BYTES && !hasHidden(p);
    if (shown && paths.length < MAX_REWIND_FILES) paths.push(p);
  }
  return { paths, total };
}

export function toRewindResult(raw: unknown, dryRun: boolean): RewindResult {
  const r = isDict(raw) ? raw : {};
  const error = typeof r.error === "string" ? cleanLine(r.error, MAX_ERROR_BYTES) : "";
  const { paths, total } = listedPaths(r.filesChanged);
  return {
    canRewind: r.canRewind === true,
    error: error === "" ? null : error,
    filesChanged: paths,
    filesTotal: total,
    insertions: count(r.insertions),
    deletions: count(r.deletions),
    skipped: count(dryRun ? r.skippedForFailedBackup : r.skippedLinks),
  };
}

const isToolResult = (message: unknown): boolean => {
  const content = isDict(message) ? message.content : undefined;
  return Array.isArray(content) && content.some((b) => isDict(b) && b.type === "tool_result");
};

/** Where a fork before a prompt ends: the entry just before it, or nothing for the first. */
export function forkPoint(
  messages: SessionEntry[],
  uuid: string,
): { found: false } | { found: true; upTo: string | null } {
  const index = messages.findIndex(
    (m) => isDict(m) && m.type === "user" && m.uuid === uuid && !isToolResult(m.message),
  );
  if (index < 0) return { found: false };
  if (index === 0) return { found: true, upTo: null };
  const before = messages[index - 1]?.uuid;
  return typeof before === "string" ? { found: true, upTo: before } : { found: false };
}

/** Errors carry only the texts above; SDK text can echo paths and tokens. */
export async function forkBefore(
  fns: SessionFns,
  agentSessionId: string | null,
  dir: string,
  uuid: string,
): Promise<string | null> {
  if (agentSessionId === null) throw new Error(FORK_NOT_STARTED);
  let messages: unknown;
  try {
    messages = await fns.getSessionMessages(agentSessionId, { dir });
  } catch {
    throw new Error(FORK_FAILED);
  }
  if (!Array.isArray(messages)) throw new Error(FORK_FAILED);
  const point = forkPoint(messages as SessionEntry[], uuid);
  if (!point.found) throw new Error(FORK_NOT_SAVED);
  if (point.upTo === null) return null;
  let forked: unknown;
  try {
    forked = await fns.forkSession(agentSessionId, { dir, upToMessageId: point.upTo });
  } catch {
    throw new Error(FORK_FAILED);
  }
  const id = isDict(forked) ? forked.sessionId : undefined;
  if (typeof id !== "string" || !SESSION_ID.test(id)) throw new Error(FORK_FAILED);
  return id;
}
