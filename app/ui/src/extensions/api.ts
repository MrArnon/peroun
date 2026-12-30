import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { McpLive, PluginsReloaded } from "../agent-types";

export type { McpLive, McpLiveStatus, PluginsReloaded } from "../agent-types";

export type Scope = "user" | "project" | "local";

export type JobErrorCode =
  | "notFound"
  | "timeout"
  | "tooLarge"
  | "spawn"
  | "failed"
  | "needsTerminal"
  | "declined"
  | "invalidInput"
  | "unknownFolder"
  | "parse"
  | "manyScopes";
export type JobError = { code: JobErrorCode; message: string };

export type JobKind =
  | "plugins"
  | "pluginDetails"
  | "pluginAction"
  | "marketplaces"
  | "marketplaceAction"
  | "mcpList"
  | "mcpGet"
  | "mcpAdd"
  | "mcpRemove"
  | "healthRun";
export type JobState = "queued" | "running" | "done" | "failed";
export type JobEvent = {
  jobId: string;
  kind: JobKind;
  state: JobState;
  result: unknown;
  error: JobError | null;
};
export type Changed = { what: "plugins" | "marketplaces" | "mcp" };

/** The result of a write job: what the agent's command-line tool said. */
export type ActionMessage = { message: string };
/** Set when saved values stayed in the keychain: no record of them, or the delete failed. */
export type RemoveMessage = ActionMessage & { keychain?: "left" | "notDeleted" };

export type PluginScope = "user" | "project" | "local" | "managed" | "other";
export type Plugin = {
  id: string;
  name: string;
  marketplace: string;
  version: string | null;
  scope: PluginScope;
  enabled: boolean;
  description: string | null;
  errors: string[];
  update: string | null;
  projectPath: string | null;
};
export type ContextCost = { everyTurn: number | null; whenInvoked: number | null };
export type AvailablePlugin = {
  id: string;
  name: string;
  marketplace: string;
  version: string | null;
  description: string | null;
  installed: boolean;
  cost: ContextCost | null;
};
export type PluginList = { installed: Plugin[]; available: AvailablePlugin[]; dropped: number };
export type ComponentKind =
  "skill" | "agent" | "command" | "hook" | "mcpServer" | "lspServer" | "other";
export type Component = { kind: ComponentKind; name: string; tokens: number | null };
export type PluginDetails = { alwaysOn: number | null; components: Component[] };
export type PluginAction = "install" | "uninstall" | "enable" | "disable" | "update";
export type PluginActionRequest = {
  action: PluginAction;
  id: string;
  scope?: Scope | null;
  folder?: string | null;
};

export type SourceKind = "gitHub" | "git" | "directory" | "file" | "url" | "other";
export type Marketplace = {
  name: string;
  source: string;
  kind: SourceKind;
  plugins: number | null;
};
export type MarketplaceAction = "add" | "remove" | "update";
export type MarketplaceActionRequest = {
  action: MarketplaceAction;
  name?: string | null;
  source?: string | null;
};

export type McpStatus =
  | "connected"
  | "failed"
  | "needsAuth"
  | "needsApproval"
  | "pending"
  | "disabled"
  | "notChecked"
  | "unknown";
export type Transport = "stdio" | "http" | "sse" | "other";
export type McpScope = "user" | "project" | "local" | "managed" | "plugin" | "other";
export type McpServer = {
  name: string;
  transport: Transport;
  target: string;
  status: McpStatus;
  detail: string | null;
  scope: McpScope | null;
  readOnly: boolean;
  inKeychain: boolean;
};
export type McpList = { servers: McpServer[]; checkedAtMs: number };
export type McpServerDetails = {
  name: string;
  scope: McpScope;
  transport: Transport;
  command: string | null;
  args: string[];
  url: string | null;
  envNames: string[];
  headerNames: string[];
  inKeychain: boolean;
  status: McpStatus | null;
  readOnly: boolean;
};
export type SecretPair = { name: string; value: string };
export type McpAddServer =
  | { kind: "stdio"; command: string; args: string[]; env: SecretPair[] }
  | { kind: "http"; url: string; headers: SecretPair[] }
  | { kind: "sse"; url: string; headers: SecretPair[] }
  | { kind: "json"; json: string };
export type McpAddRequest = {
  name: string;
  scope: Scope;
  folder: string | null;
  server: McpAddServer;
};
export type LoginOpened = { ptyId: string; hint: string | null; via?: "login" | "agent" };

