import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { advance, answers, askedKeys, askMocks, FAKE_CLOCK, open, row, SERVER } from "./harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/extensions/api", async () => (await import("./harness")).sharedApiMock());

type Watch = typeof import("../../src/workspace/mcpWatch");
type Recheck = typeof import("../../src/workspace/mcpRecheck");

const ALPHA = "/work/alpha";
const BETA = "/work/beta";
const OTHER = "other-server";

let watch: Watch;
let recheck: Recheck;

beforeEach(async () => {
  vi.useFakeTimers(FAKE_CLOCK);
  vi.resetModules();
  await import("../../src/api");
  await import("../../src/extensions/api");
  askMocks();
  watch = await import("../../src/workspace/mcpWatch");
  recheck = await import("../../src/workspace/mcpRecheck");
});

afterEach(() => {
  recheck.startRecheck().stop();
  for (const key of ["k1", "k2", "k3"]) watch.dropSession(key);
  vi.useRealTimers();
});

const failedIn = (key: string, cwd: string, name = SERVER) => {
  open.set(key, cwd);
  answers.set(key, [row(name, "failed")]);
  watch.setFromReady(key, cwd, [row(name, "failed")]);
};

test("a_server_failed_in_any_session_reads_failed", () => {
  watch.setFromReady("k1", ALPHA, [row(SERVER, "needs-auth")]);
  watch.setFromReady("k2", BETA, [row(SERVER, "failed")]);
  expect(watch.problems()).toEqual([
    {
      name: SERVER,
      status: "failed",
      sessions: [
        { key: "k1", cwd: ALPHA, error: null },
        { key: "k2", cwd: BETA, error: null },
      ],
    },
  ]);
});

test("the_same_answer_written_twice_notifies_once", () => {
  let seen = 0;
  const off = watch.subscribe(() => {
    seen += 1;
  });
  const rows = [row(SERVER, "failed")];
  watch.setFromStatus("k1", ALPHA, rows);
  watch.setFromStatus("k1", "", rows);
  expect(seen).toBe(1);
  expect(watch.problems()[0].sessions[0].cwd).toBe(ALPHA);
  off();
});

test("a_stopped_asker_starts_again_with_the_next_problem", async () => {
  failedIn("k1", ALPHA);
  await advance(0);
  expect(watch.request.ask).toBeTypeOf("function");
  recheck.startRecheck().stop();
  expect(watch.request.ask).toBeUndefined();

  watch.dropSession("k1");
  failedIn("k2", BETA);
  await advance(0);
  expect(watch.request.ask).toBeTypeOf("function");
  const before = askedKeys().length;
  await advance(3_000);
  expect(askedKeys(before)).toEqual(["k2"]);
});

test("a_reconnect_asks_each_session_once", async () => {
  failedIn("k1", ALPHA);
  failedIn("k2", BETA);
  failedIn("k3", "/work/gamma", OTHER);
  await advance(0);
  const before = askedKeys().length;
  await recheck.reconnectEverywhere(SERVER);
  await advance(0);
  expect(askedKeys(before).sort()).toEqual(["k1", "k2", "k3"]);
});

test("stopping_a_stale_handle_leaves_the_live_asker", async () => {
  failedIn("k1", ALPHA);
  await advance(0);
  const stale = recheck.startRecheck();
  stale.stop();
  const live = recheck.startRecheck();
  const listener = watch.request.ask;
  expect(listener).toBeTypeOf("function");
  stale.stop();
  expect(watch.request.ask).toBe(listener);
  expect(recheck.startRecheck()).toBe(live);
});
