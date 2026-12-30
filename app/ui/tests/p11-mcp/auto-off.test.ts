import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  advance,
  askCount,
  askedKeys,
  FAKE_CLOCK,
  type Recheck,
  statusMock,
} from "../p10-mcp/harness";
import { mocks } from "../workspace/helpers";
import {
  ALPHA,
  BETA,
  focusWindow,
  GAMMA,
  NAME,
  needsAuthIn,
  OTHER,
  pairs,
  type Reconnect,
  run,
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

// The switch off, as the test seam sets it; the window has the focus.
beforeEach(async () => {
  vi.useFakeTimers(FAKE_CLOCK);
  localStorage.clear();
  stubFocus(true);
  ctx = await setup(false);
  reconnects = ctx.reconnects;
  handle = ctx.recheck.startRecheck();
  focusWindow();
  await advance(0);
});

afterEach(() => {
  handle?.stop();
  handle = null;
  vi.restoreAllMocks();
  vi.useRealTimers();
});

test("automatic_reconnects_are_off_by_default", async () => {
  needsAuthIn(ctx.watch, "k1", ALPHA);
  needsAuthIn(ctx.watch, "k2", BETA);
  await advance(3_000);
  focusWindow();
  await advance(500);
  for (let i = 0; i < 10; i++) {
    await run(30_000);
    if (i === 4) focusWindow();
  }
  expect(reconnects).toEqual([]);
  // The 1.1.0 asks went on all the while.
  expect(askCount()).toBeGreaterThanOrEqual(10);
});

test("check_now_reconnects_them", async () => {
  needsAuthIn(ctx.watch, "k1", ALPHA);
  needsAuthIn(ctx.watch, "k2", BETA);
  needsAuthIn(ctx.watch, "k3", GAMMA, OTHER);
  await advance(3_000);
  expect(reconnects).toEqual([]);

  const asked = askCount();
  handle?.recheckAll();
  await advance(500);
  expect(pairs(reconnects).sort((a, b) => (a[0] ?? "").localeCompare(b[0] ?? ""))).toEqual([
    ["k1", NAME],
    ["k2", NAME],
    ["k3", OTHER],
  ]);
  // Each session is asked again after its reconnect.
  for (const key of ["k1", "k2", "k3"]) {
    expect(askedKeys(asked)).toContain(key);
    const at = statusMock().mock.calls.findIndex((c, i) => i >= asked && c[0] === key);
    const done = mocks.agentMcpReconnect.mock.calls.findIndex((c) => c[0] === key);
    expect(statusMock().mock.invocationCallOrder[at]).toBeGreaterThan(
      mocks.agentMcpReconnect.mock.invocationCallOrder[done],
    );
  }

  // A later press reconnects them again.
  await advance(31_000);
  handle?.recheckAll();
  await advance(500);
  expect(reconnects).toHaveLength(6);
});