export type HealthCommand = { program: string; args: string[] };
export type HealthSettings = {
  intervalMinutes: number;
  commands: Record<string, HealthCommand>;
};
export type HealthResult = { server: string; healthy: boolean; line: string; ranAtMs: number };

/** Terminals open at this size and resize when they attach. */
export const TERMINAL_SIZE = { cols: 100, rows: 30 } as const;

/** Each returns a job id unless its type says otherwise; follow it with `onExtJob`. */
export const extFolders = () => invoke<string[]>("ext_folders");
export const extPlugins = (folder: string | null, available: boolean) =>
  invoke<string>("ext_plugins", { folder, available });
export const extPluginDetails = (id: string, folder: string | null) =>
  invoke<string>("ext_plugin_details", { id, folder });
export const extPluginAction = (req: PluginActionRequest) =>
  invoke<string>("ext_plugin_action", { req });
export const extMarketplaces = () => invoke<string>("ext_marketplaces");
export const extMarketplaceAction = (req: MarketplaceActionRequest) =>
  invoke<string>("ext_marketplace_action", { req });
/** Opens a terminal and returns its pty id. */
export const extInstallInTerminal = (
  id: string,
  scope: Scope,
  folder: string | null,
  cols: number,
  rows: number,
) => invoke<string>("ext_install_in_terminal", { id, scope, folder, cols, rows });
/** Opens a terminal and returns its pty id. */
export const extAgentTerminal = (folder: string | null, cols: number, rows: number) =>
  invoke<string>("ext_agent_terminal", { folder, cols, rows });
export const extMcpList = (folder: string | null) => invoke<string>("ext_mcp_list", { folder });
export const extMcpGet = (name: string, folder: string | null) =>
  invoke<string>("ext_mcp_get", { name, folder });
export const extMcpAdd = (req: McpAddRequest) => invoke<string>("ext_mcp_add", { req });
/** With no scope the agent finds the server's scope itself. */
export const extMcpRemove = (
  name: string,
  scope: Scope | null,
  folder: string | null,
  inKeychain: boolean,
) => invoke<string>("ext_mcp_remove", { name, scope, folder, inKeychain });
export const extSessionsInFolder = (folder: string) =>
  invoke<string[]>("ext_sessions_in_folder", { folder });
export const extMcpLogin = (
  name: string,
  folder: string | null,
  cols: number,
  rows: number,
  agent?: boolean,
) => invoke<LoginOpened>("ext_mcp_login", { name, folder, cols, rows, agent });
export const extHealthSettings = () => invoke<HealthSettings>("ext_health_settings");
export const extHealthSetInterval = (minutes: number) =>
  invoke<void>("ext_health_set_interval", { minutes });
// The core applies only a higher number than it has seen, so calls that land out of order, or
// from a page before a reload, never undo a later one.
let watchSeq = 0;
export const extHealthWatch = (on: boolean, folder: string | null) => {
  watchSeq = Math.max(watchSeq + 1, Date.now());
  return invoke<void>("ext_health_watch", { on, folder, seq: watchSeq });
};
export const extHealthPick = (server: string) =>
  invoke<HealthCommand | null>("ext_health_pick", { server });
export const extHealthSetArgs = (server: string, args: string[]) =>
  invoke<void>("ext_health_set_args", { server, args });
export const extHealthRemove = (server: string) => invoke<void>("ext_health_remove", { server });
export const extHealthRun = (folder: string | null) => invoke<string>("ext_health_run", { folder });

export const agentMcpStatus = (key: string) => invoke<McpLive[]>("agent_mcp_status", { key });
export const agentMcpReconnect = (key: string, name: string) =>
  invoke<void>("agent_mcp_reconnect", { key, name });
export const agentMcpToggle = (key: string, name: string, enabled: boolean) =>
  invoke<void>("agent_mcp_toggle", { key, name, enabled });
export const agentReloadPlugins = (key: string, force: boolean) =>
  invoke<PluginsReloaded>("agent_reload_plugins", { key, force });

function subscribe<T>(event: string, cb: (payload: T) => void): () => void {
  let active = true;
  let unlisten: (() => void) | null = null;
  listen<T>(event, (e) => {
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

export const onExtJob = (cb: (e: JobEvent) => void) => subscribe("ext-job", cb);
export const onExtChanged = (cb: (e: Changed) => void) => subscribe("ext-changed", cb);
