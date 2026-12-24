import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { type JobOutcome, type Jobs, useJobs } from "../../../src/extensions/parts/jobs";
import { Toasts } from "../../../src/extensions/parts/Toasts";
import { emitJob, extListeners, extMocks, type JobEventPayload, resetExtApi } from "./helpers";

vi.mock("../../../src/extensions/api", async () => (await import("./helpers")).createExtApiMock());

let jobs: Jobs | null = null;

function Harness() {
  const all = useJobs();
  jobs = all;
  return <Toasts toasts={all.toasts} />;
}

const current = (): Jobs => {
  if (!jobs) throw new Error("harness not rendered");
  return jobs;
};

const event = (
  jobId: string,
  state: JobEventPayload["state"],
  extra: Partial<JobEventPayload> = {},
): JobEventPayload => ({
  jobId,
  kind: "pluginAction",
  state,
  result: null,
  error: null,
  ...extra,
});

const flush = () => act(async () => {});

const inStatusRegion = (text: string) => {
  const found = screen.getAllByText(text);
  expect(found.length).toBeGreaterThan(0);
  for (const el of found) expect(el.closest("[role='status']")).not.toBeNull();
};

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  resetExtApi();
  jobs = null;
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

test("job_toast_announces_result", async () => {
  const view = render(<Harness />);
  expect(extMocks.onExtJob).toHaveBeenCalledTimes(1);
  expect(extListeners.job).toHaveLength(1);

  const timeout = { code: "timeout", message: "Timed out after 30 seconds" };
  const failed: { outcome?: JobOutcome<unknown> } = {};
  await act(async () => {
    current()
      .run(() => Promise.resolve("job-1"))
      .then((o) => {
        failed.outcome = o;
      });
  });
  await flush();
  act(() => {
    emitJob(event("job-1", "queued"));
    emitJob(event("job-1", "running"));
    emitJob(event("job-2", "failed", { error: { code: "failed", message: "Other job" } }));
  });
  await flush();
  expect(failed.outcome).toBeUndefined();

  act(() => emitJob(event("job-1", "failed", { error: timeout })));
  await flush();
  expect(failed.outcome).toEqual({ ok: false, error: timeout });
  if (failed.outcome && !failed.outcome.ok) {
    const message = failed.outcome.error.message;
    act(() => current().toast(message, "error"));
  }
  inStatusRegion("Timed out after 30 seconds");

  const invalid = { code: "invalidInput", message: "Choose a folder for this scope" };
  const refused: { outcome?: JobOutcome<unknown> } = {};
  await act(async () => {
    refused.outcome = await current().run(() => Promise.reject(invalid));
  });
  expect(refused.outcome).toEqual({ ok: false, error: invalid });
  if (refused.outcome && !refused.outcome.ok) {
    const message = refused.outcome.error.message;
    act(() => current().toast(message, "error"));
  }
  inStatusRegion("Choose a folder for this scope");

  const done: { outcome?: JobOutcome<{ message: string }> } = {};
  await act(async () => {
    current()
      .run<{ message: string }>(() => Promise.resolve("job-3"))
      .then((o) => {
        done.outcome = o;
      });
  });
  await flush();
  act(() => emitJob(event("job-3", "done", { result: { message: "Installed tracker" } })));
  await flush();
  expect(done.outcome).toEqual({ ok: true, result: { message: "Installed tracker" } });
  act(() => current().toast("Installed tracker"));
  inStatusRegion("Installed tracker");

  view.rerender(<Harness />);
  expect(extMocks.onExtJob).toHaveBeenCalledTimes(1);

  await act(async () => {
    await vi.advanceTimersByTimeAsync(6_100);
  });
  expect(screen.queryByText("Installed tracker")).not.toBeInTheDocument();
  await act(async () => {
    await vi.advanceTimersByTimeAsync(60_000);
  });
  inStatusRegion("Timed out after 30 seconds");
  inStatusRegion("Choose a folder for this scope");
});
