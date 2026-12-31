import { cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { flush, guide, resetAll, type TabState } from "../p11-sign-in/harness";
import {
  advance,
  freshPty,
  openGuide,
  recordTabState,
  STEP_MS,
  signInNow,
  waitingTab,
} from "./harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p10-account/helpers")).accountApiMock(),
);

const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

const LAST_MS = 8_000;

beforeEach(() => {
  vi.useFakeTimers({
    shouldAdvanceTime: true,
    toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "Date"],
  });
  resetAll();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

test("the_follow_up_starts_after_the_guides_last_call", async () => {
  let seen: { at: number | null } = { at: null };
  let since = 0;
  const times = recordTabState(() => {
    if (seen.at === null) return waitingTab();
    since += 1;
    return since === 2
      ? new Promise<TabState>((resolve) =>
          setTimeout(() => void waitingTab().then(resolve), LAST_MS),
        )
      : waitingTab();
  });
  await openGuide(AccountSignIn, freshPty());
  seen = signInNow();
  await advance(STEP_MS + 100);
  const at = () => seen.at as number;
  await advance(LAST_MS + 1_000);
  await waitFor(() => expect(guide()).toBeNull());
  await flush();
  await advance(STEP_MS);
  const after = times.filter((t) => t >= at()).map((t) => t - at());
  expect(after.length).toBeGreaterThanOrEqual(3);
  expect(after[2]).toBeGreaterThanOrEqual(LAST_MS);
});
