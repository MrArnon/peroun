import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { TerminalOpener } from "../../src/workspace/terminalOpener";
import { chooseWhere } from "../helpers/chooser";
import { emit, LOGIN_ID } from "../p10-account/helpers";
import {
  account,
  CHOICES,
  CODE,
  choose,
  click,
  dialog,
  field,
  flush,
  fresh,
  openCodePart,
  opener,
  PRINTED,
  pageText,
  pressEnter,
  resetAll,
  signInButton,
  T,
  type,
  waitText,
} from "../p11-sign-in/harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p10-account/helpers")).accountApiMock(),
);

const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

const atTheCode = async () => {
  const connection = fresh();
  render(
    <TerminalOpener.Provider value={opener}>
      <AccountSignIn connection={connection} place="row" />
    </TerminalOpener.Provider>,
  );
  await waitFor(() => expect(signInButton()).not.toBeNull());
  await click(signInButton() as HTMLElement);
  await chooseWhere();
  await screen.findByRole("dialog");
  await choose();
  await waitText(T.waiting, dialog());
  await emit({ loginId: LOGIN_ID, phase: "url", url: PRINTED });
  await openCodePart();
  return { connection, input: field(dialog()) as HTMLInputElement };
};

beforeEach(() => resetAll());
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

// The core reports a refused code, then the run's failed end, for the same login.
test("a_refused_code_keeps_start_again_after_the_runs_failed_end", async () => {
  account.accountSignIn
    .mockResolvedValueOnce({ loginId: LOGIN_ID })
    .mockResolvedValueOnce({ loginId: "login-fake-3" });
  const { connection, input } = await atTheCode();
  await type(input, CODE);
  await pressEnter(input, account.accountSignInCode);
  await emit({ loginId: LOGIN_ID, phase: "codeRefused" });
  await emit({ loginId: LOGIN_ID, phase: "failed", message: "The agent did not accept the code" });
  await flush();
  const alert = within(dialog()).getByRole("alert");
  expect(pageText(alert)).toContain(T.refused);
  expect(pageText(dialog())).not.toContain("Try again");
  expect(within(dialog()).getAllByRole("button", { name: "Cancel" }).length).toBeGreaterThan(0);

  const asked = account.accountSignInChoices.mock.calls.length;
  await click(within(dialog()).getByRole("button", { name: "Start again" }));
  await waitFor(() => expect(account.accountSignIn).toHaveBeenCalledTimes(2));
  expect(account.accountSignIn).toHaveBeenLastCalledWith(connection, CHOICES[0].id);
  expect(account.accountSignInChoices.mock.calls.length).toBe(asked);
  await waitText(T.waiting, dialog());
  await waitText(T.newPage, dialog());
});
