import { cleanup, render, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { TerminalOpener } from "../../src/workspace/terminalOpener";
import { chooseWhere } from "../helpers/chooser";
import {
  account,
  click,
  fresh,
  guide,
  PTY,
  PTY_2,
  ptyExited,
  resetAll,
  signInButton,
  TAB_TITLE,
  tab,
  waitText,
} from "../p11-sign-in/harness";
import { mocks } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p10-account/helpers")).accountApiMock(),
);

const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;
const opener = { open: vi.fn(), focus: vi.fn(), close: vi.fn() };

const fromTerminal = async () => {
  account.accountSignInChoices.mockResolvedValue([]);
  render(
    <TerminalOpener.Provider value={opener}>
      <AccountSignIn connection={fresh()} place="row" />
    </TerminalOpener.Provider>,
  );
  await waitText("Not signed in");
  await click(signInButton() as HTMLElement);
  await chooseWhere();
  await waitFor(() => expect(guide()).not.toBeNull());
  await waitFor(() => expect(opener.open).toHaveBeenCalledWith(PTY, TAB_TITLE));
};

const startAgain = async () => {
  account.accountSignInTerminal.mockResolvedValue({ ptyId: PTY_2, title: TAB_TITLE, login: true });
  account.accountSignInTabState.mockResolvedValue(tab());
  await click(within(guide() as HTMLElement).getByRole("button", { name: "Start again" }));
  await waitFor(() => expect(opener.open).toHaveBeenCalledWith(PTY_2, TAB_TITLE));
  await waitFor(() => expect(opener.close).toHaveBeenCalledWith(PTY));
  expect(opener.close).toHaveBeenCalledTimes(1);
  const opened = opener.open.mock.invocationCallOrder.at(-1) as number;
  expect(opener.close.mock.invocationCallOrder[0]).toBeGreaterThan(opened);
  expect(opener.close).not.toHaveBeenCalledWith(PTY_2);
};

beforeEach(() => {
  resetAll();
  opener.open.mockReset();
  opener.focus.mockReset();
  opener.close.mockReset();
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("start_again_closes_the_ended_tab_once_the_new_one_opens", async () => {
  await fromTerminal();
  account.accountSignInTabState.mockResolvedValue(tab({ ended: true, code: 1, atPrompt: false }));
  await ptyExited(PTY, 1);
  await startAgain();
});

test("start_again_on_a_live_tab_ends_it_and_closes_its_tab", async () => {
  await fromTerminal();
  await startAgain();
  expect(mocks.ptyClose).toHaveBeenCalledWith(PTY);
});
