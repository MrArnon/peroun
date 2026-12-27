import { afterEach, expect, test, vi } from "vitest";

const tauri = vi.hoisted(() => ({
  invoke: vi.fn(),
  listen: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: tauri.listen }));

import * as agentsApi from "../../src/agents/agentsApi";
import * as api from "../../src/api";

afterEach(() => vi.clearAllMocks());

async function expectInvoke(run: () => Promise<unknown>, ...call: unknown[]) {
  tauri.invoke.mockReset().mockResolvedValue(null);
  await run();
  expect(tauri.invoke.mock.calls).toStrictEqual([call]);
}

const INITIAL = [
  "agentSetAgentMode",
  "agentsList",
  "agentsRefreshHistory",
  "agentSetConfig",
  "agentAuthenticate",
];

const LAZY = [
  "agentsPickProgram",
  "agentsClearProgram",
  "agentsAddCustom",
  "agentsUpdateCustom",
  "agentsRemoveCustom",
  "agentsForget",
  "agentsDescribe",
];

test("agent_wrappers_invoke_their_commands", async () => {
  const a = agentsApi;
  await expectInvoke(() => a.agentsPickProgram("fake-agent"), "agents_pick_program", {
    id: "fake-agent",
  });
  await expectInvoke(() => a.agentsClearProgram("fake-agent"), "agents_clear_program", {
    id: "fake-agent",
  });
  await expectInvoke(
    () => a.agentsAddCustom("Fake custom", ["--fake-acp", "--fake-flag"]),
    "agents_add_custom",
    { name: "Fake custom", args: ["--fake-acp", "--fake-flag"] },
  );
  await expectInvoke(
    () => a.agentsUpdateCustom("custom-1", "Fake renamed", []),
    "agents_update_custom",
    { id: "custom-1", name: "Fake renamed", args: [] },
  );
  await expectInvoke(() => a.agentsRemoveCustom("custom-1"), "agents_remove_custom", {
    id: "custom-1",
  });
  await expectInvoke(() => a.agentsForget("fake-agent"), "agents_forget", { id: "fake-agent" });
  await expectInvoke(() => a.agentsDescribe("fake-agent"), "agents_describe", {
    id: "fake-agent",
  });

  await expectInvoke(() => api.agentSetAgentMode("s-fake-1", "fake-plan"), "agent_set_agent_mode", {
    key: "s-fake-1",
    modeId: "fake-plan",
  });
  await expectInvoke(() => api.agentsList(), "agents_list");
  await expectInvoke(() => api.agentsRefreshHistory("fake-agent"), "agents_refresh_history", {
    id: "fake-agent",
  });
  await expectInvoke(
    () => api.agentSetConfig("s-fake-1", "fake-model", "fake-small"),
    "agent_set_config",
    { key: "s-fake-1", configId: "fake-model", value: "fake-small" },
  );
  await expectInvoke(
    () => api.agentSetConfig("s-fake-1", "fake-brief", false),
    "agent_set_config",
    {
      key: "s-fake-1",
      configId: "fake-brief",
      value: false,
    },
  );
  await expectInvoke(() => api.agentAuthenticate("s-fake-1", "fake-login"), "agent_authenticate", {
    key: "s-fake-1",
    methodId: "fake-login",
  });
  await expectInvoke(() => api.agentAuthenticate("s-fake-1", ""), "agent_authenticate", {
    key: "s-fake-1",
    methodId: "",
  });
});

test("initial_api_holds_five_agent_wrappers", () => {
  const initial = api as unknown as Record<string, unknown>;
  const lazy = agentsApi as unknown as Record<string, unknown>;
  for (const name of INITIAL) {
    expect(typeof initial[name], name).toBe("function");
  }
  for (const name of LAZY) {
    expect(typeof lazy[name], name).toBe("function");
    expect(Object.keys(initial), `${name} belongs in agents/agentsApi.ts`).not.toContain(name);
  }
  for (const name of ["agentSetConfig", "agentAuthenticate"]) {
    expect(Object.keys(lazy), `${name} belongs in api.ts`).not.toContain(name);
  }
});
