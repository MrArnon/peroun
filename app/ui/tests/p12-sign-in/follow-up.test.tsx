import { cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { status } from "../p10-account/helpers";
import { account, flush, guide, resetAll, type TabState } from "../p11-sign-in/harness";
import {
  advance,
  freshPty,
  KEEP_MS,
  notSignedIn,
  openGuide,
  recordTabState,
  STEP_MS,
  signInNow,
  startAgain,
  tab,
  waitingTab,
} from "./harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p10-account/helpers")).accountApiMock(),
);

const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

// Calls within this long of the signed-in read are the guide's own (the `Promise.all` and `last`).
const OWN_MS = 2_500;

type Answer = (at: number, signedAt: number | null) => Promise<TabState>;

// Opens a guide on its own tab; its next status reads signed in, so it hands the tab over.
const handOver = async (answer: Answer = () => waitingTab(), ptyId: string = freshPty()) => {
  const signed: { at: number | null } = { at: null };
  const times = recordTabState((at) => answer(at, signed.at));
  await openGuide(AccountSignIn, ptyId);
  const seen = signInNow();
  await advance(STEP_MS + 100);
  await waitFor(() => expect(guide()).toBeNull());
  await flush();
  expect(seen.at).not.toBeNull();
  const at = seen.at as number;
  signed.at = at;
  const after = () => times.filter((t) => t >= at + OWN_MS).map((t) => t - at);
  const advanceTo = (offset: number) => advance(Math.max(0, at + offset - Date.now()));
  return { at, ptyId, times, after, advanceTo };
};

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

test("the_follow_up_asks_until_the_tab_ends", async () => {
  let ended = false;
  const { after, advanceTo, ptyId } = await handOver(() =>
    Promise.resolve(ended ? tab({ ended: true, code: 0, atPrompt: false }) : tab()),
  );
  expect(after()).toEqual([]);
  await advanceTo(STEP_MS - 300);
  expect(after()).toEqual([]);
  await advanceTo(STEP_MS + 500);
  expect(after()).toHaveLength(1);
  expect(account.accountSignInTabState).toHaveBeenLastCalledWith(ptyId);
  await advanceTo(2 * STEP_MS + 500);
  expect(after()).toHaveLength(2);
  ended = true;
  await advanceTo(3 * STEP_MS + 500);
  expect(after()).toHaveLength(3);
  await advanceTo(3 * STEP_MS + 500 + 20_000);
  expect(after()).toHaveLength(3);
});

test("the_follow_up_stops_after_a_minute", async () => {
  const { after, advanceTo, ptyId } = await handOver();
  await advanceTo(65_000);
  const calls = after();
  expect(calls.length).toBeLessThanOrEqual(12);
  expect(calls.length).toBeGreaterThanOrEqual(11);
  expect(calls[0]).toBeGreaterThanOrEqual(STEP_MS - 50);
  expect(calls[0]).toBeLessThan(STEP_MS + 1_000);
  for (const t of calls) expect(t).toBeLessThanOrEqual(KEEP_MS + 1_000);
  expect(account.accountSignInTabState).toHaveBeenLastCalledWith(ptyId);
  await advanceTo(65_000 + 30_000);
  expect(after()).toHaveLength(calls.length);
});

test("the_follow_up_stops_on_a_rejection", async () => {
  const { after, advanceTo } = await handOver((at, signedAt) =>
    signedAt !== null && at >= signedAt + OWN_MS
      ? Promise.reject("Fake tab state failure 0000")
      : waitingTab(),
  );
  await advanceTo(STEP_MS + 500);
  expect(after()).toHaveLength(1);
  await advanceTo(STEP_MS + 500 + 30_000);
  expect(after()).toHaveLength(1);
});

test("the_follow_up_outlives_the_guide", async () => {
  const { after, advanceTo, ptyId } = await handOver();
  cleanup();
  expect(guide()).toBeNull();
  await advanceTo(3 * STEP_MS + 500);
  expect(after()).toHaveLength(3);
  expect(account.accountSignInTabState).toHaveBeenLastCalledWith(ptyId);
});

test("one_follow_up_per_tab", async () => {
  const first = await handOver();
  cleanup();
  notSignedIn();
  await openGuide(AccountSignIn, first.ptyId);
  const again = signInNow();
  await advance(STEP_MS + 100);
  await waitFor(() => expect(guide()).toBeNull());
  await flush();
  expect(again.at).not.toBeNull();
  await advance(OWN_MS);
  for (let step = 0; step < 3; step += 1) {
    const before = account.accountSignInTabState.mock.calls.length;
    await advance(STEP_MS);
    expect(account.accountSignInTabState.mock.calls.length - before).toBe(1);
  }
  for (const call of account.accountSignInTabState.mock.calls) expect(call).toEqual([first.ptyId]);
});

test("start_again_is_disabled_once_signed_in", async () => {
  let armed = false;
  let lastAsked = false;
  let release = () => {};
  const last = new Promise<TabState>((resolve) => {
    release = () => resolve(tab());
  });
  recordTabState(() => {
    if (!armed) return waitingTab();
    lastAsked = true;
    return last;
  });
  const { region } = await openGuide(AccountSignIn);
  expect(startAgain(region())).toBeEnabled();

  // Calls made with the signed-in status share its tick; the one after it is the guide's `last`.
  account.accountAuthStatus.mockImplementation(async () => {
    queueMicrotask(() => {
      armed = true;
    });
    return status("signedIn", "subscription");
  });
  await advance(STEP_MS + 100);
  await waitFor(() => expect(lastAsked).toBe(true));
  expect(guide()).not.toBeNull();
  expect(startAgain(region())).toBeDisabled();

  release();
  await waitFor(() => expect(guide()).toBeNull());
});
