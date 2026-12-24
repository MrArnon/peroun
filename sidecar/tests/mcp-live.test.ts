import { afterEach, expect, test, vi } from "vitest";
import { createClaudeBackend } from "../src/claude/backend.js";
import { toLive } from "../src/claude/mcp.js";
import { cleanLine } from "../src/clean.js";
import { createMockBackend } from "../src/mock-backend.js";
import { MCP_LIVE_STATUSES, type McpLive } from "../src/protocol.js";
import { createServer } from "../src/server.js";

type Dict = Record<string, unknown>;
type Msg = { id?: number; result?: unknown; error?: { code: number; message: string } };
type SdkMethods = Partial<{
  mcpServerStatus: () => Promise<unknown[]>;
  reconnectMcpServer: (name: string) => Promise<void>;
  toggleMcpServer: (name: string, enabled: boolean) => Promise<void>;
  reloadPlugins: (options: Dict) => Promise<unknown>;
}>;

const ends: (() => void)[] = [];

const makeQuery = (methods: SdkMethods) => {
  let waiter: ((r: IteratorResult<unknown>) => void) | undefined;
  let done = false;
  ends.push(() => {
    done = true;
    const w = waiter;
    waiter = undefined;
    w?.({ value: undefined, done: true });
  });
  return ({ prompt }: { prompt: AsyncIterable<unknown>; options: Dict }) => {
    void (async () => {
      for await (const _ of prompt) {
        // drain
      }
    })().catch(() => {});
    return {
      [Symbol.asyncIterator]() {
        return {
          next: () =>
            new Promise<IteratorResult<unknown>>((resolve) => {
              if (done) resolve({ value: undefined, done: true });
              else waiter = resolve;
            }),
          return: async () => ({ value: undefined, done: true as const }),
        };
      },
      interrupt: async () => {},
      setPermissionMode: async () => {},
      close: () => {},
      ...methods,
    };
  };
};

const open = async (
  methods: SdkMethods,
  backend = createClaudeBackend(makeQuery(methods) as never),
) => {
  const lines: string[] = [];
  const server = createServer(backend, (l) => lines.push(l));
  let next = 1;
  const call = async (method: string, params: Dict): Promise<Msg> => {
    const id = next++;
    await server.handle(JSON.stringify({ jsonrpc: "2.0", id, method, params }));
    return vi.waitFor(() => {
      const found = lines.map((l) => JSON.parse(l) as Msg).find((m) => m.id === id);
      if (!found) throw new Error(`no reply for ${id}`);
      return found;
    });
  };
  const started = await call("session/start", {
    sessionKey: "k1",
    cwd: "/tmp/work",
    claudePath: "/opt/agent/bin/agent",
  });
  expect(started.error).toBeUndefined();
  return { call, lines };
};

const status = async (rows: unknown[]) => {
  const { call, lines } = await open({ mcpServerStatus: async () => rows });
  const reply = await call("session/mcpStatus", { sessionKey: "k1" });
  expect(reply.error).toBeUndefined();
  return { servers: (reply.result as { servers: McpLive[] }).servers, reply, lines };
};

const live = (over: Partial<McpLive>): McpLive => ({
  name: "x",
  status: "unknown",
  source: null,
  scope: null,
  error: null,
  toolCount: 0,
  serverVersion: null,
  ...over,
});

const forbidden = (s: string): string[] =>
  [...s]
    .map((c) => c.codePointAt(0) ?? 0)
    .filter(
      (p) =>
        p < 0x20 ||
        (p >= 0x7f && p <= 0x9f) ||
        (p >= 0x200b && p <= 0x200f) ||
        (p >= 0x202a && p <= 0x202e) ||
        (p >= 0x2066 && p <= 0x2069) ||
        p === 0xfeff,
    )
    .map((p) => p.toString(16));

const bytes = (s: string) => Buffer.byteLength(s, "utf8");

afterEach(() => {
  for (const end of ends.splice(0)) end();
  vi.restoreAllMocks();
});

test("status_rows_mapped", async () => {
  const rows = [
    {
      name: "alpha",
      status: "connected",
      error: undefined,
      transport: "stdio",
      scope: "user",
      source: "user",
      config: { type: "stdio", command: "node" },
      tools: [{ name: "one" }, { name: "two" }, { name: "three" }],
      serverInfo: { name: "alpha-server", version: "1.2.0" },
    },
    {
      name: "plugin:demo:echo",
      status: "failed",
      error: "Connection closed",
      transport: "stdio",
      scope: "dynamic",
      source: "plugin:demo",
      config: { type: "stdio", command: "/usr/bin/true" },
    },
  ];
  const expected: McpLive[] = [
    {
      name: "alpha",
      status: "connected",
      source: "user",
      scope: "user",
      error: null,
      toolCount: 3,
      serverVersion: "1.2.0",
    },
    {
      name: "plugin:demo:echo",
      status: "failed",
      source: "plugin:demo",
      scope: "dynamic",
      error: "Connection closed",
      toolCount: 0,
      serverVersion: null,
    },
  ];
  const { reply } = await status(rows);
  expect(reply.result).toEqual({ servers: expected });
  expect(toLive(rows[0])).toEqual(expected[0]);
  expect(toLive(rows[1])).toEqual(expected[1]);
});

