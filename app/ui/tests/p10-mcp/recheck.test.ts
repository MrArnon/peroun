import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  advance,
  answerAfterReconnect,
  answers,
  askCount,
  askedKeys,
  ERROR_LINE,
  FAKE_CLOCK,
  firstAnswer,
  fresh,
  open,
  type Recheck,
  readyRows,
  row,
  SERVER,
  type Watch,
} from "./harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/extensions/api", async () => (await import("./harness")).sharedApiMock());
vi.mock("../../src/workspace/mcpRecheck", async (importOriginal) =>
  (await import("./harness")).singleRecheck(await importOriginal<Recheck>()),
);

const ALPHA = "/work/alpha";
const BETA = "/work/beta";
const GAMMA = "/work/gamma";

let watch: Watch;
let recheck: Recheck;
let handle: { recheckAll(): void; stop(): void } | null = null;

beforeEach(async () => {
  vi.useFakeTimers(FAKE_CLOCK);
  ({ watch, recheck } = await fresh());
});

afterEach(() => {
  handle?.stop();
  handle = null;
  vi.useRealTimers();
});

const start = () => {
  handle = recheck.startRecheck();
  return handle;
};

const failedIn = (key: string, cwd: string) => {
  open.set(key, cwd);
  answers.set(key, firstAnswer("A"));
  watch.setFromReady(key, cwd, readyRows("A"));
};

test("ready_frames_are_asked_again_after_three_seconds", async () => {
  start();
  failedIn("k1", ALPHA);
  open.set("k2", BETA);
  answers.set("k2", [row("notes-server", "connected")]);
  watch.setFromReady("k2", BETA, [row("notes-server", "connected")]);

  await advance(2_999);
  expect(askedKeys()).not.toContain("k1");
  await advance(1);
  expect(askedKeys().filter((k) => k === "k1")).toHaveLength(1);
  expect(askedKeys()).not.toContain("k2");

  // A later frame is asked again on its own clock.
  await advance(7_000);
  const before = askCount();
  watch.setFromReady("k1", ALPHA, readyRows("A"));
  await advance(2_999);
  expect(askedKeys(before)).not.toContain("k1");
  await advance(1);
  expect(askedKeys(before)).toContain("k1");
  expect(askedKeys()).not.toContain("k2");
});

test("problems_are_asked_every_thirty_seconds_and_stop", async () => {
  start();
  failedIn("k1", ALPHA);
  open.set("k2", BETA);
  watch.setFromReady("k2", BETA, [row("notes-server", "connected")]);
  const asksOfK1 = () => askedKeys().filter((k) => k === "k1").length;

  await advance(3_000);
  expect(asksOfK1()).toBe(1);
  await advance(30_000);
  expect(asksOfK1()).toBeGreaterThanOrEqual(2);
  await advance(30_000);
  expect(asksOfK1()).toBeGreaterThanOrEqual(3);
  expect(asksOfK1()).toBeLessThanOrEqual(4);
  expect(askedKeys()).not.toContain("k2");

  answers.set("k1", answerAfterReconnect("A"));
  await advance(30_000);
  expect(watch.problems()).toEqual([]);
  const settled = askCount();
  await advance(120_000);
  expect(askCount()).toBe(settled);
});

test("asks_are_capped_at_eight_sessions", async () => {
  // Eight sessions: one ask reaches all of them.
  const eight = start();
  for (let i = 1; i <= 8; i++) failedIn(`k${i}`, `/work/s${i}`);
  eight.recheckAll();
  await advance(500);
  expect(new Set(askedKeys()).size).toBe(8);
  expect(askCount()).toBe(8);
  handle?.stop();
  handle = null;

  // Nine: eight, then the one left out is first in the next ask.
  vi.useRealTimers();
  vi.useFakeTimers(FAKE_CLOCK);
  ({ watch, recheck } = await fresh());
  const nine = start();
  for (let i = 1; i <= 9; i++) failedIn(`k${i}`, `/work/s${i}`);
  nine.recheckAll();
  await advance(500);
  const first = askedKeys();
  expect(first).toHaveLength(8);
  expect(new Set(first).size).toBe(8);
  const left = [...open.keys()].filter((k) => !first.includes(k));
  expect(left).toHaveLength(1);

  nine.recheckAll();
  await advance(500);
  const second = askedKeys(first.length);
  expect(second.length).toBeGreaterThan(0);
  expect(second.length).toBeLessThanOrEqual(8);
  expect(second).toContain(left[0]);
});

test("a_reconnect_asks_every_problem_session", async () => {
  const asker = start();
  failedIn("kA", ALPHA);
  failedIn("kB", BETA);
  open.set("kC", GAMMA);
  answers.set("kC", [row("notes-server", "connected")]);
  watch.setFromReady("kC", GAMMA, [row("notes-server", "connected")]);
  await advance(3_000);

  // The owner reconnected the server in A; B still has it failed.
  answers.set("kA", answerAfterReconnect("A"));
  answers.set("kB", answerAfterReconnect("B"));
  const before = askCount();
  asker.recheckAll();
  await advance(500);
  const asked = askedKeys(before);
  expect(asked).toContain("kA");
  expect(asked).toContain("kB");
  expect(asked).not.toContain("kC");
  expect(watch.problems()).toEqual([
    { name: SERVER, status: "failed", sessions: [{ key: "kB", cwd: BETA, error: ERROR_LINE }] },
  ]);
});

test("focus_asks_again", async () => {
  start();
  failedIn("k1", ALPHA);
  open.set("k2", BETA);
  watch.setFromReady("k2", BETA, [row("notes-server", "connected")]);
  await advance(3_000);

  const before = askCount();
  window.dispatchEvent(new Event("focus"));
  await advance(500);
  expect(askedKeys(before)).toContain("k1");
  expect(askedKeys(before)).not.toContain("k2");

  handle?.stop();
  handle = null;
  const stopped = askCount();
  window.dispatchEvent(new Event("focus"));
  await advance(500);
  expect(askCount()).toBe(stopped);
});

test("a_gone_session_clears_its_rows", async () => {
  start();
  failedIn("k1", ALPHA);
  failedIn("k2", BETA);
  expect(
    watch
      .problems()[0]
      ?.sessions.map((s) => s.key)
      .sort(),
  ).toEqual(["k1", "k2"]);

  // k1 went away without a close the page saw: agentList() no longer holds it.
  open.delete("k1");
  await advance(3_000 + 30_000 + 500);
  expect(watch.problems()).toEqual([
    { name: SERVER, status: "failed", sessions: [{ key: "k2", cwd: BETA, error: ERROR_LINE }] },
  ]);

  // A closed session's rows go at once.
  watch.dropSession("k2");
  expect(watch.problems()).toEqual([]);
});
