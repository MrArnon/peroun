import { cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { flush, guide, resetAll, type TabState } from "../p11-sign-in/harness";
import {
  advance,
  freshPty,
  KEEP_MS,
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

const OWN_MS = 2_500;
const SLOW_MS = 3_000;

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

test("slow_answers_do_not_carry_the_follow_up_past_a_minute", async () => {
  const signed: { at: number | null } = { at: null };
  const times = recordTabState((at) =>
    signed.at !== null && at >= signed.at + OWN_MS
      ? new Promise<TabState>((resolve) =>
          setTimeout(() => void waitingTab().then(resolve), SLOW_MS),
        )
      : waitingTab(),
  );
  await openGuide(AccountSignIn, freshPty());
  const seen = signInNow();
  await advance(STEP_MS + 100);
  await waitFor(() => expect(guide()).toBeNull());
  await flush();
  const at = seen.at as number;
  signed.at = at;
  const after = () => times.filter((t) => t >= at + OWN_MS).map((t) => t - at);
  await advance(at + 2 * KEEP_MS - Date.now());
  const calls = after();
  expect(calls.length).toBeGreaterThanOrEqual(5);
  for (const t of calls) expect(t).toBeLessThanOrEqual(KEEP_MS + 500);
});
