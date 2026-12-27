import { afterEach, expect, test, vi } from "vitest";

const tauri = vi.hoisted(() => ({
  invoke: vi.fn(),
  listen: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: tauri.listen }));

import * as api from "../../src/api";
import * as configApi from "../../src/config/configApi";
import type { ConfigTarget, HookInput, SettingsEdit } from "../../src/config/types";

afterEach(() => vi.clearAllMocks());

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

const target: ConfigTarget = { level: "project", folder: "/fake/work" };
const edits: SettingsEdit[] = [
  { op: "set", path: ["model"], value: "fake-model" },
  { op: "removeAt", path: ["permissions", "allow"], index: 0 },
];
const hook: HookInput = { event: "PreToolUse", matcher: "Bash", command: null, timeout: 5 };

test("config_wrappers_invoke_their_commands", async () => {
  const c = configApi;
  await expectInvoke(() => c.configOverview(null), "config_overview", { folder: null });
  await expectInvoke(() => c.configOverview("/fake/work"), "config_overview", {
    folder: "/fake/work",
  });
  await expectInvoke(() => c.configStamps("/fake/work"), "config_stamps", {
    folder: "/fake/work",
  });
  await expectInvoke(() => c.configPreview(target, edits, "fake-hash"), "config_preview", {
    target,
    edits,
    baseHash: "fake-hash",
  });
  await expectInvoke(() => c.configPreview(target, [], null), "config_preview", {
    target,
    edits: [],
    baseHash: null,
  });
  await expectInvoke(() => c.configSave("p-fake-1"), "config_save", { previewId: "p-fake-1" });
  await expectInvoke(() => c.configOpen("cfg-1"), "config_open", { itemId: "cfg-1" });
  await expectInvoke(() => c.configCheck("fake-view-1", "{}\n", "crlf"), "config_check", {
    id: "fake-view-1",
    text: "{}\n",
    lineEnds: "crlf",
  });
  await expectInvoke(
    () => c.configNew("project", "/fake/work", "agent", "fake-agent"),
    "config_new",
    { level: "project", folder: "/fake/work", kind: "agent", name: "fake-agent" },
  );
  await expectInvoke(() => c.configDelete("cfg-2"), "config_delete", { itemId: "cfg-2" });
  await expectInvoke(() => c.configBackups("cfg-2"), "config_backups", { itemId: "cfg-2" });
  await expectInvoke(() => c.configRestore("cfg-2", "b-fake-1"), "config_restore", {
    itemId: "cfg-2",
    backupId: "b-fake-1",
  });
  await expectInvoke(() => c.configForgetBackups("cfg-2"), "config_forget_backups", {
    itemId: "cfg-2",
  });
  await expectInvoke(() => c.configPickFolder(), "config_pick_folder");
  await expectInvoke(() => c.configHookEdit(target, hook, null), "config_hook_edit", {
    target,
    hook,
    hookId: null,
  });
  await expectInvoke(() => c.configHookEdit(target, hook, "cfg-1/fake-key"), "config_hook_edit", {
    target,
    hook,
    hookId: "cfg-1/fake-key",
  });
  await expectInvoke(() => c.configHookRemove("cfg-1/fake-key"), "config_hook_remove", {
    hookId: "cfg-1/fake-key",
  });
  await expectInvoke(() => c.configHookSetOn("cfg-1/off-fake-key", true), "config_hook_set_on", {
    hookId: "cfg-1/off-fake-key",
    on: true,
  });
  await expectInvoke(() => c.configHookSample("cfg-1/fake-key"), "config_hook_sample", {
    hookId: "cfg-1/fake-key",
  });
  await expectInvoke(() => c.configHookRun("cfg-1/fake-key", "{}"), "config_hook_run", {
    hookId: "cfg-1/fake-key",
    sample: "{}",
  });
});

const WRAPPERS = [
  "configOverview",
  "configStamps",
  "configPreview",
  "configSave",
  "configOpen",
  "configCheck",
  "configNew",
  "configDelete",
  "configBackups",
  "configRestore",
  "configForgetBackups",
  "configPickFolder",
  "configHookEdit",
  "configHookRemove",
  "configHookSetOn",
  "configHookSample",
  "configHookRun",
];

test("initial_code_calls_no_config_wrapper", () => {
  const initial = api as unknown as Record<string, unknown>;
  const lazy = configApi as unknown as Record<string, unknown>;
  for (const name of WRAPPERS) {
    expect(typeof lazy[name], `config/configApi.ts exports ${name}`).toBe("function");
  }
  const leaked = Object.keys(initial).filter(
    (name) => /^config[A-Z]/.test(name) && typeof initial[name] === "function",
  );
  expect(leaked, "api.ts exports no config wrapper").toEqual([]);
});
