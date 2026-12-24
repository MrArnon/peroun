import type { AgentSession } from "../backend.js";
import { cleanLine } from "../clean.js";
import {
  MCP_LIVE_STATUSES,
  type McpLive,
  type McpLiveStatus,
  type PluginsReloaded,
} from "../protocol.js";

export const MAX_LIVE_ROWS = 200;
export const SESSION_CLOSED = "session is closed";
const MAX_RELOADED_NAMES = 100;
const NAME_BYTES = 200;
const SHORT_BYTES = 64;
// The host redacts the whole error and then bounds it, so this cut only caps the payload.
const ERROR_BYTES = 65_536;
const ELLIPSIS = "…";

/** The host force-masks the last word of text over the bound that ends in an ellipsis. A cut
 *  that lands at or under the bound would escape that, so it drops the partial word instead. */
function cutError(s: string): string {
  const text = cleanLine(s, Number.POSITIVE_INFINITY);
  if (Buffer.byteLength(text, "utf8") <= ERROR_BYTES) return text;
  let bytes = 0;
  let head = "";
  let rest = "";
  for (const ch of text) {
    const n = Buffer.byteLength(ch, "utf8");
    if (bytes + n > ERROR_BYTES) {
      rest = ch;
      break;
    }
    bytes += n;
    head += ch;
  }
  if (bytes + Buffer.byteLength(ELLIPSIS, "utf8") > ERROR_BYTES) return head + ELLIPSIS;
  if (rest !== " ") head = head.slice(0, Math.max(0, head.lastIndexOf(" ")));
  return head.trimEnd() + ELLIPSIS;
}

const isObject = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

const short = (v: unknown): string | null =>
  typeof v === "string" ? cleanLine(v, SHORT_BYTES) : null;

const isStatus = (v: unknown): v is McpLiveStatus =>
  typeof v === "string" && (MCP_LIVE_STATUSES as readonly string[]).includes(v);

/** Reads only the fields Peroun shows; `config`, the tools' contents and `_meta` stay unread. */
export function toLive(row: unknown): McpLive | null {
  if (!isObject(row) || typeof row.name !== "string") return null;
  const name = cleanLine(row.name, NAME_BYTES);
  if (name === "") return null;
  const error = row.error;
  const info = row.serverInfo;
  return {
    name,
    status: isStatus(row.status) ? row.status : "unknown",
    source: short(row.source),
    scope: short(row.scope),
    error: typeof error === "string" && error !== "" ? cutError(error) : null,
    toolCount: Array.isArray(row.tools) ? row.tools.length : 0,
    serverVersion: isObject(info) ? short(info.version) : null,
  };
}

const names = (v: unknown): string[] =>
  Array.isArray(v)
    ? v
        .filter((n): n is string => typeof n === "string")
        .map((n) => cleanLine(n, NAME_BYTES))
        .filter((n) => n !== "")
        .slice(0, MAX_RELOADED_NAMES)
    : [];

export function toReloaded(response: unknown): PluginsReloaded {
  const r = isObject(response) ? response : {};
  const count = r.error_count;
  const impact = isObject(r.cache_impact) ? r.cache_impact : {};
  return {
    held: r.held === true,
    errorCount: Number.isSafeInteger(count) && (count as number) >= 0 ? (count as number) : 0,
    mcpAdded: names(impact.mcp_servers_added),
    mcpRemoved: names(impact.mcp_servers_removed),
  };
}

export function toLiveRows(rows: unknown): McpLive[] {
  if (!Array.isArray(rows)) return [];
  const out: McpLive[] = [];
  for (const row of rows) {
    if (out.length >= MAX_LIVE_ROWS) break;
    const live = toLive(row);
    if (live) out.push(live);
  }
  return out;
}

type McpQuery = {
  mcpServerStatus?(): Promise<unknown>;
  reconnectMcpServer?(name: string): Promise<void>;
  toggleMcpServer?(name: string, enabled: boolean): Promise<void>;
  reloadPlugins?(options: {
    holdOnCacheImpact?: boolean;
    refuseIfBusy?: boolean;
  }): Promise<unknown>;
};

type McpMethods = Pick<AgentSession, "mcpStatus" | "mcpReconnect" | "mcpToggle" | "reloadPlugins">;

/** Only the methods the SDK query has, so a missing one reads as not supported. */
export function mcpMethods(q: McpQuery, assertOpen: () => void): McpMethods {
  const out: McpMethods = {};
  if (typeof q.mcpServerStatus === "function") {
    const status = q.mcpServerStatus.bind(q);
    out.mcpStatus = async () => {
      assertOpen();
      return toLiveRows(await status());
    };
  }
  if (typeof q.reconnectMcpServer === "function") {
    const reconnect = q.reconnectMcpServer.bind(q);
    out.mcpReconnect = async (name) => {
      assertOpen();
      await reconnect(name);
    };
  }
  if (typeof q.toggleMcpServer === "function") {
    const toggle = q.toggleMcpServer.bind(q);
    out.mcpToggle = async (name, enabled) => {
      assertOpen();
      await toggle(name, enabled);
    };
  }
  if (typeof q.reloadPlugins === "function") {
    const reload = q.reloadPlugins.bind(q);
    out.reloadPlugins = async (force) => {
      assertOpen();
      const options = force
        ? { refuseIfBusy: true }
        : { holdOnCacheImpact: true, refuseIfBusy: true };
      return toReloaded(await reload(options));
    };
  }
  return out;
}
