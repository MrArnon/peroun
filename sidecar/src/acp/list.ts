import type { AgentDescription, AgentLaunch, ListedSession, Listing } from "../protocol.js";
import {
  type AgentConnection,
  type ConnectionDeps,
  checkVersion,
  INITIALIZE_PARAMS,
  openAgent,
  RpcError,
} from "./connection.js";
import { decodeAgentInfo, decodeAuthMethods, decodeCapabilities } from "./decode-common.js";
import { clean, cut } from "./limits.js";
import {
  MAX_LIST_PAGES,
  MAX_LISTED_SESSIONS,
  MAX_LISTED_TITLE_CHARS,
  MAX_PATH_CHARS,
  SESSION_ID,
  TEXT,
  TIMEOUTS_MS,
  type Timeouts,
} from "./types.js";
import { clientVersion } from "./version.js";

const BACKEND_ERROR = -32000;

type Json = Record<string, unknown>;
const isObject = (v: unknown): v is Json =>
  typeof v === "object" && v !== null && !Array.isArray(v);
const reasonOf = (e: unknown) => (e instanceof Error ? e.message : String(e));

type Opened = { conn: AgentConnection; init: Json; timeouts: Timeouts };
/** `env`: the sidecar's environment as it started, before the bundled library changes it. */
export type ToolDeps = ConnectionDeps & { env?: NodeJS.ProcessEnv };

/**
 * Starts the agent, runs `initialize` and `use`, and settles only once the agent has stopped.
 * A failure after the start rejects with `failure(reason)`; a full process cap rejects as it is.
 */
export async function withAgent<T>(
  agent: AgentLaunch,
  cwd: string,
  deps: ToolDeps,
  failure: (reason: string) => string,
  use: (opened: Opened) => Promise<T>,
): Promise<T> {
  const conn = openAgent(agent, cwd, deps.env ?? process.env, deps);
  const timeouts = { ...TIMEOUTS_MS, ...deps.timeouts };
  try {
    const init = await conn.request(
      "initialize",
      INITIALIZE_PARAMS(clientVersion()),
      timeouts.initialize,
    );
    const refused = checkVersion(init);
    if (refused !== null) throw new Error(refused);
    return await use({ conn, init: init as Json, timeouts });
  } catch (e) {
    throw new RpcError(BACKEND_ERROR, failure(reasonOf(e)));
  } finally {
    await conn.stop();
  }
}

const DRIVE_FOLDER = /^[A-Za-z]:[\\/]/;
const ISO_DATE =
  /^\d{4}-\d{2}-\d{2}(?:T\d{2}:\d{2}(?::\d{2}(?:\.\d+)?)?(?:Z|[+-]\d{2}:?\d{2})?)?$/i;

/** A plain local folder: a drive path on Windows, elsewhere a `/` path that is not `//`. */
function isPlainFolder(cwd: string, windows: boolean): boolean {
  if (windows) return DRIVE_FOLDER.test(cwd);
  return cwd.startsWith("/") && !cwd.startsWith("//");
}

function parseDate(value: unknown): number | null {
  if (typeof value !== "string" || !ISO_DATE.test(value)) return null;
  const ms = Date.parse(value);
  return Number.isFinite(ms) ? ms : null;
}

function decodeEntry(value: unknown, windows: boolean): ListedSession | null {
  if (!isObject(value)) return null;
  const { sessionId, cwd } = value;
  if (typeof sessionId !== "string" || !SESSION_ID.test(sessionId)) return null;
  if (typeof cwd !== "string" || cut(cwd, MAX_PATH_CHARS) !== cwd) return null;
  if (!isPlainFolder(cwd, windows)) return null;
  const title =
    typeof value.title === "string" ? clean(cut(value.title, MAX_LISTED_TITLE_CHARS)) : "";
  return {
    sessionId,
    cwd,
    title: title === "" ? null : title,
    updatedMs: parseDate(value.updatedAt),
  };
}

/** The agent's own sessions for `cwd`, from a short-lived process. */
export async function listSessions(
  agent: AgentLaunch,
  cwd: string,
  deps: ToolDeps = {},
): Promise<Listing> {
  const windows = (deps.platform ?? process.platform) === "win32";
  return withAgent(agent, cwd, deps, TEXT.cannotList, async ({ conn, init, timeouts }) => {
    const listing: Listing = { supported: false, sessions: [], truncated: false, dropped: 0 };
    if (!decodeCapabilities(init.agentCapabilities).listSessions) return listing;
    listing.supported = true;
    const seen = new Set<string>();
    const deadline = Date.now() + timeouts.list;
    let cursor: string | null = null;
    for (let page = 0; page < MAX_LIST_PAGES; page++) {
      let answer: unknown;
      try {
        answer = await conn.request(
          "session/list",
          cursor === null ? {} : { cursor },
          Math.max(0, deadline - Date.now()),
        );
      } catch (e) {
        if (page === 0) throw e;
        listing.truncated = true;
        return listing;
      }
      const entries = isObject(answer) && Array.isArray(answer.sessions) ? answer.sessions : [];
      const next = isObject(answer) ? answer.nextCursor : undefined;
      for (const value of entries) {
        if (listing.sessions.length >= MAX_LISTED_SESSIONS) {
          listing.truncated = true;
          return listing;
        }
        const session = decodeEntry(value, windows);
        if (session === null || seen.has(session.sessionId)) {
          listing.dropped++;
          continue;
        }
        seen.add(session.sessionId);
        listing.sessions.push(session);
      }
      if (typeof next !== "string" || next === "") return listing;
      if (listing.sessions.length >= MAX_LISTED_SESSIONS) break;
      cursor = next;
    }
    listing.truncated = true;
    return listing;
  });
}

/** What the agent says about itself in `initialize`. */
export async function describe(
  agent: AgentLaunch,
  cwd: string,
  deps: ToolDeps = {},
): Promise<AgentDescription> {
  return withAgent(
    agent,
    cwd,
    deps,
    (reason) => reason,
    async ({ init }) => {
      const { name, version } = decodeAgentInfo(init.agentInfo);
      const caps = decodeCapabilities(init.agentCapabilities);
      return {
        protocolVersion: init.protocolVersion as number,
        name,
        version,
        loadSession: caps.loadSession,
        listSessions: caps.listSessions,
        resumeSession: caps.resumeSession,
        closeSession: caps.closeSession,
        images: caps.images,
        authMethods: decodeAuthMethods(init.authMethods),
        authStatus: caps.authStatus,
        logout: caps.logout,
      };
    },
  );
}
