import { afterEach, expect, test, vi } from "vitest";
import { createClaudeBackend } from "../src/claude/backend.js";
import { toReloaded } from "../src/claude/mcp.js";
import { createServer } from "../src/server.js";

type Dict = Record<string, unknown>;
type Msg = { id?: number; result?: unknown; error?: { code: number; message: string } };

const ends: (() => void)[] = [];

const makeQuery = (reloadPlugins: (options: Dict) => Promise<unknown>) => {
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
      reloadPlugins,
    };
  };
};

const open = async (reloadPlugins: (options: Dict) => Promise<unknown>) => {
  const lines: string[] = [];
  const server = createServer(createClaudeBackend(makeQuery(reloadPlugins) as never), (l) =>
    lines.push(l),
  );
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

const answer = {
  held: true,
  error_count: 0,
  cache_impact: {
    mcp_servers_added: ["plugin:a:b"],
    mcp_servers_removed: [],
    lsp_tool_change: null,
  },
};

afterEach(() => {
  for (const end of ends.splice(0)) end();
});

test("reload_holds_on_cache_impact", async () => {
  const seen: Dict[] = [];
  const { call } = await open(async (options) => {
    seen.push(options);
    return answer;
  });
  const reply = await call("session/reloadPlugins", { sessionKey: "k1" });
  expect(reply.error).toBeUndefined();
  expect(reply.result).toEqual({
    held: true,
    errorCount: 0,
    mcpAdded: ["plugin:a:b"],
    mcpRemoved: [],
  });
  const again = await call("session/reloadPlugins", { sessionKey: "k1", force: false });
  expect(again.result).toEqual(reply.result);
  expect(seen).toEqual([
    { holdOnCacheImpact: true, refuseIfBusy: true },
    { holdOnCacheImpact: true, refuseIfBusy: true },
  ]);
  expect(toReloaded(answer)).toEqual({
    held: true,
    errorCount: 0,
    mcpAdded: ["plugin:a:b"],
    mcpRemoved: [],
  });
});

test("reloaded_answer_is_bounded", () => {
  const empty = { held: false, errorCount: 0, mcpAdded: [], mcpRemoved: [] };
  for (const bad of [null, undefined, "held", 5, [], {}]) {
    expect(toReloaded(bad)).toEqual(empty);
  }
  expect(
    toReloaded({ held: "true", error_count: -1, cache_impact: { mcp_servers_added: "x" } }),
  ).toEqual(empty);
  expect(toReloaded({ held: 1, error_count: 2.5, cache_impact: null })).toEqual(empty);
  expect(toReloaded({ error_count: "3" })).toEqual(empty);
  expect(toReloaded({ error_count: 3 }).errorCount).toBe(3);

  const many = Array.from({ length: 150 }, (_, i) => `plugin:p:s${i}`);
  const got = toReloaded({
    held: true,
    error_count: 1,
    cache_impact: {
      mcp_servers_added: many,
      mcp_servers_removed: ["\u001b[31mplugin:\u202eold\u001b[0m", "x".repeat(300)],
    },
  });
  expect(got.held).toBe(true);
  expect(got.errorCount).toBe(1);
  expect(got.mcpAdded).toEqual(many.slice(0, 100));
  expect(got.mcpRemoved[0]).toBe("plugin:old");
  expect(got.mcpRemoved).toHaveLength(2);
  expect(Buffer.byteLength(got.mcpRemoved[1] ?? "", "utf8")).toBeLessThanOrEqual(203);
});

test("reload_force_skips_hold", async () => {
  const seen: Dict[] = [];
  const { call } = await open(async (options) => {
    seen.push(options);
    return { held: false, error_count: 2, cache_impact: null };
  });
  const reply = await call("session/reloadPlugins", { sessionKey: "k1", force: true });
  expect(reply.error).toBeUndefined();
  expect(reply.result).toEqual({ held: false, errorCount: 2, mcpAdded: [], mcpRemoved: [] });
  expect(seen).toHaveLength(1);
  expect(seen[0]).toEqual({ refuseIfBusy: true });
  expect(Object.keys(seen[0] ?? {})).toEqual(["refuseIfBusy"]);
});

test("reload_busy_reports_busy", async () => {
  const thrown = [
    new Error("session busy"),
    new Error("Session is BUSY now"),
    new Error("x"),
    new Error("refused fake-token-1234"),
  ];
  let i = 0;
  const { call, lines } = await open(async () => {
    const e = thrown[i++];
    throw e;
  });
  const messages: (string | undefined)[] = [];
  for (const _ of thrown) {
    const reply = await call("session/reloadPlugins", { sessionKey: "k1" });
    expect(reply.result).toBeUndefined();
    messages.push(reply.error?.message);
  }
  expect(messages).toEqual([
    "The session is busy; try again when it is idle.",
    "The session is busy; try again when it is idle.",
    "Could not reload plugins",
    "Could not reload plugins",
  ]);
  expect(lines.join("\n")).not.toContain("fake-token");
});
