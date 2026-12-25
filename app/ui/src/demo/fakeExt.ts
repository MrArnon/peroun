import { emit } from "@tauri-apps/api/event";
import type { JobKind, McpServerDetails, PluginActionRequest } from "../extensions/api";
import type { ExtScene } from "./manager";

type Args = Record<string, unknown> | undefined;

const JOBS: Record<string, JobKind> = {
  ext_plugins: "plugins",
  ext_plugin_details: "pluginDetails",
  ext_plugin_action: "pluginAction",
  ext_marketplaces: "marketplaces",
  ext_marketplace_action: "marketplaceAction",
  ext_mcp_list: "mcpList",
  ext_mcp_get: "mcpGet",
  ext_mcp_add: "mcpAdd",
  ext_mcp_remove: "mcpRemove",
  ext_health_run: "healthRun",
};

const STUCK = Symbol("stuck");

/** Starts a job that ends with `result` on the next tick; `STUCK` leaves it running. */
function job(kind: JobKind, id: string, result: unknown): string {
  if (result !== STUCK) {
    setTimeout(() => {
      void emit("ext-job", { jobId: id, kind, state: "done", result, error: null });
    }, 0);
  }
  return id;
}

function pluginAction(ext: ExtScene, req: PluginActionRequest): unknown {
  if (ext.stuck.includes(req.id)) return STUCK;
  if (req.action === "enable" || req.action === "disable") {
    ext.installed = ext.installed.map((p) =>
      p.id === req.id ? { ...p, enabled: req.action === "enable" } : p,
    );
    setTimeout(() => void emit("ext-changed", { what: "plugins" }), 0);
  }
  return { message: "" };
}

// A server without its own details reads as its list row, with no names.
function serverDetails(ext: ExtScene, name: string): McpServerDetails | null {
  const given = ext.serverDetails[name];
  if (given) return given;
  const row = ext.servers.find((s) => s.name === name);
  if (!row) return null;
  const web = row.transport === "http" || row.transport === "sse";
  const [command = null, ...args] = web ? [] : row.target.split(" ");
  return {
    name,
    scope: row.scope ?? "other",
    transport: row.transport,
    command,
    args,
    url: web ? row.target : null,
    envNames: [],
    headerNames: [],
    inKeychain: row.inKeychain,
    status: row.status,
    readOnly: row.readOnly,
  };
}

function jobResult(cmd: string, args: Args, ext: ExtScene, now: number): unknown {
  switch (cmd) {
    case "ext_plugins":
      return {
        installed: ext.installed,
        available: args?.available ? ext.available : [],
        dropped: 0,
      };
    case "ext_plugin_details":
      return ext.pluginDetails[String(args?.id)] ?? { alwaysOn: null, components: [] };
    case "ext_plugin_action":
      return pluginAction(ext, args?.req as PluginActionRequest);
    case "ext_marketplaces":
      return ext.marketplaces;
    case "ext_mcp_list":
      return { servers: ext.servers, checkedAtMs: now };
    case "ext_mcp_get":
      return serverDetails(ext, String(args?.name));
    case "ext_health_run":
      return ext.healthResults;
    default:
      return { message: "" };
  }
}

let jobs = 0;

/** Answers the manager's commands from `ext`; any other command answers `null`. */
export function extCommand(cmd: string, args: Args, ext: ExtScene): unknown {
  const kind = JOBS[cmd];
  if (kind) {
    jobs += 1;
    return job(kind, `demo-job-${jobs}`, jobResult(cmd, args, ext, Date.now()));
  }
  switch (cmd) {
    case "ext_folders":
      return ext.folders;
    case "ext_health_settings":
      return ext.health;
    case "ext_health_pick":
      return null;
    case "ext_install_in_terminal":
    case "ext_agent_terminal":
    case "ext_mcp_login":
      throw { code: "failed", message: "The demo has no terminals." };
    case "ext_sessions_in_folder":
      return [];
    case "agent_mcp_status":
      return ext.live[String(args?.key)] ?? [];
    case "agent_reload_plugins":
      return { held: false, errorCount: 0, mcpAdded: [], mcpRemoved: [] };
    default:
      return null;
  }
}
