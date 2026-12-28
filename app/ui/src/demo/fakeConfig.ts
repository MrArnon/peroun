import type { LiveSession } from "../api";
import type {
  ConfigOverview,
  HookRow,
  HookRun,
  Level,
  LevelInfo,
  Masked,
  OtherAgents,
  OtherText,
  PluginItems,
  Reach,
  SessionSample,
  SettingRow,
  SettingsView,
} from "../config/types";
import { type DemoItem, FAKE_KEY, FAKE_TOKEN, type OffHook } from "./configData";
import type { DemoDeleted } from "./configExtras";

/** The configuration commands' answers: the files, the hooks turned off and a test-run's result. */
export type ConfigFake = {
  items: DemoItem[];
  off: OffHook[];
  run: HookRun;
  /** What every preview says it reaches; counted from the open sessions without it. */
  reach?: Reach;
  /** The item an editor's check is about: the demo opens one config file in the editor. */
  check?: string;
  plugins: PluginItems;
  others: OtherAgents;
  otherTexts: Record<string, OtherText>;
  deleted?: DemoDeleted[];
  /** The test-run sample each open session gives, by session key. */
  sessionSamples?: Record<string, SessionSample>;
};

export const NOT_HERE = "The demo does not change this file";

type Json = Record<string, unknown>;

const ORDER: Level[] = ["managed", "commandLine", "local", "project", "user"];
const SECRET = /(TOKEN|SECRET|PASSWORD|_KEY)$/;
// The core's mask, kept here so the demo pulls no configuration module into its first chunk.
const MASK = "\u2022\u2022\u2022";

export const isConfigCommand = (cmd: string) => cmd.startsWith("config_");

const isObject = (v: unknown): v is Json =>
  typeof v === "object" && v !== null && !Array.isArray(v);
export const parse = (text: string): Json => {
  const v: unknown = text.trim() === "" ? {} : JSON.parse(text);
  return isObject(v) ? v : {};
};
export const masked = (text: string) =>
  text.replaceAll(FAKE_TOKEN, MASK).replaceAll(FAKE_KEY, MASK);

function leaves(value: Json, prefix: string[] = []): [string[], unknown][] {
  return Object.entries(value).flatMap(([k, v]): [string[], unknown][] =>
    isObject(v) && Object.keys(v).length > 0 ? leaves(v, [...prefix, k]) : [[[...prefix, k], v]],
  );
}

const shown = (path: string[], v: unknown): Masked =>
  SECRET.test(path.at(-1) ?? "") ? { kind: "hidden" } : { kind: "plain", value: v };

export const settingsOf = (items: DemoItem[], folder: string | null) =>
  items.filter((i) => i.kind === "settings" && (i.folder === null || i.folder === folder));

function views(items: DemoItem[], folder: string | null, version: number): SettingsView[] {
  const rank = (i: DemoItem) => ORDER.indexOf(i.level);
  const files = settingsOf(items, folder).sort((a, b) => rank(a) - rank(b));
  return files.map((i) => {
    const rows = leaves(parse(i.text)).map(
      ([path, v]): SettingRow => ({
        path: path.join("."),
        level: i.level,
        value: shown(path, v),
        overridden: false,
      }),
    );
    return {
      level: i.level,
      itemId: i.id,
      baseHash: `demo-hash-${i.id}-${version}`,
      rows,
      problem: null,
      secret: rows.some((r) => r.value.kind === "hidden"),
    };
  });
}

const isList = (r: SettingRow) => r.value.kind === "plain" && Array.isArray(r.value.value);

// The highest level that sets a key wins it; lists are joined, so they have no winner.
function settle(settings: SettingsView[]): SettingRow[] {
  const rank = (l: Level) => ORDER.indexOf(l);
  const rows = settings.flatMap((s) => s.rows).sort((a, b) => rank(a.level) - rank(b.level));
  const won = new Map<string, SettingRow>();
  for (const r of rows) if (!isList(r) && !won.has(r.path)) won.set(r.path, r);
  for (const r of rows) r.overridden = !isList(r) && won.get(r.path) !== r;
  return [...won.values()];
}

type Group = { matcher?: string; hooks?: { type?: string; command?: string; timeout?: number }[] };
export const groupsOf = (settings: Json): Record<string, Group[]> =>
  isObject(settings.hooks) ? (settings.hooks as Record<string, Group[]>) : {};

