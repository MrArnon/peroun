import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { advance, askCount, FAKE_CLOCK, type Recheck } from "../p10-mcp/harness";
import {
  ALPHA,
  BETA,
  blurWindow,
  focusWindow,
  needsAuthIn,
  type Reconnect,
  run,
  runUntil,
  setup,
  stubFocus,
  TICK_MS,
  TICK_TRIES,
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

const begin = async (focused: boolean) => {
  vi.useFakeTimers(FAKE_CLOCK);
  localStorage.clear();
  stubFocus(focused);
  ctx = await setup(true);
  reconnects = ctx.reconnects;
  handle = ctx.recheck.startRecheck();
  if (focused) focusWindow();
  await advance(0);
};

afterEach(() => {
  handle?.stop();
  handle = null;
  vi.restoreAllMocks();
  vi.useRealTimers();
});

const timesOf = (key: string, from: number) =>
  reconnects.filter((r) => r.key === key).map((r) => r.at - from);

// Between one periodic ask and the next.
const SLACK = 30_000 + 5_000;

describe("in the focused window", () => {
  beforeEach(async () => {
    await begin(true);
  });

  test("the_tick_reconnects_at_most_every_two_minutes", async () => {
    const shown = Date.now();
    needsAuthIn(ctx.watch, "k1", ALPHA);
    needsAuthIn(ctx.watch, "k2", BETA);
    await run(300_000);

    for (const key of ["k1", "k2"]) {
      const times = timesOf(key, shown);
      expect(times).toHaveLength(2);
      expect(times[0]).toBeGreaterThanOrEqual(TICK_MS);
      expect(times[0]).toBeLessThanOrEqual(TICK_MS + SLACK);
      expect(times[1] - times[0]).toBeGreaterThanOrEqual(TICK_MS);
      expect(times[1] - times[0]).toBeLessThanOrEqual(TICK_MS + SLACK);
    }
  });

  test("the_periodic_ask_reconnects_nothing_sooner", async () => {
    const shown = Date.now();
    needsAuthIn(ctx.watch, "k1", ALPHA);
    await runUntil(shown + TICK_MS - 1_000);
    // The periodic asks went out, and none of them reconnected.
    expect(askCount()).toBeGreaterThanOrEqual(3);
    expect(reconnects).toEqual([]);

    await runUntil(shown + TICK_MS + SLACK);
    expect(reconnects).toHaveLength(1);
    const asked = askCount();
    await runUntil(reconnects[0].at + TICK_MS - 1_000);
    expect(askCount() - asked).toBeGreaterThanOrEqual(3);
    expect(reconnects).toHaveLength(1);
  });

  test("the_tick_stops_after_five_tries", async () => {
    needsAuthIn(ctx.watch, "k1", ALPHA);
    await run(20 * 60_000);
    expect(reconnects).toHaveLength(TICK_TRIES);

    // A focus starts the count again.
    focusWindow();
    await advance(500);
    expect(reconnects).toHaveLength(TICK_TRIES + 1);
    await run(TICK_MS + SLACK);
    expect(reconnects.length).toBeGreaterThanOrEqual(TICK_TRIES + 2);
  });

  test("one_spacing_across_causes", async () => {
    needsAuthIn(ctx.watch, "k1", ALPHA);
    const shown = Date.now();
    while (reconnects.length === 0 && Date.now() < shown + TICK_MS + SLACK) await advance(1_000);
    expect(reconnects).toHaveLength(1);
    const ticked = reconnects[0].at;

    // A focus 10 s after the periodic reconnect: nothing.
    await runUntil(ticked + 10_000);
    focusWindow();
    await advance(500);
    expect(reconnects).toHaveLength(1);

    // 31 s after it, the focus reconnects.
    await runUntil(ticked + 31_000);
    focusWindow();
    await advance(500);
    expect(reconnects).toHaveLength(2);
  });
});

describe("in a window that has not had the focus", () => {
  beforeEach(async () => {
    await begin(false);
  });

  test("only_the_focused_window_ticks", async () => {
    needsAuthIn(ctx.watch, "k1", ALPHA);
    await run(300_000);
    expect(askCount()).toBeGreaterThanOrEqual(5);
    expect(reconnects).toEqual([]);

    // Focused, it reconnects; once it is the last-focused window it ticks too.
    vi.mocked(document.hasFocus).mockReturnValue(true);
    focusWindow();
    await advance(500);
    expect(reconnects).toHaveLength(1);
    vi.mocked(document.hasFocus).mockReturnValue(false);
    blurWindow();
    await run(TICK_MS + SLACK);
    expect(reconnects.length).toBeGreaterThanOrEqual(2);
  });
});
