import { readFileSync } from "node:fs";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createClaudeBackend } from "../src/claude/backend.js";
import { accessEvent, planLimitEvents } from "../src/claude/planLimits.js";
import type { AgentEvent, PlanLimit, StartParams } from "../src/protocol.js";

type Dict = Record<string, unknown>;

const fixture = (name: string): Dict =>
  JSON.parse(
    readFileSync(new URL(`../../fixtures/release-1-1/limits/${name}`, import.meta.url), "utf8"),
  ) as Dict;

const NOW = 1_799_990_000_000;

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(NOW);
});

afterEach(() => {
  vi.useRealTimers();
});

type Turn = { headers: string; event: Dict | null };
const turns = (): Turn[] =>
  (fixture("events.json").sessions as { access: string; turns: Turn[] }[])
    .filter((s) => s.access === "made-up subscription token")
    .flatMap((s) => s.turns);
const eventFor = (headers: string): Dict => {
  const turn = turns().find((t) => t.headers === headers && t.event);
  if (!turn?.event) throw new Error(`no event for ${headers}`);
  return turn.event;
};

const limitsOf = (m: Dict): PlanLimit[] => {
  const out = planLimitEvents(m);
  expect(out).toHaveLength(1);
  const [only] = out;
  expect(only?.kind).toBe("planLimits");
  return (only as Extract<AgentEvent, { kind: "planLimits" }>).limits;
};

const order = (l: PlanLimit) => `${l.window}|${l.label ?? ""}`;
const sorted = (list: PlanLimit[]) => [...list].sort((a, b) => order(a).localeCompare(order(b)));

const limit = (
  window: PlanLimit["window"],
  label: string | null,
  usedPercent: number | null,
  status: PlanLimit["status"],
  resetsAt: number | null,
): PlanLimit => ({ window, label, usedPercent, status, resetsAt, seenAt: NOW });

const H5 = 1800010800;
const D7 = 1800345600;
const OI = 1800432000;
const RJ = 1800001860;

const rateEvent = (info: unknown): Dict => ({
  type: "rate_limit_event",
  rate_limit_info: info,
  uuid: "00000000-0000-4000-8000-0000000000e9",
  session_id: "00000000-0000-4000-8000-000000000009",
});

const share = (utilization: unknown) =>
  rateEvent({
    status: "allowed",
    resetsAt: H5,
    rateLimitType: "five_hour",
    unifiedWindows: { five_hour: { utilization, resetsAt: H5, status: "allowed" } },
  });

test("each_window_is_decoded", () => {
  const expected: Record<string, PlanLimit[]> = {
    first: [limit("fiveHour", null, 38, "allowed", H5), limit("sevenDay", null, 12, "allowed", D7)],
    moved: [limit("fiveHour", null, 41, "allowed", H5), limit("sevenDay", null, 12, "allowed", D7)],
    weeklyClaim: [
      limit("fiveHour", null, 41, "allowed", H5),
      limit("sevenDay", null, 70, "allowed", D7),
    ],
    overageIncluded: [
      limit("fiveHour", null, 41, "allowed", H5),
      limit("sevenDay", null, 70, "allowed", D7),
      limit("overage", "seven_day_overage_included", 55, "allowed", OI),
    ],
    warning: [
      limit("fiveHour", null, 92, "warning", H5),
      limit("sevenDay", null, 70, "allowed", D7),
    ],
    modelClaim: [
      limit("fiveHour", null, 41, "allowed", H5),
      limit("sevenDay", null, 70, "allowed", D7),
      limit("overage", "seven_day_overage_included", 55, "allowed", OI),
      limit("sevenDayModel", "sonnet", null, "allowed", D7),
    ],
    overageInUse: [
      limit("fiveHour", null, 100, "reached", H5),
      limit("sevenDay", null, 70, "allowed", D7),
      limit("overage", "seven_day_overage_included", 55, "allowed", OI),
      limit("overage", null, null, "allowed", 1801728000),
    ],
    rejected: [
      limit("fiveHour", null, 100, "reached", RJ),
      limit("sevenDay", null, 70, "allowed", D7),
    ],
  };
  const seen = new Set<string>();
  for (const turn of turns()) {
    if (!turn.event) continue;
    seen.add(turn.headers);
    const want = expected[turn.headers];
    expect(want, `an expectation for ${turn.headers}`).toBeDefined();
    expect(sorted(limitsOf(turn.event)), turn.headers).toEqual(sorted(want ?? []));
  }
  expect([...seen].sort()).toEqual(Object.keys(expected).sort());

  expect(
    limitsOf(
      rateEvent({
        status: "allowed_warning",
        rateLimitType: "seven_day",
        resetsAt: D7,
        utilization: 0.95,
      }),
    ),
  ).toEqual([limit("sevenDay", null, 95, "warning", D7)]);
  expect(
    limitsOf(rateEvent({ status: "allowed", rateLimitType: "five_hour", resetsAt: H5 })),
  ).toEqual([limit("fiveHour", null, null, "allowed", H5)]);
  expect(limitsOf(rateEvent({ status: "allowed", rateLimitType: "five_hour" }))).toEqual([
    limit("fiveHour", null, null, "allowed", null),
  ]);

  expect(
    sorted(
      limitsOf(
        rateEvent({
          status: "allowed",
          resetsAt: H5,
          rateLimitType: "five_hour",
          overageStatus: "allowed_warning",
          overageResetsAt: 1801728000,
          isUsingOverage: false,
          unifiedWindows: {
            five_hour: { utilization: 0.2, resetsAt: H5, status: "allowed" },
            thirty_day: { utilization: 0.05, resetsAt: 1802592000, status: "allowed" },
          },
        }),
      ),
    ),
  ).toEqual(
    sorted([
      limit("fiveHour", null, 20, "allowed", H5),
      limit("other", "thirty_day", 5, "allowed", 1802592000),
      limit("overage", null, null, "warning", 1801728000),
    ]),
  );
  expect(
    limitsOf(rateEvent({ status: "allowed", rateLimitType: "monthly", resetsAt: 1802592000 })),
  ).toEqual([limit("other", "monthly", null, "allowed", 1802592000)]);
});

