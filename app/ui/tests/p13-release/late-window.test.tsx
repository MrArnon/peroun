import { act, cleanup, render, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ACCOUNT_STATUS_POLL_MS } from "../../src/releaseLimits";
import { TerminalOpener } from "../../src/workspace/terminalOpener";
import { chooseWhere } from "../helpers/chooser";
import {
  account,
  click,
  codeSpans,
  dialog,
  flush,
  fresh,
  guide,
  openCodePart,
  opener,
  PRINTED,
  PRINTED_2,
  PTY,
  resetAll,
  signInButton,
  T,
  TAB_TITLE,
  tab,
  waitText,
} from "../p11-sign-in/harness";
import { mocks } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () => {
  const h = await import("../p10-account/helpers");
  const w = await import("../workspace/helpers");
  return {
    ...h.accountApiMock(),
    accountSignInUrl: (...args: unknown[]) => w.mocks.accountSignInUrl?.(...args),
  };
});

const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

const LOGIN = "login-fake-second-window";

const row = () =>
  render(
    <TerminalOpener.Provider value={opener}>
      <AccountSignIn connection={fresh()} place="row" />
    </TerminalOpener.Provider>,
  );

beforeEach(() => {
  resetAll();
  mocks.accountSignInUrl = vi.fn().mockResolvedValue(PRINTED);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

test("a_late_window_gets_the_url", async () => {
  // The native login already printed its address before this window listened.
  account.accountSignInChoices.mockResolvedValue([{ id: "plain", label: "Sign in" }]);
  account.accountSignIn.mockResolvedValue({ loginId: LOGIN });
  row();
  await waitText("Not signed in");
  await click(signInButton() as HTMLElement);
  await chooseWhere();
  await waitText(T.waiting, dialog());
  await waitFor(() => expect(mocks.accountSignInUrl).toHaveBeenCalledWith(LOGIN));
  await openCodePart();
  await waitText(T.step4, dialog());
  await waitFor(() => expect(codeSpans(dialog())).toContain(PRINTED));
  cleanup();

  // A terminal sign-in keeps its tab's own address and never asks for the native one.
  vi.useFakeTimers({
    shouldAdvanceTime: true,
    toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "Date"],
  });
  mocks.accountSignInUrl = vi.fn().mockResolvedValue(PRINTED_2);
  account.accountSignInTabState.mockResolvedValue(tab({ address: PRINTED }));
  account.accountSignInChoices.mockResolvedValue([]);
  account.accountSignInTerminal.mockResolvedValue({ ptyId: PTY, title: TAB_TITLE, login: true });
  row();
  await waitText("Not signed in");
  await click(signInButton() as HTMLElement);
  await chooseWhere();
  await waitFor(() => expect(guide()).not.toBeNull());
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ACCOUNT_STATUS_POLL_MS + 100);
  });
  await flush();
  const region = guide() as HTMLElement;
  await waitFor(() => expect(codeSpans(region)).toContain(PRINTED));
  expect(within(region).queryByText(PRINTED_2)).toBeNull();
  expect(mocks.accountSignInUrl).not.toHaveBeenCalled();
});
