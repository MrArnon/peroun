import type { HealthResult, McpLive, McpScope, McpServer, McpStatus, Transport } from "../api";
import type { StatusKind } from "../parts/StatusShape";

export type Check = { servers: McpServer[]; checkedAtMs: number; health: HealthResult[] };

/** Checks are kept for the app run, by folder ("" is Everywhere). */
export const checks = new Map<string, Check>();
export const folderKey = (folder: string | null) => folder ?? "";

export const STATUS: Record<McpStatus, { kind: StatusKind; text: string }> = {
  connected: { kind: "ok", text: "Connected" },
  failed: { kind: "problem", text: "Failed" },
  needsAuth: { kind: "attention", text: "Needs sign-in" },
  needsApproval: { kind: "attention", text: "Needs approval" },
  pending: { kind: "busy", text: "Starting" },
  disabled: { kind: "off", text: "Off" },
  notChecked: { kind: "unknown", text: "Not checked" },
  unknown: { kind: "unknown", text: "Unknown" },
};

/** A status this build does not know reads as Unknown. */
export const knownStatus = (s: McpStatus): McpStatus => (Object.hasOwn(STATUS, s) ? s : "unknown");

const FROM_LIVE: Record<McpLive["status"], McpStatus> = {
  failed: "failed",
  "needs-auth": "needsAuth",
  pending: "pending",
  connected: "connected",
  disabled: "disabled",
  unknown: "unknown",
};

const LIVE_ORDER: McpLive["status"][] = [
  "failed",
  "needs-auth",
  "pending",
  "connected",
  "disabled",
  "unknown",
];

const rank = (s: McpLive["status"]) => {
  const i = LIVE_ORDER.indexOf(s);
  return i < 0 ? LIVE_ORDER.length : i;
};

export const liveStatus = (row: McpLive): McpStatus =>
  Object.hasOwn(FROM_LIVE, row.status) ? FROM_LIVE[row.status] : "unknown";

export const TRANSPORT: Record<Transport, string> = {
  stdio: "program",
  http: "http",
  sse: "sse",
  other: "other",
};

export const SCOPE_BADGE: Partial<Record<McpScope, string>> = {
  user: "You",
  project: "Project",
  local: "Local",
  plugin: "Plugin",
  managed: "Managed",
};

export const SCOPE_PHRASE: Record<McpScope, string> = {
  user: "yours, every folder",
  project: "everyone in this folder",
  local: "yours, in this folder",
  plugin: "from a plugin",
  managed: "set by your organisation",
  other: "other",
};

export const NOT_TRUSTED =
  "this folder is not trusted yet. Open a session in it and trust the folder.";
export const APPROVE_HINT = "Approve it in a terminal session in this folder.";
export const MANY_SCOPES = "This server is set up in more than one scope.";

export type RemoveOutcome =
  { kind: "removed" } | { kind: "failed" } | { kind: "manyScopes"; message: string };

export type Badge = {
  status: McpStatus | null;
  kind: StatusKind;
  text: string;
  source: "live" | "check" | "health";
  sessions: number;
  detail: string | null;
};

/** The badge's source, newest first: open sessions, the last check, the health command. */
export function badgeFor(
  server: McpServer,
  live: ReadonlyMap<string, McpLive[]>,
  health: readonly HealthResult[],
): Badge {
  const rows = [...live.values()].flatMap((list) => list.filter((r) => r.name === server.name));
  const worst = [...rows].sort((a, b) => rank(a.status) - rank(b.status))[0];
  // A session waits for the approval the check reported: that is not Starting.
  const waiting = worst?.status === "pending" && server.status === "needsApproval";
  if (worst && !waiting) {
    const status = liveStatus(worst);
    return {
      status,
      ...STATUS[status],
      source: "live",
      sessions: rows.length,
      detail: worst.error,
    };
  }
  const failed = health.find((h) => h.server === server.name && !h.healthy);
  if (server.status === "unknown" && failed) {
    return {
      status: null,
      kind: "problem",
      text: "Health command failed",
      source: "health",
      sessions: 0,
      detail: failed.line || null,
    };
  }
  const status = knownStatus(server.status);
  return {
    status,
    ...STATUS[status],
    source: "check",
    sessions: 0,
    detail: server.detail,
  };
}

export function ago(atMs: number, nowMs: number): string {
  const minutes = Math.floor(Math.max(0, nowMs - atMs) / 60_000);
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${minutes} min ago`;
  return `${Math.floor(minutes / 60)} h ago`;
}

export const sessionsText = (n: number) => `in ${n} open session${n === 1 ? "" : "s"}`;

export const pluginOf = (name: string) => name.split(":")[1] || name;

export const lastSegment = (path: string) =>
  path
    .split(/[\\/]+/)
    .filter(Boolean)
    .at(-1) ?? path;

export const isWeb = (t: Transport) => t === "http" || t === "sse";
