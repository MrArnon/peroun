import { cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { account, flush, guide, resetAll } from "../p11-sign-in/harness";
import {
  advance,
  freshPty,
  KEEP_MS,
  openGuide,
  recordTabState,
  STEP_MS,
  signInNow,
  waitingTab,
} from "../p12-sign-in/harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p10-account/helpers")).accountApiMock(),
);

const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

// Calls within this long of the signed-in read are the guide's own (the `Promise.all` and `last`).
const OWN_MS = 2_500;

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

test("the_guide_still_keeps_its_tab_sixty_seconds", async () => {
  const times = recordTabState(() => waitingTab());
  const ptyId = freshPty();
  await openGuide(AccountSignIn, ptyId);
  const seen = signInNow();
  await advance(STEP_MS + 100);
  await waitFor(() => expect(guide()).toBeNull());
  await flush();
  expect(seen.at).not.toBeNull();
  const at = seen.at as number;
  const after = () => times.filter((t) => t >= at + OWN_MS).map((t) => t - at);

  await advance(Math.max(0, at + 65_000 - Date.now()));
  const calls = after();
  expect(calls.length).toBeGreaterThanOrEqual(11);
  expect(calls.length).toBeLessThanOrEqual(12);
  expect(calls[0]).toBeGreaterThanOrEqual(STEP_MS - 50);
  expect(Math.max(...calls)).toBeGreaterThanOrEqual(KEEP_MS - STEP_MS - 1_000);
  for (const t of calls) expect(t).toBeLessThanOrEqual(KEEP_MS + 1_000);
  expect(account.accountSignInTabState).toHaveBeenLastCalledWith(ptyId);

  await advance(Math.max(0, at + 95_000 - Date.now()));
  expect(after()).toHaveLength(calls.length);
});
