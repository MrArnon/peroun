import { afterEach, expect, test, vi } from "vitest";

const tauri = vi.hoisted(() => ({
  invoke: vi.fn(),
  listen: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: tauri.listen }));

import * as api from "../../src/api";
import * as configApi from "../../src/config/configApi";
import type {
  ConfigItem,
  ConfigSaved,
  DeletedFile,
  HookRow,
  HookRun,
  ItemKind,
  OtherAgent,
  OtherAgents,
  OtherFile,
  OtherLevel,
  OtherText,
  PluginItems,
  SampleSession,
  SessionSample,
} from "../../src/config/types";

afterEach(() => vi.clearAllMocks());

const kinds: ItemKind[] = ["skillFile", "keybindings", "skill", "settings"];
const plan8Item: ConfigItem = {
  id: "cfg-1",
  level: "user",
  kind: "skill",
  name: "fake-skill",
  path: "/fake/dot-claude/skills/fake-skill/SKILL.md",
  description: null,
  problem: null,
  readOnly: null,
  shadowedBy: null,
};
const pluginItem: ConfigItem = {
  ...plan8Item,
  id: "plg-1",
  kind: "skillFile",
  plugin: "fake-plugin@fake-market",
  parent: "plg-2",
  importSpec: null,
};
const pluginHook: HookRow = {
  id: "plg-1/fake-key",
  level: "user",
  event: "Stop",
  matcher: null,
  type: "command",
  command: "echo fake",
  commandHidden: false,
  timeout: null,
  on: true,
  editable: false,
  runnable: false,
  plugin: "fake-plugin@fake-market",
};
const items: PluginItems = { items: [pluginItem], hooks: [pluginHook], status: null };
const deleted: DeletedFile = {
  id: "del-fake-1",
  level: "project",
  kind: "agent",
  label: "Fake agent",
  path: "/fake/work/.claude/agents/fake.md",
  backups: [{ id: "b-fake-1", ms: 1000, bytes: 12 }],
};
const sessions: SampleSession[] = [{ key: "k-fake-1", label: "Fake session" }];
const sample: SessionSample = { sample: "{}", note: null };
const level: OtherLevel = "system";
const file: OtherFile = {
  id: "oth-1",
  level,
  label: "config.toml",
  path: "/fake/home/.fake-agent/config.toml",
  exists: true,
  bytes: 12,
  problem: null,
};
const agent: OtherAgent = { id: "codex-acp", installed: false, files: [file], note: null };
const agents: OtherAgents = { agents: [agent] };
const text: OtherText = { text: "\u2022\u2022\u2022", masked: 1, cut: false };
const run: HookRun = {
  code: 0,
  timedOut: false,
  ms: 12,
  stdout: "",
  stderr: "",
  stdoutCut: 0,
  stderrCut: 0,
  outcome: "continues",
  decision: null,
  stillOpen: false,
  shell: "/bin/sh",
};
const saved: ConfigSaved[] = [
  { kind: "saved", itemId: "cfg-1" },
  { kind: "saved", itemId: "cfg-1", warning: null },
  { kind: "saved", itemId: "cfg-1", warning: "Fake warning" },
];
const SHAPES = [kinds, items, deleted, sessions, sample, agents, text, run, saved];

async function expectInvoke(run: () => Promise<unknown>, command: string, args?: object) {
  tauri.invoke.mockReset().mockResolvedValue(null);
  await run();
  expect(tauri.invoke).toHaveBeenCalledTimes(1);
  const [name, sent] = tauri.invoke.mock.calls[0] as [string, unknown];
  expect(name).toBe(command);
  if (args === undefined) {
    expect(sent === undefined || JSON.stringify(sent) === "{}", `${command} sends nothing`).toBe(
      true,
    );
  } else {
    expect(sent, command).toStrictEqual(args);
  }
}

test("new_config_wrappers_invoke_their_commands", async () => {
  const c = configApi;
  await expectInvoke(() => c.configPluginItems(null), "config_plugin_items", { folder: null });
  await expectInvoke(() => c.configPluginItems("/fake/work"), "config_plugin_items", {
    folder: "/fake/work",
  });
  await expectInvoke(() => c.configDeleted(), "config_deleted");
  await expectInvoke(
    () => c.configRestoreDeleted("del-fake-1", "b-fake-1"),
    "config_restore_deleted",
    { deletedId: "del-fake-1", backupId: "b-fake-1" },
  );
  await expectInvoke(() => c.configSampleSessions("cfg-1/fake-key"), "config_sample_sessions", {
    hookId: "cfg-1/fake-key",
  });
  await expectInvoke(
    () => c.configSessionSample("cfg-1/fake-key", "k-fake-1"),
    "config_hook_session_sample",
    { hookId: "cfg-1/fake-key", sessionKey: "k-fake-1" },
  );
  await expectInvoke(
    () => c.configMoveKey("cfg-2", "ANTHROPIC_API_KEY", "Fake moved key"),
    "config_move_key",
    { itemId: "cfg-2", name: "ANTHROPIC_API_KEY", profileName: "Fake moved key" },
  );
  await expectInvoke(() => c.configOtherAgents(null), "config_other_agents", { folder: null });
  await expectInvoke(() => c.configOtherAgents("/fake/work"), "config_other_agents", {
    folder: "/fake/work",
  });
  await expectInvoke(() => c.configOtherText("oth-1"), "config_other_text", { itemId: "oth-1" });

  tauri.invoke.mockReset().mockResolvedValue(agents);
  await expect(c.configOtherAgents(null)).resolves.toEqual(agents);
  tauri.invoke.mockReset().mockResolvedValue(items);
  await expect(c.configPluginItems(null)).resolves.toEqual(items);
  expect(SHAPES).toHaveLength(9);
  tauri.invoke.mockReset().mockRejectedValue("Not available yet");
  await expect(c.configMoveKey("cfg-2", "ANTHROPIC_API_KEY", "Fake")).rejects.toBe(
    "Not available yet",
  );
});

const NEW_WRAPPERS = [
  "configPluginItems",
  "configDeleted",
  "configRestoreDeleted",
  "configSampleSessions",
  "configSessionSample",
  "configMoveKey",
  "configOtherAgents",
  "configOtherText",
];

test("initial_code_calls_no_new_config_wrapper", () => {
  const initial = api as unknown as Record<string, unknown>;
  const lazy = configApi as unknown as Record<string, unknown>;
  for (const name of NEW_WRAPPERS) {
    expect(typeof lazy[name], `config/configApi.ts exports ${name}`).toBe("function");
    expect(name in initial, `api.ts exports no ${name}`).toBe(false);
  }
  const leaked = Object.keys(initial).filter(
    (name) => /^config[A-Z]/.test(name) && typeof initial[name] === "function",
  );
  expect(leaked, "api.ts exports no config wrapper").toEqual([]);
});
