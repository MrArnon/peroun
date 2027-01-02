import { cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { useActivityReport } from "../../src/workspace/activityReport";
import { setContinues } from "../../src/workspace/continuesList";
import { initialWorkspace } from "../../src/workspace/store";
import { mocks, resetApi } from "../workspace/helpers";
import { installPowerMocks } from "./power";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const state = initialWorkspace();

function Host() {
  useActivityReport(state, (key) => `Fake ${key}`);
  return null;
}

beforeEach(() => {
  resetApi();
  installPowerMocks();
  setContinues([]);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("the_first_report_waits_no_negative_delay", async () => {
  const timers = vi.spyOn(window, "setTimeout");
  render(<Host />);
  await waitFor(() => expect(mocks.activityReport).toHaveBeenCalledTimes(1));
  const delays = timers.mock.calls.map(([, ms]) => ms ?? 0);
  expect(delays.length).toBeGreaterThan(0);
  for (const ms of delays) expect(ms).toBeGreaterThanOrEqual(0);
});
