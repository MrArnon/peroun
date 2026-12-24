import { afterEach, expect, test, vi } from "vitest";
import { createClaudeBackend } from "../src/claude/backend.js";
import { toLiveRows, toReloaded } from "../src/claude/mcp.js";
import { createServer } from "../src/server.js";

type Dict = Record<string, unknown>;
type Msg = { id?: number; result?: unknown; error?: { code: number; message: string } };

const ends: (() => void)[] = [];

const makeQuery = (methods: Dict) => {
  let waiter: ((r: IteratorResult<unknown>) => void) | undefined;
  let done = false;
  ends.push(() => {
    done = true;
    waiter?.({ value: undefined, done: true });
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

const open = async (methods: Dict) => {
  const lines: string[] = [];
  const server = createServer(createClaudeBackend(makeQuery(methods) as never), (l) =>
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
  return { call, server };
};

afterEach(() => {
  for (const end of ends.splice(0)) end();
});

test("busy_is_read_from_the_error_code", async () => {
  const { call } = await open({
    reloadPlugins: async () => {
      throw Object.assign(new Error("refused"), { errorCode: "reload_plugins_busy" });
    },
  });
  const reply = await call("session/reloadPlugins", { sessionKey: "k1" });
  expect(reply.error?.message).toBe("The session is busy; try again when it is idle.");
});

test("busy_falls_back_to_the_word", async () => {
  const { call } = await open({
    reloadPlugins: async () => {
      throw new Error("agent is Busy");
    },
  });
  const reply = await call("session/reloadPlugins", { sessionKey: "k1" });
  expect(reply.error?.message).toBe("The session is busy; try again when it is idle.");
});

test("other_reload_failures_stay_generic", async () => {
  const { call } = await open({
    reloadPlugins: async () => {
      throw Object.assign(new Error("boom"), { errorCode: "other" });
    },
  });
  const reply = await call("session/reloadPlugins", { sessionKey: "k1" });
  expect(reply.error?.message).toBe("Could not reload plugins");
});

test("closed_session_error_is_not_an_sdk_failure", async () => {
  const { call } = await open({
    reloadPlugins: async () => {
      throw new Error("session is closed");
    },
    mcpServerStatus: async () => {
      throw new Error("session is closed");
    },
  });
  const a = await call("session/reloadPlugins", { sessionKey: "k1" });
  expect(a.error?.message).toBe("session is closed");
  const b = await call("session/mcpStatus", { sessionKey: "k1" });
  expect(b.error?.message).toBe("session is closed");
});

test("empty_names_are_dropped", () => {
  const rows = toLiveRows([
    { name: "\u202e\u200b\u0007", status: "connected" },
    { name: "ok", status: "connected" },
  ]);
  expect(rows.map((r) => r.name)).toEqual(["ok"]);
  const r = toReloaded({
    cache_impact: {
      mcp_servers_added: ["\u200b", "a"],
      mcp_servers_removed: ["\u202e", "b"],
    },
  });
  expect(r.mcpAdded).toEqual(["a"]);
  expect(r.mcpRemoved).toEqual(["b"]);
});

test("empty_names_do_not_use_up_the_name_cap", () => {
  const added = [...Array.from({ length: 150 }, () => "\u200b"), "x"];
  expect(toReloaded({ cache_impact: { mcp_servers_added: added } }).mcpAdded).toEqual(["x"]);
});

const bytes = (v: string) => Buffer.byteLength(v, "utf8");
const errorOf = (text: string) =>
  toLiveRows([{ name: "s", status: "failed", error: text }])[0]?.error as string;
const word = "\u{1F600}\u{1F600}\u{1F600}";

test("a_cut_the_host_cannot_mask_drops_the_partial_word", () => {
  const error = errorOf(Array.from({ length: 6_000 }, () => word).join(" "));
  expect(bytes(error)).toBeLessThanOrEqual(65_536);
  expect(error.endsWith("\u2026")).toBe(true);
  for (const w of error.slice(0, -1).split(" ")) expect(w).toBe(word);
});

test("a_cut_over_the_bound_is_left_for_the_host_to_mask", () => {
  const error = errorOf("x ".repeat(40_000));
  expect(bytes(error)).toBeGreaterThan(65_536);
  expect(bytes(error)).toBeLessThanOrEqual(65_539);
  expect(error.endsWith("\u2026")).toBe(true);
});

test("a_short_error_is_untouched", () => {
  const [row] = toLiveRows([{ name: "s", status: "failed", error: "  could not  connect " }]);
  expect(row?.error).toBe("could not connect");
});
