import { expect, test, vi } from "vitest";
import type { AgentBackend, AgentSession } from "../src/backend.js";
import { mcpMethods, toLiveRows } from "../src/claude/mcp.js";
import { cleanLine } from "../src/clean.js";
import type { McpLive } from "../src/protocol.js";
import { createServer } from "../src/server.js";

type Msg = { id?: number; result?: unknown; error?: { code: number; message: string } };

const row = (i: number): McpLive => ({
  name: `s${i}`,
  status: "connected",
  source: null,
  scope: null,
  error: null,
  toolCount: 0,
  serverVersion: null,
});

const open = async (extra: Partial<AgentSession>) => {
  const session: AgentSession = {
    prompt: async () => {},
    interrupt: async () => {},
    setMode: async () => {},
    respond: () => {},
    close: async () => {},
    ...extra,
  };
  const backend: AgentBackend = { start: async () => session };
  const lines: string[] = [];
  const server = createServer(backend, (l) => lines.push(l));
  let next = 1;
  const call = async (method: string, params: Record<string, unknown>): Promise<Msg> => {
    const id = next++;
    await server.handle(JSON.stringify({ jsonrpc: "2.0", id, method, params }));
    return vi.waitFor(() => {
      const found = lines.map((l) => JSON.parse(l) as Msg).find((m) => m.id === id);
      if (!found) throw new Error(`no reply for ${id}`);
      return found;
    });
  };
  await call("session/start", { sessionKey: "k", cwd: "/tmp/w", claudePath: "/opt/a" });
  return { call, lines };
};

test("status_failure_is_plain_and_rows_are_capped", async () => {
  const failing = await open({
    mcpStatus: async () => {
      throw new Error("refused fake-token-9999");
    },
  });
  const failed = await failing.call("session/mcpStatus", { sessionKey: "k" });
  expect(failed.error?.message).toBe("Could not read the server status");
  expect(failing.lines.join("\n")).not.toContain("fake-token");

  const many = await open({ mcpStatus: async () => Array.from({ length: 250 }, (_, i) => row(i)) });
  const reply = await many.call("session/mcpStatus", { sessionKey: "k" });
  expect((reply.result as { servers: McpLive[] }).servers).toHaveLength(200);
  expect(toLiveRows(Array.from({ length: 250 }, (_, i) => ({ name: `n${i}` })))).toHaveLength(200);
  expect(toLiveRows("rows")).toEqual([]);
});

test("toggle_and_reload_params_checked", async () => {
  const toggles: unknown[] = [];
  const { call } = await open({
    mcpToggle: async (name, enabled) => {
      toggles.push([name, enabled]);
    },
    reloadPlugins: async () => ({ held: false, errorCount: 0, mcpAdded: [], mcpRemoved: [] }),
  });
  for (const enabled of [undefined, "false", 0]) {
    const reply = await call("session/mcpToggle", { sessionKey: "k", name: "a", enabled });
    expect(reply.error?.code).toBe(-32602);
  }
  expect(toggles).toEqual([]);
  const bad = await call("session/reloadPlugins", { sessionKey: "k", force: "yes" });
  expect(bad.error?.code).toBe(-32602);
  const unknown = await call("session/mcpStatus", { sessionKey: "other" });
  expect(unknown.error?.code).toBe(-32602);
});

test("closed_session_refuses_sdk_calls", async () => {
  const calls: string[] = [];
  const q = {
    mcpServerStatus: async () => {
      calls.push("status");
      return [];
    },
    reconnectMcpServer: async () => {
      calls.push("reconnect");
    },
    toggleMcpServer: async () => {
      calls.push("toggle");
    },
    reloadPlugins: async () => {
      calls.push("reload");
      return {};
    },
  };
  const closed = mcpMethods(q, () => {
    throw new Error("session is closed");
  });
  await expect(closed.mcpStatus?.()).rejects.toThrow("session is closed");
  await expect(closed.mcpReconnect?.("a")).rejects.toThrow("session is closed");
  await expect(closed.mcpToggle?.("a", true)).rejects.toThrow("session is closed");
  await expect(closed.reloadPlugins?.(true)).rejects.toThrow("session is closed");
  expect(calls).toEqual([]);
  expect(Object.keys(mcpMethods({}, () => {}))).toEqual([]);
});

test("clean_line_strips_every_escape_form", () => {
  expect(cleanLine("a\u001b]0;title\u0007b", 100)).toBe("ab");
  expect(cleanLine("a\u001b]8;;x\u001b\\b", 100)).toBe("ab");
  expect(cleanLine("a\u001b(Bb\u001b7c", 100)).toBe("abc");
  expect(cleanLine("a\u001b]unterminated", 100)).toBe("a");
  expect(cleanLine("a\u001b[", 100)).toBe("a");
  expect(cleanLine("x\u061cy\u2061z", 100)).toBe("xyz");
  expect(cleanLine("", 10)).toBe("");
});