function hooks(items: DemoItem[], folder: string | null, off: OffHook[]): HookRow[] {
  const rows: HookRow[] = [];
  for (const item of settingsOf(items, folder)) {
    const managed = item.level === "managed";
    for (const [event, groups] of Object.entries(groupsOf(parse(item.text)))) {
      for (const [n, g] of groups.entries()) {
        for (const [k, h] of (g.hooks ?? []).entries()) {
          rows.push({
            id: `${item.id}/${event}-${n}-${k}`,
            level: item.level,
            event,
            matcher: g.matcher ?? null,
            type: h.type ?? "command",
            command: h.command ?? "",
            commandHidden: false,
            timeout: h.timeout ?? null,
            on: true,
            editable: !managed,
            runnable: !managed,
          });
        }
      }
    }
    off.forEach((o, n) => {
      if (o.itemId !== item.id) return;
      rows.push({
        id: `${item.id}/off-${n}`,
        level: item.level,
        event: o.event,
        matcher: o.matcher,
        type: "command",
        command: o.command,
        commandHidden: false,
        timeout: o.timeout,
        on: false,
        editable: true,
        runnable: false,
      });
    });
  }
  return rows;
}

const rootOf = (level: Level, folder: string | null, items: DemoItem[]): string | null => {
  if (level === "commandLine") return null;
  if (level === "project") return folder;
  if (level === "local") return folder && `${folder}/.agent`;
  const any = items.find((i) => i.level === level && i.kind === "settings");
  return any ? any.path.slice(0, any.path.lastIndexOf("/")) : null;
};

/** The overview the view reads for `folder`, as the core builds it from the files. */
export function overviewOf(
  fake: ConfigFake,
  folder: string | null,
  version: number,
): ConfigOverview {
  const known = ORDER.filter((l) => folder !== null || (l !== "local" && l !== "project"));
  const levels = known.map(
    (level): LevelInfo => ({
      level,
      root: rootOf(level, folder, fake.items),
      readOnly: level === "managed" ? "Managed settings are read-only" : null,
      items: fake.items
        .filter((i) => i.level === level && (i.folder === null || i.folder === folder))
        .map(({ folder: _f, text: _t, ...i }) => ({
          description: null,
          problem: null,
          readOnly: null,
          shadowedBy: null,
          ...i,
          ...(folder === null && i.shadowedBy ? { shadowedBy: null } : {}),
        })),
      truncated: 0,
      unreadable: 0,
    }),
  );
  const settings = views(fake.items, folder, version);
  const effective = settle(settings);
  return {
    folder,
    levels,
    settings,
    effective,
    hooks: hooks(fake.items, folder, fake.off),
    allHooksOff: settings
      .filter((s) =>
        s.rows.some(
          (r) => r.path === "disableAllHooks" && r.value.kind === "plain" && r.value.value === true,
        ),
      )
      .map((s) => s.level),
    provenance: null,
    status: null,
    commandLine: null,
  };
}

type Edit = {
  op: string;
  path: string[];
  value?: unknown;
  index?: number;
  from?: number;
  to?: number;
};

// Applies one form edit to a settings file's value, as the core's write rule does.
function apply(root: Json, e: Edit) {
  const keys = [...e.path];
  const last = keys.pop();
  if (last === undefined) return;
  let at: Json | unknown[] = root;
  for (const k of keys) {
    const holder = at as Json;
    if (!isObject(holder[k]) && !Array.isArray(holder[k])) holder[k] = {};
    at = holder[k] as Json;
  }
  const holder = at as Json;
  const list = () => {
    if (!Array.isArray(holder[last])) holder[last] = [];
    return holder[last] as unknown[];
  };
  switch (e.op) {
    case "set":
    case "replaceHidden":
      holder[last] = e.value;
      break;
    case "remove":
      if (Array.isArray(at)) at.splice(Number(last), 1);
      else delete holder[last];
      break;
    case "insert":
      list().splice(e.index ?? list().length, 0, e.value);
      break;
    case "removeAt":
      list().splice(e.index ?? 0, 1);
      break;
    case "move": {
      const [moved] = list().splice(e.from ?? 0, 1);
      list().splice(e.to ?? 0, 0, moved);
      break;
    }
  }
}

export const textOf = (value: Json) => `${JSON.stringify(value, null, 2)}\n`;

export function edited(text: string, edits: Edit[]): string {
  const value = parse(text);
  for (const e of edits) apply(value, e);
  return textOf(value);
}

const CATEGORY: Record<string, string> = {
  permissions: "permissions",
  env: "environment",
  model: "model",
  statusLine: "status line",
  outputStyle: "output style",
  hooks: "hooks",
  disableAllHooks: "hooks",
};

export const categoriesOf = (edits: Edit[]) => [
  ...new Set(edits.map((e) => CATEGORY[e.path[0] ?? ""] ?? "other settings")),
];

/** The open sessions a write to `item` reaches: every one for the user, else those in its folder. */
export function reachOf(item: DemoItem, live: LiveSession[], categories: string[]): Reach {
  const open = live.filter((s) => s.state !== "closed" && !s.agentId);
  const sessions = item.folder === null ? open : open.filter((s) => s.cwd === item.folder);
  const restart = categories.some((c) => c !== "instructions") ? sessions.length : 0;
  return { sessions: sessions.length, restart, categories };
}
