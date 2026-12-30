import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { advance, answers, FAKE_CLOCK, open, type Recheck, row } from "../p10-mcp/harness";
import {
  ALPHA,
  BETA,
  failedIn,
  focusWindow,
  GAMMA,
  NAME,
  needsAuthIn,
  OTHER,
  pairs,
  type Reconnect,
  run,
  SESSIONS_AT_ONCE,
  setup,
  stubFocus,
} from "./support";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/extensions/api", async () =>
  (await import("../p10-mcp/harness")).sharedApiMock(),
);
vi.mock("../../src/workspace/mcpRecheck", async (importOriginal) =>
  (await import("../p10-mcp/harness")).singleRecheck(await importOriginal<Recheck>()),
);

type Ctx = Awaited<ReturnType<typeof setup>>;
let ctx: Ctx;
let handle: { recheckAll(): void; stop(): void } | null = null;
let reconnects: Reconnect[] = [];

// A focused window with the switch on; the first focus comes before any problem.
const begin = async () => {
  ctx = await setup(true);
  reconnects = ctx.reconnects;
  handle = ctx.recheck.startRecheck();
  focusWindow();
  await advance(0);
};

beforeEach(async () => {
  vi.useFakeTimers(FAKE_CLOCK);
  localStorage.clear();
  stubFocus(true);
  await begin();
});

afterEach(() => {
  handle?.stop();
  handle = null;
  vi.restoreAllMocks();
  vi.useRealTimers();
});

test("focus_reconnects_needs_sign_in_problems", async () => {
  needsAuthIn(ctx.watch, "k1", ALPHA);
  failedIn(ctx.watch, "k2", BETA);
  open.set("k3", GAMMA);
  answers.set("k3", [row(NAME, "connected")]);
  ctx.watch.setFromReady("k3", GAMMA, [row(NAME, "connected")]);
  await advance(3_000);
  expect(reconnects).toEqual([]);

  focusWindow();
  await advance(500);
  expect(pairs(reconnects)).toEqual([["k1", NAME]]);
});

test("reconnects_are_capped_per_server_and_session", async () => {
  needsAuthIn(ctx.watch, "k1", ALPHA);
  await advance(3_000);
  focusWindow();
  await advance(500);
  expect(pairs(reconnects)).toEqual([["k1", NAME]]);
  const first = reconnects[0].at;

  // 29 s after the first: nothing.
  await advance(first + 29_000 - Date.now());
  focusWindow();
  await advance(500);
  expect(reconnects).toHaveLength(1);

  // 31 s after the first: again.
  await advance(first + 31_000 - Date.now());
  focusWindow();
  await advance(500);
  expect(pairs(reconnects)).toEqual([
    ["k1", NAME],
    ["k1", NAME],
  ]);

  // Nine sessions: eight at once, and the one left out comes first the next time.
  handle?.stop();
  vi.useRealTimers();
  vi.useFakeTimers(FAKE_CLOCK);
  await begin();
  const keys = Array.from({ length: 9 }, (_, i) => `n${i + 1}`);
  for (const [i, key] of keys.entries()) needsAuthIn(ctx.watch, key, `/work/s${i + 1}`);
  await advance(3_000);
  focusWindow();
  await advance(500);
  const once = reconnects.map((r) => r.key);
  expect(once).toHaveLength(SESSIONS_AT_ONCE);
  expect(new Set(once).size).toBe(SESSIONS_AT_ONCE);
  for (const r of reconnects) expect(r.name).toBe(NAME);
  const left = keys.filter((k) => !once.includes(k));
  expect(left).toHaveLength(1);

  await advance(reconnects[0].at + 31_000 - Date.now());
  focusWindow();
  await advance(500);
  const next = reconnects.slice(once.length).map((r) => r.key);
  expect(next.length).toBeGreaterThan(0);
  expect(next.length).toBeLessThanOrEqual(SESSIONS_AT_ONCE);
  expect(next).toContain(left[0]);
});

test("failed_problems_are_not_reconnected_on_their_own", async () => {
  failedIn(ctx.watch, "k1", ALPHA);
  failedIn(ctx.watch, "k2", BETA, "search-server");
  await advance(3_000);
  for (let i = 0; i < 10; i++) {
    focusWindow();
    await run(31_000);
  }
  expect(reconnects).toEqual([]);
  expect(
    ctx.watch
      .problems()
      .map((p) => p.name)
      .sort(),
  ).toEqual([OTHER, "search-server"].sort());
});