test("config_never_forwarded", async () => {
  const logged: unknown[] = [];
  for (const level of ["log", "error", "warn", "info", "debug"] as const) {
    vi.spyOn(console, level).mockImplementation((...args: unknown[]) => {
      logged.push(args);
    });
  }
  vi.spyOn(process.stderr, "write").mockImplementation(((chunk: unknown) => {
    logged.push(String(chunk));
    return true;
  }) as never);
  const row = {
    name: "secretive",
    status: "connected",
    scope: "user",
    source: "user",
    config: {
      headers: { Authorization: "fake-token-1234" },
      env: { K: "fake-token-1234" },
      url: "https://h.invalid/?k=fake-token-1234",
    },
    tools: [{ name: "t", description: "fake-token-1234", inputSchema: { k: "fake-token-1234" } }],
    _meta: { token: "fake-token-1234" },
  };
  const { reply, lines, servers } = await status([row]);
  expect(servers).toEqual([
    live({ name: "secretive", status: "connected", source: "user", scope: "user", toolCount: 1 }),
  ]);
  const result = JSON.stringify(reply.result);
  for (const fragment of [
    "fake-token-1234",
    "fake-token",
    "1234",
    "config",
    "_meta",
    "h.invalid",
    "Authorization",
  ]) {
    expect(result).not.toContain(fragment);
  }
  expect(lines.join("\n")).not.toContain("fake-token");
  expect(JSON.stringify(toLive(row))).not.toContain("fake-token");
  expect(JSON.stringify(logged)).not.toContain("fake-token");
});

test("unknown_status_is_unknown", async () => {
  expect([...MCP_LIVE_STATUSES]).toEqual([
    "connected",
    "failed",
    "needs-auth",
    "pending",
    "disabled",
    "unknown",
  ]);
  const { servers } = await status([
    { name: "w", status: "weird" },
    { status: "connected" },
    { name: 7, status: "connected" },
    null,
    "plain",
    { name: "loud", status: "CONNECTED" },
    { name: "bare" },
    ...MCP_LIVE_STATUSES.map((s) => ({ name: `s-${s}`, status: s })),
  ]);
  expect(servers).toEqual([
    live({ name: "w" }),
    live({ name: "loud" }),
    live({ name: "bare" }),
    ...MCP_LIVE_STATUSES.map((s) => live({ name: `s-${s}`, status: s })),
  ]);
  for (const bad of [null, undefined, "x", 5, [], { status: "connected" }, { name: null }]) {
    expect(toLive(bad)).toBeNull();
  }
});

test("error_cleaned_and_bounded", async () => {
  const error = `\u001b[31mFailed\u001b[0m \u202espoof\u202c\u200b \u0007${"e".repeat(70_000)}`;
  const { servers } = await status([{ name: "n\u001b[1m\u202eame", status: "failed", error }]);
  const got = servers[0]?.error ?? "";
  expect(forbidden(got)).toEqual([]);
  expect(got).not.toContain("[31m");
  expect(got).not.toContain("[0m");
  expect(got.startsWith("Failed spoof e")).toBe(true);
  expect(got.endsWith("…")).toBe(true);
  expect(bytes(got)).toBeLessThanOrEqual(65_539);
  expect(bytes(got)).toBeGreaterThan(60_000);
  expect(servers[0]?.name).toBe("name");

  expect(toLive({ name: "a", status: "failed", error: "" })?.error).toBeNull();
  expect(toLive({ name: "a", status: "failed", error: 5 })?.error).toBeNull();

  expect(cleanLine("  a\u001b[1mb\u001b[0m \t\r\n  c  ", 100)).toBe("ab c");
  expect(cleanLine("x\u0080y\u2066z\ufeff\u0099", 100)).toBe("xyz");
  expect(cleanLine("short", 5)).toBe("short");
  const cut = cleanLine("😀".repeat(10), 10);
  expect(cut.endsWith("…")).toBe(true);
  expect(bytes(cut)).toBeLessThanOrEqual(13);
  expect(Buffer.from(cut, "utf8").toString("utf8")).toBe(cut);
});

