import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createClaudeBackend } from "../src/claude/backend.js";
import { createMapState, mapMessage } from "../src/claude/map.js";
import { accessEvent, planLimitEvents } from "../src/claude/planLimits.js";
import type { AgentEvent, StartParams } from "../src/protocol.js";

vi.mock("../src/claude/planLimits.js", async (original) => {
  const real = await original<typeof import("../src/claude/planLimits.js")>();
  return {
    ...real,
    planLimitEvents: vi.fn(real.planLimitEvents),
    accessEvent: vi.fn(real.accessEvent),
  };
});

vi.setConfig({ testTimeout: 60_000 });

type Dict = Record<string, unknown>;

const ROOT = fileURLToPath(new URL("../../", import.meta.url));
const LIMITS = `${ROOT}fixtures/release-1-1/limits/`;
const fixture = (name: string): Dict => JSON.parse(readFileSync(`${LIMITS}${name}`, "utf8"));

const rateLimitFrames = (): Dict[] => {
  const sessions = fixture("events.json").sessions as { turns: { event: Dict | null }[] }[];
  return sessions.flatMap((s) => s.turns.map((t) => t.event)).filter((e): e is Dict => !!e);
};
const retry = (name: string): Dict => (fixture("retry.json")[name] as { frame: Dict }).frame;
const accountInfoOf = (name: string): Dict =>
  (fixture("account-info.json")[name] as { accountInfo: Dict }).accountInfo;

const decoder = vi.mocked(planLimitEvents);
const access = vi.mocked(accessEvent);

const SENTINEL: AgentEvent = {
  kind: "planLimits",
  limits: [
    {
      window: "fiveHour",
      label: null,
      usedPercent: 38,
      status: "allowed",
      resetsAt: 1800010800,
      seenAt: 1_700_000_000_000,
    },
  ],
};

const map = (m: unknown, state = createMapState()): AgentEvent[] => mapMessage(m as never, state);
const isPlan = (e: AgentEvent) => e.kind === "planLimits" || e.kind === "planAccess";

beforeEach(() => {
  decoder.mockClear();
  access.mockClear();
});

type Compiled = { status: number; output: string };

// The compiler ships no JavaScript API from 7.x on, so the test runs its command-line entry.
const compile = (dir: string): Compiled => {
  const require = createRequire(import.meta.url);
  const tsc = join(dirname(require.resolve("typescript/package.json")), "bin", "tsc");
  const colour = new RegExp(`${String.fromCharCode(27)}\\[[0-9;]*m`, "g");
  const plain = (text: unknown) => String(text ?? "").replace(colour, "");
  try {
    const out = execFileSync(process.execPath, [tsc, "-p", join(dir, "tsconfig.json")], {
      cwd: dir,
      encoding: "utf8",
      timeout: 60_000,
      stdio: ["ignore", "pipe", "pipe"],
    });
    return { status: 0, output: plain(out) };
  } catch (e) {
    const err = e as { status?: number | null; stdout?: unknown; stderr?: unknown };
    return { status: err.status ?? -1, output: plain(err.stdout) + plain(err.stderr) };
  }
};

const writeProject = (dir: string, files: string[]) =>
  writeFileSync(
    join(dir, "tsconfig.json"),
    JSON.stringify({
      compilerOptions: {
        target: "ES2023",
        module: "NodeNext",
        moduleResolution: "NodeNext",
        strict: true,
        noUncheckedIndexedAccess: true,
        noEmit: true,
        skipLibCheck: true,
        typeRoots: [`${ROOT}node_modules/@types`],
        types: ["node"],
      },
      files,
    }),
  );