test("the_scale_is_p10_s2_s", () => {
  const used = (u: unknown) => limitsOf(share(u))[0]?.usedPercent;
  expect(used(0)).toBe(0);
  expect(used(0.92)).toBe(92);
  expect(used(1)).toBe(100);
  expect(used(1.2)).toBe(100);
  expect(used(0.412)).toBe(41);
  expect(used(0.004)).toBe(0);
  expect(used(-0.1)).toBe(0);
  const top = limitsOf(
    rateEvent({
      status: "allowed_warning",
      rateLimitType: "five_hour",
      resetsAt: H5,
      utilization: 0.38,
    }),
  );
  expect(top[0]?.usedPercent).toBe(38);
});

test("per_model_windows_keep_the_agent_s_word", () => {
  const model = limitsOf(eventFor("modelClaim")).filter((l) => l.window === "sevenDayModel");
  expect(model).toEqual([limit("sevenDayModel", "sonnet", null, "allowed", D7)]);

  expect(
    limitsOf(rateEvent({ status: "allowed", rateLimitType: "seven_day_opus", resetsAt: D7 })),
  ).toEqual([limit("sevenDayModel", "opus", null, "allowed", D7)]);
});

test("a_retry_on_a_limit_reads_reached", () => {
  const retry = fixture("retry.json") as Record<string, { frame: Dict }>;
  expect(planLimitEvents(retry.waitingOnLimit?.frame ?? {})).toEqual([
    { kind: "planLimits", limits: [limit("fiveHour", null, null, "reached", RJ)] },
  ]);
  expect(planLimitEvents(retry.waitingOnLimitUnnamed?.frame ?? {})).toEqual([
    { kind: "planLimits", limits: [limit("other", null, null, "reached", RJ)] },
  ]);
  const weekly = {
    ...retry.waitingOnLimit?.frame,
    usage_limit: { rate_limit_type: "seven_day", resets_at: D7 },
  };
  expect(limitsOf(weekly)).toEqual([limit("sevenDay", null, null, "reached", D7)]);

  const rejected = limitsOf(eventFor("rejected"));
  expect(rejected.find((l) => l.window === "fiveHour")?.status).toBe("reached");
  expect(rejected.find((l) => l.window === "sevenDay")?.status).toBe("allowed");
  expect(
    limitsOf(rateEvent({ status: "rejected", rateLimitType: "seven_day", resetsAt: D7 })),
  ).toEqual([limit("sevenDay", null, null, "reached", D7)]);
});

