import type {
  ConfigItem,
  ConfigOverview,
  HookRow,
  Level,
  LevelInfo,
  SettingRow,
  SettingsView,
} from "../../src/config/types";

export const FOLDER = "/fake/alpha";

export const TEXT_MANAGED = "Managed settings are read-only";
export const TEXT_LINKS_OUT = "This file links outside the agent's folders; edit it where it lives";
export const TEXT_SECRET_FILE =
  "This file holds values that look like secrets, so it opens only in the forms";
export const TEXT_FALLBACK =
  "The agent's own order could not be read; this is the documented order";
export const TEXT_SET_EACH_SESSION =
  "Set for each session: the model, mode and connection you choose when you start one";
export const TEXT_OTHER_AGENTS = "Other agents keep their own configuration.";

export const LEVEL_WORDS: Record<Level, string> = {
  managed: "Managed",
  commandLine: "Command line",
  local: "Local",
  project: "Project",
  user: "User",
};

export const item = (
  id: string,
  level: Level,
  kind: ConfigItem["kind"],
  name: string,
  over: Partial<ConfigItem> = {},
): ConfigItem => ({
  id,
  level,
  kind,
  name,
  path: `/fake/${level}/${name}`,
  description: null,
  problem: null,
  readOnly: null,
  shadowedBy: null,
  ...over,
});

export const levelInfo = (
  level: Level,
  root: string | null,
  items: ConfigItem[] = [],
  over: Partial<LevelInfo> = {},
): LevelInfo => ({ level, root, readOnly: null, items, truncated: 0, unreadable: 0, ...over });

export const row = (
  path: string,
  level: Level,
  value: SettingRow["value"],
  overridden = false,
): SettingRow => ({ path, level, value, overridden });

export const plain = (value: unknown): SettingRow["value"] => ({ kind: "plain", value });

export const settingsView = (
  level: Level,
  itemId: string | null,
  rows: SettingRow[],
  over: Partial<SettingsView> = {},
): SettingsView => ({
  level,
  itemId,
  baseHash: itemId ? `fake-hash-${itemId}` : null,
  rows,
  problem: null,
  secret: false,
  ...over,
});

export const hook = (
  id: string,
  level: Level,
  event: string,
  command: string,
  over: Partial<HookRow> = {},
): HookRow => ({
  id,
  level,
  event,
  matcher: null,
  type: "command",
  command,
  commandHidden: false,
  timeout: null,
  on: true,
  editable: true,
  runnable: true,
  ...over,
});

export const overview = (over: Partial<ConfigOverview> = {}): ConfigOverview => ({
  folder: FOLDER,
  levels: [
    levelInfo("managed", "/fake/managed", [], { readOnly: TEXT_MANAGED }),
    levelInfo("commandLine", null),
    levelInfo("local", "/fake/alpha/.agent", [
      item("cfg-3", "local", "settings", "settings.local.json"),
    ]),
    levelInfo("project", FOLDER, [item("cfg-2", "project", "settings", "settings.json")]),
    levelInfo("user", "/fake/home/.agent", [item("cfg-1", "user", "settings", "settings.json")]),
  ],
  settings: [
    settingsView("local", "cfg-3", []),
    settingsView("project", "cfg-2", []),
    settingsView("user", "cfg-1", []),
  ],
  effective: [],
  hooks: [],
  allHooksOff: [],
  provenance: null,
  status: null,
  commandLine: null,
  ...over,
});
