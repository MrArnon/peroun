import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  answerAfterReconnect,
  answers,
  firstAnswer,
  fresh,
  open,
  type Recheck,
  readyRows,
  SERVER,
  type Watch,
} from "./harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/extensions/api", async () => (await import("./harness")).sharedApiMock());
vi.mock("../../src/workspace/mcpRecheck", async (importOriginal) =>
  (await import("./harness")).singleRecheck(await importOriginal<Recheck>()),
);

const ALPHA = "/work/alpha";

let watch: Watch;

beforeEach(async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  ({ watch } = await fresh());
  open.set("k1", ALPHA);
  // An ask the asker may make stays unanswered, so only the test writes rows.
  answers.set("k1", new Promise(() => {}));
});

afterEach(() => {
  watch.dropSession("k1");
  vi.useRealTimers();
});

test("an_older_ready_frame_does_not_overwrite_an_answer", () => {
  const seen: number[] = [];
  const off = watch.subscribe(() => seen.push(watch.problems().length));

  vi.setSystemTime(10_000);
  watch.setFromReady("k1", ALPHA, readyRows("A"));
  expect(watch.problems()).toEqual([
    { name: SERVER, status: "failed", sessions: [{ key: "k1", cwd: ALPHA, error: null }] },
  ]);
  expect(seen.at(-1)).toBe(1);

  vi.setSystemTime(20_000);
  watch.setFromStatus("k1", ALPHA, answerAfterReconnect("A"));
  expect(watch.problems()).toEqual([]);
  expect(seen.at(-1)).toBe(0);

  // A frame from before the answer leaves the answer's rows.
  vi.setSystemTime(15_000);
  watch.setFromReady("k1", ALPHA, readyRows("A"));
  expect(watch.problems()).toEqual([]);

  // A frame after it carries the status of its moment.
  vi.setSystemTime(25_000);
  watch.setFromReady("k1", ALPHA, readyRows("A"));
  expect(watch.problems().map((p) => p.name)).toEqual([SERVER]);

  // An answer always replaces the session's rows.
  vi.setSystemTime(30_000);
  watch.setFromStatus("k1", ALPHA, firstAnswer("A"));
  expect(watch.problems()).toEqual([
    {
      name: SERVER,
      status: "failed",
      sessions: [{ key: "k1", cwd: ALPHA, error: "Connection closed" }],
    },
  ]);

  off();
  const count = seen.length;
  watch.dropSession("k1");
  expect(seen).toHaveLength(count);
  expect(watch.problems()).toEqual([]);
});
