import type { FileDiff } from "../../src/api";
import type {
  ConfigItem,
  ConfigOverview,
  ItemKind,
  Level,
  LevelInfo,
  Masked,
  Preview,
  SettingsEdit,
  SettingsView,
} from "../../src/config/types";

export const FOLDER = "/fake/work";
export const MANAGED_LINE = "Managed settings are read-only";

export const plain = (value: unknown): Masked => ({ kind: "plain", value });
export const hidden = (): Masked => ({ kind: "hidden" });
export const partly = (text: string): Masked => ({ kind: "partly", text });

export function settingsView(
  level: Level,
  rows: Array<[string, Masked]>,
  over: Partial<SettingsView> = {},
): SettingsView {
  return {
    level,
    itemId: `cfg-settings-${level}`,
    baseHash: `fake-hash-${level}`,
    rows: rows.map(([path, value]) => ({ path, level, value, overridden: false })),
    problem: null,
    secret: rows.some(([, value]) => value.kind !== "plain"),
    ...over,
  };
}

export function item(
  id: string,
  level: Level,
  kind: ItemKind,
  name: string,
  over: Partial<ConfigItem> = {},
): ConfigItem {
  return {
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
  };
}

const ROOTS: Record<Level, string | null> = {
  managed: "/fake/managed",
  commandLine: null,
  local: "/fake/work/.claude",
  project: "/fake/work/.claude",
  user: "/home/fake/.claude",
};

function levelInfo(level: Level, items: ConfigItem[]): LevelInfo {
  return {
    level,
    root: ROOTS[level],
    readOnly: level === "managed" ? MANAGED_LINE : null,
    items: items.filter((i) => i.level === level),
    truncated: 0,
    unreadable: 0,
  };
}

export function overview(
  settings: SettingsView[],
  opts: { folder?: string | null; items?: ConfigItem[] } = {},
): ConfigOverview {
  const folder = opts.folder === undefined ? FOLDER : opts.folder;
  const levels: Level[] =
    folder === null ? ["managed", "user"] : ["managed", "local", "project", "user"];
  const items = opts.items ?? [];
  return {
    folder,
    levels: levels.map((level) => levelInfo(level, items)),
    settings: levels.map(
      (level) => settings.find((s) => s.level === level) ?? settingsView(level, []),
    ),
    effective: [],
    hooks: [],
    allHooksOff: [],
    provenance: null,
    status: null,
    commandLine: null,
  };
}

export const diff = (): FileDiff => ({
  path: "settings.json",
  status: "modified",
  binary: false,
  tooLarge: false,
  hunks: [
    {
      id: "0000000000000000",
      oldStart: 1,
      oldLines: 3,
      newStart: 1,
      newLines: 3,
      header: "@@ -1,3 +1,3 @@",
      lines: [
        { op: " ", text: "{", oldNo: 1, newNo: 1 },
        { op: "-", text: '  "model": "fake-model-a"', oldNo: 2, newNo: null },
        { op: "+", text: '  "model": "fake-model-b"', oldNo: null, newNo: 2 },
        { op: " ", text: "}", oldNo: 3, newNo: 3 },
      ],
    },
  ],
});

export function preview(over: Partial<Preview> = {}): Preview {
  return {
    previewId: "fake-preview-1",
    label: "settings.json",
    path: "/fake/work/.claude/settings.json",
    diff: diff(),
    problems: [],
    warnings: [],
    commands: [],
    reach: { sessions: 0, restart: 0, categories: [] },
    ...over,
  };
}

type Tree = Record<string, unknown>;

export function applyEdits(base: Tree, edits: SettingsEdit[]): Tree {
  const out = structuredClone(base);
  for (const edit of edits) {
    const keys = [...edit.path];
    const last = keys.pop() as string;
    let node: Tree = out;
    for (const key of keys) {
      if (typeof node[key] !== "object" || node[key] === null) node[key] = {};
      node = node[key] as Tree;
    }
    if (edit.op === "set" || edit.op === "replaceHidden") node[last] = edit.value;
    else if (edit.op === "remove") delete node[last];
    else throw new Error(`applyEdits does not take ${edit.op}`);
  }
  return out;
}
