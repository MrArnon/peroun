import { afterEach, expect, test, vi } from "vitest";

const tauri = vi.hoisted(() => ({
  invoke: vi.fn(),
  listen: vi.fn(),
  unlisten: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: tauri.listen }));

import {
  extInstallInTerminal,
  extMcpRemove,
  extPluginAction,
  extPlugins,
  onExtJob,
} from "../../../src/extensions/api";

afterEach(() => vi.clearAllMocks());

test("commands keep the host's argument names", async () => {
  tauri.invoke.mockResolvedValue("job-1");
  await extPlugins(null, true);
  await extPluginAction({ action: "install", id: "tracker@market", scope: "user" });
  await extInstallInTerminal("tracker@market", "project", "/work/alpha", 100, 30);
  await extMcpRemove("docs", "local", "/work/alpha", true);
  expect(tauri.invoke.mock.calls).toEqual([
    ["ext_plugins", { folder: null, available: true }],
    ["ext_plugin_action", { req: { action: "install", id: "tracker@market", scope: "user" } }],
    [
      "ext_install_in_terminal",
      { id: "tracker@market", scope: "project", folder: "/work/alpha", cols: 100, rows: 30 },
    ],
    ["ext_mcp_remove", { name: "docs", scope: "local", folder: "/work/alpha", inKeychain: true }],
  ]);
});

test("a job subscription passes payloads and can stop before listening starts", async () => {
  let deliver: ((e: { payload: unknown }) => void) | null = null;
  let ready: (fn: () => void) => void = () => {};
  tauri.listen.mockImplementation((_name: string, cb: (e: { payload: unknown }) => void) => {
    deliver = cb;
    return new Promise((resolve) => {
      ready = resolve;
    });
  });
  const seen: unknown[] = [];
  const stop = onExtJob((e) => seen.push(e));
  expect(tauri.listen).toHaveBeenCalledWith("ext-job", expect.any(Function));
  (deliver as unknown as (e: { payload: unknown }) => void)({ payload: { jobId: "j" } });
  expect(seen).toEqual([{ jobId: "j" }]);
  stop();
  (deliver as unknown as (e: { payload: unknown }) => void)({ payload: { jobId: "k" } });
  expect(seen).toHaveLength(1);
  ready(tauri.unlisten);
  await Promise.resolve();
  await Promise.resolve();
  expect(tauri.unlisten).toHaveBeenCalledTimes(1);
});