test("malformed_events_give_nothing", () => {
  const hostile: unknown[] = [
    rateEvent(undefined),
    rateEvent(null),
    rateEvent("allowed"),
    rateEvent(42),
    { type: "rate_limit_event" },
    { type: "system", subtype: "api_retry", usage_limit: null },
    { type: "system", subtype: "api_retry", usage_limit: "soon" },
    { type: "system", subtype: "api_retry", usage_limit: 7 },
  ];
  for (const m of hostile) {
    expect(() => planLimitEvents(m as Dict), JSON.stringify(m)).not.toThrow();
    expect(planLimitEvents(m as Dict), JSON.stringify(m)).toEqual([]);
  }

  const strange: unknown[] = [
    rateEvent({ unifiedWindows: "five_hour" }),
    rateEvent({ status: 5, rateLimitType: 9, resetsAt: "later", unifiedWindows: [] }),
    rateEvent({ unifiedWindows: { five_hour: { utilization: { deep: true } } } }),
    rateEvent([1, 2, 3]),
    { type: "system", subtype: "api_retry", usage_limit: { rate_limit_type: 3, resets_at: "x" } },
  ];
  for (const m of strange) {
    expect(() => planLimitEvents(m as Dict), JSON.stringify(m)).not.toThrow();
    const out = planLimitEvents(m as Dict);
    expect(out.some((e) => e.kind === "other")).toBe(false);
    for (const e of out) {
      expect(e.kind).toBe("planLimits");
      for (const l of (e as Extract<AgentEvent, { kind: "planLimits" }>).limits) {
        expect(l.usedPercent === null || typeof l.usedPercent === "number").toBe(true);
        expect(l.resetsAt === null || typeof l.resetsAt === "number").toBe(true);
        expect(JSON.stringify(l)).not.toContain("deep");
      }
    }
  }

  const mixed = limitsOf(
    rateEvent({
      status: "allowed",
      resetsAt: H5,
      rateLimitType: "five_hour",
      unifiedWindows: {
        five_hour: { utilization: 0.3, resetsAt: H5, status: "allowed" },
        seven_day: null,
        seven_day_overage_included: "broken",
        thirty_day: 12,
      },
    }),
  );
  expect(mixed).toEqual([limit("fiveHour", null, 30, "allowed", H5)]);

  const text = limitsOf(share("0.5"))[0];
  expect(text === undefined || text.usedPercent === null || text.usedPercent === 50).toBe(true);
});

test("access_is_plan_usage_or_unknown", () => {
  const cases = fixture("account-info.json") as Record<string, { accountInfo?: unknown }>;
  const info = (name: string) => cases[name]?.accountInfo;
  const expected: Record<string, { access: string; plan: string | null }> = {
    key: { access: "usage", plan: null },
    keyHelper: { access: "usage", plan: null },
    subscriptionToken: { access: "plan", plan: null },
    gatewayBearer: { access: "usage", plan: null },
    storedSignIn: { access: "plan", plan: "Claude Max" },
    bedrock: { access: "usage", plan: null },
    vertex: { access: "usage", plan: null },
    signedOut: { access: "unknown", plan: null },
  };
  const named = Object.keys(cases).filter((k) => typeof cases[k] === "object");
  expect(named.sort()).toEqual(Object.keys(expected).sort());
  for (const [name, want] of Object.entries(expected)) {
    for (const kind of [null, "inherit"]) {
      expect(accessEvent(info(name), kind), `${name} on ${kind}`).toEqual({
        kind: "planAccess",
        ...want,
      });
    }
  }

  for (const kind of ["anthropicApiKey", "gateway", "bedrock", "vertex"]) {
    for (const name of ["storedSignIn", "subscriptionToken", "signedOut"]) {
      expect(accessEvent(info(name), kind), `${name} on ${kind}`).toMatchObject({
        kind: "planAccess",
        access: "usage",
      });
    }
    expect(accessEvent({}, kind)).toMatchObject({ kind: "planAccess", access: "usage" });
  }

  const plan = (i: unknown) => accessEvent(i, null);
  for (const tokenSource of [
    "CLAUDE_CODE_OAUTH_TOKEN",
    "CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR",
    "claude.ai",
    "CCR_OAUTH_TOKEN_FILE",
  ]) {
    expect(plan({ tokenSource, apiProvider: "firstParty" }), tokenSource).toEqual({
      kind: "planAccess",
      access: "plan",
      plan: null,
    });
  }
  expect(plan({ subscriptionType: "Team plan", apiProvider: "firstParty" })).toEqual({
    kind: "planAccess",
    access: "plan",
    plan: "Team plan",
  });
  expect(plan({ apiProvider: "foundry" })).toMatchObject({ access: "usage" });
  expect(plan({ subscriptionType: "Team plan", apiProvider: "bedrock" })).toMatchObject({
    access: "usage",
  });
  expect(plan({ subscriptionType: "Team plan", apiKeySource: "ANTHROPIC_API_KEY" })).toMatchObject({
    access: "usage",
  });
  expect(plan({ tokenSource: "apiKeyHelper", subscriptionType: "Team plan" })).toMatchObject({
    access: "usage",
  });
  expect(plan({ apiKeySource: "none", tokenSource: "none" })).toEqual({
    kind: "planAccess",
    access: "unknown",
    plan: null,
  });
  expect(plan({})).toEqual({ kind: "planAccess", access: "unknown", plan: null });
  expect(plan({ tokenSource: "something_new" })).toMatchObject({ access: "unknown" });

  for (const notObject of [null, undefined, "plan", 5, true]) {
    expect(accessEvent(notObject, null), String(notObject)).toBeNull();
    expect(accessEvent(notObject, "anthropicApiKey"), String(notObject)).toBeNull();
  }
});

