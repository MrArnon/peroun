import { beforeEach, expect, test, vi } from "vitest";
import type { AgentSession } from "../src/backend.js";
import { createClaudeBackend } from "../src/claude/backend.js";
import type { AgentEvent, StartParams } from "../src/protocol.js";

type Dict = Record<string, unknown>;

type Fake = {
  queryFn: (args: { prompt: AsyncIterable<unknown>; options: Dict }) => unknown;
  options: () => Dict;
  started: () => number;
  modes: string[];
  push: (m: unknown) => void;
};

const makeFake = (): Fake => {
  let options: Dict = {};
  let started = 0;
  const modes: string[] = [];
  const queue: unknown[] = [];
  let waiter: ((r: IteratorResult<unknown>) => void) | undefined;

  const flush = () => {
    if (waiter && queue.length > 0) {
      const w = waiter;
      waiter = undefined;
      w({ value: queue.shift(), done: false });
    }
  };

  const queryFn = ({ prompt, options: o }: { prompt: AsyncIterable<unknown>; options: Dict }) => {
    options = o;
    started += 1;
    void (async () => {
      for await (const _ of prompt) {
        /* drain */
      }
    })().catch(() => {});
    return {
      [Symbol.asyncIterator]() {
        return {
          next: () =>
            new Promise<IteratorResult<unknown>>((resolve) => {
              waiter = resolve;
              flush();
            }),
          return: async () => ({ value: undefined, done: true as const }),
        };
      },
      interrupt: async () => {},
      setPermissionMode: async (m: string) => {
        modes.push(m);
      },
      close: () => {},
    };
  };

  return {
    queryFn,
    options: () => options,
    started: () => started,
    modes,
    push: (m) => {
      queue.push(m);
      flush();
    },
  };
};

const baseParams: StartParams = {
  sessionKey: "k1",
  cwd: "/tmp/work",
  claudePath: "/opt/claude/bin/claude",
};

let events: AgentEvent[];
let fake: Fake;

const begin = async (params: Record<string, unknown> = {}): Promise<AgentSession> => {
  const backend = createClaudeBackend(fake.queryFn as never);
  return backend.start({ ...baseParams, ...params } as StartParams, (e) => events.push(e));
};

const init = (permissionMode: string) => ({
  type: "system",
  subtype: "init",
  session_id: "sess-1",
  model: "model-x",
  cwd: "/tmp/work",
  permissionMode,
  mcp_servers: [],
  slash_commands: [],
});

const unavailable = () =>
  events.filter((e) => (e as { kind: string }).kind === "modeUnavailable") as unknown as Array<{
    kind: string;
    requested: string;
    actual: string;
    reason: string;
  }>;

beforeEach(() => {
  events = [];
  fake = makeFake();
});

test.each(["auto", "plan", "acceptEdits", "default", "dontAsk"])(
  "start_mode_passed_to_agent: %s reaches the query options",
  async (mode) => {
    await begin({ permissionMode: mode });
    expect(fake.options().permissionMode).toBe(mode);
  },
);

test("start_mode_passed_to_agent: set_mode forwards a real mode", async () => {
  const session = await begin({ permissionMode: "auto" });
  await session.setMode("plan");
  expect(fake.modes).toEqual(["plan"]);
});

test("bypass_never_sent: a start with bypassPermissions is rejected", async () => {
  await expect(begin({ permissionMode: "bypassPermissions" })).rejects.toThrow();
  expect(fake.started()).toBe(0);
  expect(JSON.stringify(fake.options())).not.toContain("bypassPermissions");
});

test("bypass_never_sent: setMode with bypassPermissions is rejected", async () => {
  const session = await begin({ permissionMode: "auto" });
  await expect(session.setMode("bypassPermissions" as never)).rejects.toThrow();
  expect(fake.modes).toEqual([]);
  expect(JSON.stringify(fake.options())).not.toContain("bypassPermissions");
});

test("mode_unavailable_emitted_when_agent_reports_a_different_mode", async () => {
  await begin({ permissionMode: "auto" });
  fake.push(init("default"));
  await vi.waitFor(() => expect(unavailable()).toHaveLength(1));
  const e = unavailable()[0];
  expect(e.requested).toBe("auto");
  expect(e.actual).toBe("default");
  expect(e.reason.length).toBeGreaterThan(0);
  expect(events.some((x) => x.kind === "ready")).toBe(true);
});

test("no_mode_unavailable_when_the_requested_mode_is_reported", async () => {
  await begin({ permissionMode: "plan" });
  fake.push(init("plan"));
  await vi.waitFor(() => expect(events.some((x) => x.kind === "ready")).toBe(true));
  expect(unavailable()).toHaveLength(0);
});

test("no_mode_unavailable_when_no_mode_was_requested", async () => {
  await begin();
  fake.push(init("default"));
  await vi.waitFor(() => expect(events.some((x) => x.kind === "ready")).toBe(true));
  expect(unavailable()).toHaveLength(0);
});
