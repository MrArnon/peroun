import { act, cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { type JobOutcome, type Jobs, useJobs } from "../../../src/extensions/parts/jobs";
import { emitJob, type JobEventPayload, resetExtApi } from "./helpers";

vi.mock("../../../src/extensions/api", async () => (await import("./helpers")).createExtApiMock());

let jobs: Jobs | null = null;

function Harness() {
  jobs = useJobs();
  return null;
}

const current = (): Jobs => {
  if (!jobs) throw new Error("harness not rendered");
  return jobs;
};

const done = (jobId: string, result: unknown = { servers: [] }): JobEventPayload => ({
  jobId,
  kind: "mcpList",
  state: "done",
  result,
  error: null,
});

const flush = () => act(async () => {});

const started = (start: () => Promise<string>) => {
  const seen: { outcome?: JobOutcome<unknown> } = {};
  void current()
    .run(start)
    .then((o) => {
      seen.outcome = o;
    });
  return seen;
};

const later = () => {
  let give: (id: string) => void = () => {};
  const promise = new Promise<string>((r) => {
    give = r;
  });
  return { start: () => promise, give };
};

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  resetExtApi();
  jobs = null;
  render(<Harness />);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

test("two callers waiting on one coalesced id both settle", async () => {
  const first = started(() => Promise.resolve("job-1"));
  const second = started(() => Promise.resolve("job-1"));
  await flush();
  act(() => emitJob(done("job-1", "list")));
  await flush();
  expect(first.outcome).toEqual({ ok: true, result: "list" });
  expect(second.outcome).toEqual({ ok: true, result: "list" });
});

test("a caller handed an id that already ended gets its result", async () => {
  const early = later();
  const late = later();
  const first = started(early.start);
  const second = started(late.start);
  act(() => emitJob(done("job-2", "early")));
  await act(async () => early.give("job-2"));
  await act(async () => late.give("job-2"));
  expect(first.outcome).toEqual({ ok: true, result: "early" });
  expect(second.outcome).toEqual({ ok: true, result: "early" });

  const waited = started(() => Promise.resolve("job-3"));
  await flush();
  act(() => emitJob(done("job-3", "waited")));
  await flush();
  expect(waited.outcome).toEqual({ ok: true, result: "waited" });
  const after = started(() => Promise.resolve("job-3"));
  await flush();
  expect(after.outcome).toEqual({ ok: true, result: "waited" });
});

test("a fast job's result survives a burst of other results", async () => {
  const fast = later();
  const seen = started(fast.start);
  act(() => {
    emitJob(done("job-fast", "fast"));
    for (let i = 0; i < 120; i++) emitJob(done(`job-burst-${i}`));
  });
  await act(async () => fast.give("job-fast"));
  expect(seen.outcome).toEqual({ ok: true, result: "fast" });
});