test("plan_events_are_typed", { timeout: 150_000 }, () => {
  const dir = mkdtempSync(join(tmpdir(), "peroun-plan-types-"));
  try {
    writeFileSync(join(dir, "package.json"), '{ "type": "module" }\n');
    const protocol = JSON.stringify(`${ROOT}sidecar/src/protocol.js`);
    const good = `import type { AgentEvent, PlanLimit } from ${protocol};
type Same<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false;
type Access = Extract<AgentEvent, { kind: "planAccess" }>;
type Limits = Extract<AgentEvent, { kind: "planLimits" }>;
export const keysOfAccess: Same<keyof Access, "kind" | "access" | "plan"> = true;
export const accessKinds: Same<Access["access"], "plan" | "usage" | "unknown"> = true;
export const accessPlan: Same<Access["plan"], string | null> = true;
export const keysOfLimits: Same<keyof Limits, "kind" | "limits"> = true;
export const limitsList: Same<Limits["limits"], PlanLimit[]> = true;
export const keysOfLimit: Same<
  keyof PlanLimit,
  "window" | "label" | "usedPercent" | "status" | "resetsAt" | "seenAt"
> = true;
export const windows: Same<
  PlanLimit["window"],
  "fiveHour" | "sevenDay" | "sevenDayModel" | "overage" | "other"
> = true;
export const label: Same<PlanLimit["label"], string | null> = true;
export const used: Same<PlanLimit["usedPercent"], number | null> = true;
export const status: Same<PlanLimit["status"], "allowed" | "warning" | "reached" | null> = true;
export const resets: Same<PlanLimit["resetsAt"], number | null> = true;
export const seen: Same<PlanLimit["seenAt"], number> = true;
export const decoded: AgentEvent[] = JSON.parse(
  '[{"kind":"planAccess","access":"usage","plan":null},{"kind":"planLimits","limits":[]}]',
);
export const samples: AgentEvent[] = [
  { kind: "planAccess", access: "plan", plan: "Fake Plan" },
  { kind: "planAccess", access: "unknown", plan: null },
  {
    kind: "planLimits",
    limits: [
      { window: "sevenDayModel", label: "fake-model", usedPercent: null, status: null,
        resetsAt: null, seenAt: 1 },
      { window: "overage", label: null, usedPercent: 100, status: "reached",
        resetsAt: 1800001860, seenAt: 2 },
    ],
  },
];
// @ts-expect-error an access the spec does not name
export const badAccess: AgentEvent = { kind: "planAccess", access: "free", plan: null };
// @ts-expect-error a window the spec does not name
export const badWindow: PlanLimit = { window: "daily", label: null, usedPercent: null,
  status: null, resetsAt: null, seenAt: 0 };
export const narrowed = (e: AgentEvent): string | null =>
  e.kind === "planAccess" ? e.plan : e.kind === "planLimits" ? String(e.limits.length) : null;
`;
    writeFileSync(join(dir, "probe.ts"), good);
    writeProject(dir, ["probe.ts"]);
    const passed = compile(dir);
    expect(
      passed,
      "the sidecar's AgentEvent carries both plan kinds as the spec gives them",
    ).toEqual({ status: 0, output: expect.not.stringMatching(/error TS\d+/) });

    writeFileSync(
      join(dir, "bad.ts"),
      `${good}export const wrongWindow: PlanLimit["window"] = "daily";\n`,
    );
    writeProject(dir, ["bad.ts"]);
    const failed = compile(dir);
    expect(failed.status, failed.output).not.toBe(0);
    expect(failed.output, "the bad line is the compiler's own error").toMatch(/\bTS2322\b/);
    expect(failed.output).toMatch(/bad\.ts/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("limit_messages_reach_the_decoder", () => {
  const frames = rateLimitFrames();
  expect(frames.length, "events.json holds rate_limit_event frames").toBeGreaterThan(5);
  for (const frame of [...frames, retry("waitingOnLimit"), retry("waitingOnLimitUnnamed")]) {
    decoder.mockClear();
    decoder.mockReturnValueOnce([SENTINEL]);
    const label = `${frame.type}/${String(frame.subtype ?? "")}`;
    expect(map(frame), label).toEqual([SENTINEL]);
    expect(decoder, label).toHaveBeenCalledTimes(1);
    expect(decoder.mock.calls[0]?.[0], label).toEqual(frame);
  }

  decoder.mockClear();
  decoder.mockReturnValueOnce([]);
  expect(map(frames[0]), "the decoder's empty answer is the message's events").toEqual([]);
});

test("limit_messages_reach_the_decoder: other retries map as today", () => {
  const refused = retry("connectionRefused");
  const { usage_limit: _, ...bare } = retry("waitingOnLimit");
  const variants: Record<string, Dict> = {
    connectionRefused: refused,
    "a top-level rate_limit_type": { ...bare, rate_limit_type: "five_hour", resets_at: 1800001860 },
    "a null usage_limit": { ...bare, usage_limit: null },
    "a usage_limit that is not an object": { ...bare, usage_limit: "five_hour" },
  };
  const real = decoder.getMockImplementation();
  decoder.mockReturnValue([SENTINEL]);
  try {
    for (const [name, frame] of Object.entries(variants)) {
      decoder.mockClear();
      const events = map(frame);
      expect(decoder, name).not.toHaveBeenCalled();
      expect(events.length, `${name} still reaches the page`).toBeGreaterThan(0);
      expect(events.some(isPlan), name).toBe(false);
    }
  } finally {
    if (real) decoder.mockImplementation(real);
  }
});

test("limit_messages_reach_the_decoder: the rejected turn's error and result map as today", () => {
  const frames = fixture("rejected.json").frames as Dict[];
  const rejected = rateLimitFrames().find(
    (f) => (f.rate_limit_info as Dict).status === "rejected",
  ) as Dict;
  const state = createMapState();
  decoder.mockReturnValueOnce([SENTINEL]);
  expect(map(rejected, state)).toEqual([SENTINEL]);
  decoder.mockClear();

  const error = map(frames[1], state);
  const result = map(frames[2], state);
  expect(decoder, "the agent's own rate_limit message is not a limit event").not.toHaveBeenCalled();
  expect(error.some(isPlan)).toBe(false);
  expect(result.some(isPlan)).toBe(false);
  expect(result).toHaveLength(1);
  expect(result[0]).toMatchObject({ kind: "turnEnd", isError: true });
});

type Fake = {
  queryFn: (args: { prompt: AsyncIterable<unknown>; options: Dict }) => unknown;
  userMessages: Dict[];
  asked: () => number;
  push: (m: unknown) => void;
  end: () => void;
};

const makeFake = (accountInfo: () => Promise<unknown>): Fake => {
  const userMessages: Dict[] = [];
  const queue: unknown[] = [];
  let asked = 0;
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
  const queryFn = ({ prompt }: { prompt: AsyncIterable<unknown>; options: Dict }) => {
    void (async () => {
      for await (const m of prompt) userMessages.push(m as Dict);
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
      setPermissionMode: async () => {},
      accountInfo: () => {
        asked++;
        return accountInfo();
      },
      close: () => {},
    };
  };
  return {
    queryFn,
    userMessages,
    asked: () => asked,
    push: (m) => {
      queue.push(m);
      flush();
    },
    end: () => {
      done = true;
      flush();
    },
  };
};

const START: StartParams = {
  sessionKey: "fake-k1",
  cwd: "/tmp/fake-work",
  claudePath: "/opt/fake/bin/claude",
};
const INIT = {
  type: "system",
  subtype: "init",
  session_id: "00000000-0000-4000-8000-000000000001",
  model: "fake-model",
  cwd: "/tmp/fake-work",
  permissionMode: "default",
  mcp_servers: [],
  slash_commands: [],
};
const REPLY = [
  { type: "assistant", message: { id: "fake-m1", content: [{ type: "text", text: "Hi" }] } },
  { type: "result", subtype: "success", is_error: false, num_turns: 1, duration_ms: 10 },
];

let fakes: Fake[] = [];

afterEach(() => {
  for (const f of fakes) f.end();
  fakes = [];
});

const firstTurn = async (accountInfo: () => Promise<unknown>) => {
  const fake = makeFake(accountInfo);
  fakes.push(fake);
  const events: AgentEvent[] = [];
  const backend = createClaudeBackend(fake.queryFn as never, async () => "2.1.358");
  const session = await backend.start(START, (e) => events.push(e));
  fake.push(INIT);
  await vi.waitFor(() => expect(events.some((e) => e.kind === "ready")).toBe(true));
  await session.prompt("hi");
  await vi.waitFor(() => expect(fake.userMessages).toHaveLength(1));
  for (const m of REPLY) fake.push(m);
  await vi.waitFor(() => expect(events.some((e) => e.kind === "turnEnd")).toBe(true));
  return { fake, events, session };
};

test("account_info_never_holds_the_first_prompt", async () => {
  const { fake, events } = await firstTurn(() => new Promise<never>(() => {}));
  expect(fake.asked(), "the session asks for the account once it is ready").toBe(1);
  expect(access).not.toHaveBeenCalled();
  expect(events.some(isPlan)).toBe(false);

  fake.push(INIT);
  await new Promise((r) => setTimeout(r, 50));
  expect(fake.asked(), "once per session").toBe(1);
});

test("account_info_never_holds_the_first_prompt: a late answer is emitted", async () => {
  const info = accountInfoOf("storedSignIn");
  let answer: (v: unknown) => void = () => {};
  const late = new Promise((r) => {
    answer = r;
  });
  const told: AgentEvent = { kind: "planAccess", access: "plan", plan: "Fake Plan" };
  access.mockReturnValueOnce(told);
  const { events } = await firstTurn(() => late);
  expect(events.some(isPlan)).toBe(false);

  answer(info);
  await vi.waitFor(() => expect(events.filter(isPlan)).toEqual([told]));
  expect(access).toHaveBeenCalledTimes(1);
  expect(access.mock.calls[0]?.[0]).toEqual(info);
  expect(access.mock.calls[0]?.[1], "no connection kind in the start parameters").toBeNull();
});

test("account_info_never_holds_the_first_prompt: a null answer and a rejection emit nothing", async () => {
  access.mockReturnValueOnce(null);
  const quiet = await firstTurn(async () => accountInfoOf("signedOut"));
  await vi.waitFor(() => expect(access).toHaveBeenCalledTimes(1));
  expect(quiet.events.some(isPlan)).toBe(false);

  access.mockClear();
  const failed = await firstTurn(async () => {
    throw new Error("fake account lookup failed");
  });
  await new Promise((r) => setTimeout(r, 50));
  expect(failed.fake.asked()).toBe(1);
  expect(access).not.toHaveBeenCalled();
  expect(failed.events.some(isPlan)).toBe(false);
});