test("nothing_is_requested", async () => {
  vi.clearAllTimers();
  planLimitEvents(eventFor("overageInUse"));
  planLimitEvents((fixture("retry.json").waitingOnLimit as { frame: Dict }).frame);
  accessEvent((fixture("account-info.json").storedSignIn as Dict).accountInfo, null);
  expect(vi.getTimerCount()).toBe(0);
  vi.useRealTimers();

  const fetchSpy = vi.spyOn(globalThis, "fetch");
  const calls: string[] = [];
  const queue: unknown[] = [];
  let waiter: ((r: IteratorResult<unknown>) => void) | undefined;
  let done = false;
  const flush = () => {
    if (!waiter) return;
    const w = waiter;
    if (queue.length > 0) {
      waiter = undefined;
      w({ value: queue.shift(), done: false });
    } else if (done) {
      waiter = undefined;
      w({ value: undefined, done: true });
    }
  };
  const push = (m: unknown) => {
    queue.push(m);
    flush();
  };
  const info = (fixture("account-info.json").subscriptionToken as Dict).accountInfo;
  const record =
    <T>(name: string, answer: T) =>
    async (..._args: unknown[]) => {
      calls.push(name);
      return answer;
    };
  const queryFn = ({ prompt }: { prompt: AsyncIterable<unknown> }) => {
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
              waiter = resolve;
              flush();
            }),
          return: async () => ({ value: undefined, done: true as const }),
        };
      },
      interrupt: record("interrupt", undefined),
      setPermissionMode: record("setPermissionMode", undefined),
      setModel: record("setModel", undefined),
      applyFlagSettings: record("applyFlagSettings", undefined),
      supportedModels: record("supportedModels", []),
      supportedCommands: record("supportedCommands", []),
      mcpServerStatus: record("mcpServerStatus", []),
      getContextUsage: record("getContextUsage", null),
      accountInfo: record("accountInfo", info),
      usage_EXPERIMENTAL_MAY_CHANGE_DO_NOT_RELY_ON_THIS_API_YET: record("usage", null),
      close: () => {
        calls.push("close");
      },
    };
  };

  const events: AgentEvent[] = [];
  const params: StartParams = { sessionKey: "k1", cwd: "/tmp/work", claudePath: "/x" };
  await createClaudeBackend(queryFn as never).start(params, (e) => events.push(e));
  push({
    type: "system",
    subtype: "init",
    session_id: "00000000-0000-4000-8000-000000000001",
    model: "model-x",
    cwd: "/tmp/work",
    permissionMode: "default",
    mcp_servers: [],
    slash_commands: [],
  });
  await vi.waitFor(() =>
    expect(events.filter((e) => e.kind === "planAccess")).toEqual([
      { kind: "planAccess", access: "plan", plan: null },
    ]),
  );
  await new Promise((r) => setTimeout(r, 50));
  const before = calls.length;

  const retry = fixture("retry.json") as Record<string, { frame: Dict }>;
  push(eventFor("first"));
  push(eventFor("rejected"));
  push(retry.waitingOnLimit?.frame);
  await vi.waitFor(() => expect(events.filter((e) => e.kind === "planLimits")).toHaveLength(3));
  await new Promise((r) => setTimeout(r, 50));

  expect(calls.slice(before)).toEqual([]);
  expect(calls.filter((c) => c === "accountInfo")).toHaveLength(1);
  expect(calls).not.toContain("usage");
  expect(fetchSpy).not.toHaveBeenCalled();
  done = true;
  flush();
  fetchSpy.mockRestore();
});