test("reconnect_and_toggle_call_sdk", async () => {
  const calls: unknown[][] = [];
  const { call } = await open({
    reconnectMcpServer: async (name) => {
      calls.push(["reconnect", name]);
    },
    toggleMcpServer: async (name, enabled) => {
      calls.push(["toggle", name, enabled]);
    },
  });
  const reconnected = await call("session/mcpReconnect", { sessionKey: "k1", name: "a" });
  expect(reconnected.error).toBeUndefined();
  expect(reconnected).toHaveProperty("result");
  const toggled = await call("session/mcpToggle", { sessionKey: "k1", name: "a", enabled: false });
  expect(toggled.error).toBeUndefined();
  expect(calls).toEqual([
    ["reconnect", "a"],
    ["toggle", "a", false],
  ]);

  const bad = ["a\nb", "", "x".repeat(201), "a\u0000b", "a\u007fb", 7, null];
  for (const name of bad) {
    expect((await call("session/mcpReconnect", { sessionKey: "k1", name })).error?.code).toBe(
      -32602,
    );
    expect(
      (await call("session/mcpToggle", { sessionKey: "k1", name, enabled: true })).error?.code,
    ).toBe(-32602);
  }
  expect((await call("session/mcpReconnect", { sessionKey: "k1" })).error?.code).toBe(-32602);
  expect(calls).toHaveLength(2);

  await call("session/mcpToggle", { sessionKey: "k1", name: "x".repeat(200), enabled: true });
  expect(calls[2]).toEqual(["toggle", "x".repeat(200), true]);
});

test("sdk_failures_become_plain_errors", async () => {
  const { call, lines } = await open({
    reconnectMcpServer: async () => {
      throw new Error("refused https://u:p@h.invalid/?k=fake-token-1234");
    },
    toggleMcpServer: async () => {
      throw new Error("refused fake-token-1234");
    },
  });
  const reconnect = await call("session/mcpReconnect", { sessionKey: "k1", name: "a" });
  expect(reconnect.result).toBeUndefined();
  expect(reconnect.error?.message).toBe("Could not reconnect the server");
  const toggle = await call("session/mcpToggle", { sessionKey: "k1", name: "a", enabled: false });
  expect(toggle.result).toBeUndefined();
  expect(toggle.error?.message).toBe("Could not change the server");
  expect(lines.join("\n")).not.toContain("fake-token");
  expect(lines.join("\n")).not.toContain("u:p@");
});

test("missing_sdk_method_reports_error", async () => {
  const { call } = await open({});
  const cases: [string, Dict, string][] = [
    ["session/mcpStatus", { sessionKey: "k1" }, "this agent cannot report MCP status"],
    [
      "session/mcpReconnect",
      { sessionKey: "k1", name: "a" },
      "this agent cannot reconnect servers",
    ],
    [
      "session/mcpToggle",
      { sessionKey: "k1", name: "a", enabled: false },
      "this agent cannot turn servers off",
    ],
    ["session/reloadPlugins", { sessionKey: "k1" }, "this agent cannot reload plugins"],
  ];
  for (const [method, params, message] of cases) {
    const reply = await call(method, params);
    expect(reply.result).toBeUndefined();
    expect(reply.error?.code).toBe(-32601);
    expect(reply.error?.message).toBe(message);
  }
});

test("mock_backend_answers_all_four", async () => {
  const { call } = await open({}, createMockBackend());
  const statusReply = await call("session/mcpStatus", { sessionKey: "k1" });
  expect(statusReply.error).toBeUndefined();
  const servers = (statusReply.result as { servers: McpLive[] }).servers;
  expect(servers.length).toBeGreaterThan(0);
  for (const s of servers) {
    expect(Object.keys(s).sort()).toEqual(
      ["error", "name", "scope", "serverVersion", "source", "status", "toolCount"].sort(),
    );
    expect(MCP_LIVE_STATUSES).toContain(s.status);
    expect(Number.isInteger(s.toolCount)).toBe(true);
  }
  const name = servers[0]?.name ?? "";
  expect((await call("session/mcpReconnect", { sessionKey: "k1", name })).error).toBeUndefined();
  expect(
    (await call("session/mcpToggle", { sessionKey: "k1", name, enabled: false })).error,
  ).toBeUndefined();
  const reload = await call("session/reloadPlugins", { sessionKey: "k1" });
  expect(reload.error).toBeUndefined();
  const r = reload.result as Dict;
  expect(typeof r.held).toBe("boolean");
  expect(Number.isInteger(r.errorCount)).toBe(true);
  expect(Array.isArray(r.mcpAdded) && Array.isArray(r.mcpRemoved)).toBe(true);
  expect(JSON.stringify([servers, r])).not.toMatch(/claude|anthropic|openai|gpt|gemini/i);
});
