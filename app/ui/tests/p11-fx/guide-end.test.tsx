import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ACCOUNT_STATUS_POLL_MS } from "../../src/releaseLimits";
import { TerminalOpener } from "../../src/workspace/terminalOpener";
import { chooseWhere } from "../helpers/chooser";
import { emit, LOGIN_ID, status } from "../p10-account/helpers";
import {
  account,
  choose,
  click,
  flush,
  fresh,
  guide,
  opener,
  PTY,
  ptyExited,
  resetAll,
  signInButton,
  tab,
  waitText,
} from "../p11-sign-in/harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p10-account/helpers")).accountApiMock(),
);

const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

const fromFallback = async () => {
  const onSignedIn = vi.fn();
  render(
    <TerminalOpener.Provider value={opener}>
      <AccountSignIn connection={fresh()} place="row" onSignedIn={onSignedIn} />
    </TerminalOpener.Provider>,
  );
  await waitText("Not signed in");
  await click(signInButton() as HTMLElement);
  await chooseWhere();
  await screen.findByRole("dialog");
  await choose();
  await emit({ loginId: LOGIN_ID, phase: "fallback", ptyId: PTY });
  await waitFor(() => expect(guide()).not.toBeNull());
  await flush();
  return onSignedIn;
};

const poll = async () => {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ACCOUNT_STATUS_POLL_MS + 100);
  });
  await flush();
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

// The guide's own status can read signed in before the core's does; the core ends the tab's
// waiting login only inside a tab-state call, so one more follows before the guide closes.
test("signed_in_while_the_tab_waits_asks_the_tab_state_once_more_first", async () => {
  const onSignedIn = await fromFallback();
  account.accountSignInTabState.mockResolvedValue(tab({ atPrompt: true }));
  account.accountAuthStatus.mockResolvedValue(status("signedIn", "subscription"));
  const statusAt = account.accountAuthStatus.mock.calls.length;
  const statesAt = account.accountSignInTabState.mock.calls.length;
  await poll();
  await waitFor(() => expect(guide()).toBeNull());
  await waitFor(() => expect(onSignedIn).toHaveBeenCalledTimes(1));

  const states = account.accountSignInTabState.mock.invocationCallOrder.slice(statesAt);
  expect(states).toHaveLength(2);
  expect(account.accountSignInTabState).toHaveBeenLastCalledWith(PTY);
  const signedInAsk = account.accountAuthStatus.mock.invocationCallOrder[statusAt];
  expect(states[1]).toBeGreaterThan(signedInAsk);
  expect(states[1]).toBeLessThan(onSignedIn.mock.invocationCallOrder[0]);
  // After the hand-over the tab is followed until it ends; it answers ended from here on.
  account.accountSignInTabState.mockResolvedValue(tab({ ended: true, code: 0, atPrompt: false }));
  await poll();
  await poll();
  expect(account.accountSignInTabState.mock.calls.length).toBe(statesAt + 3);
});

test("an_ended_tab_needs_no_last_tab_state", async () => {
  const onSignedIn = await fromFallback();
  account.accountAuthStatus.mockResolvedValue(status("signedIn", "subscription"));
  account.accountSignInTabState.mockResolvedValue(tab({ ended: true, code: 0, atPrompt: false }));
  const statesAt = account.accountSignInTabState.mock.calls.length;
  await ptyExited(PTY, 0);
  await waitFor(() => expect(guide()).toBeNull());
  await waitFor(() => expect(onSignedIn).toHaveBeenCalledTimes(1));
  expect(account.accountSignInTabState.mock.calls.length).toBe(statesAt + 1);
});
