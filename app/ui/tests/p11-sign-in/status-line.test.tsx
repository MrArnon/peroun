import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { TerminalOpener } from "../../src/workspace/terminalOpener";
import { chooseWhere } from "../helpers/chooser";
import { emit, LOGIN_ID } from "../p10-account/helpers";
import {
  account,
  CODE,
  choose,
  click,
  clipboard,
  dialog,
  field,
  flush,
  fresh,
  openCodePart,
  opener,
  PRINTED,
  pressEnter,
  resetAll,
  signInButton,
  T,
  type,
  waitText,
} from "./harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p10-account/helpers")).accountApiMock(),
);

const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

const waiting = async () => {
  render(
    <TerminalOpener.Provider value={opener}>
      <AccountSignIn connection={fresh()} place="row" onSignedIn={vi.fn()} />
    </TerminalOpener.Provider>,
  );
  await waitFor(() => expect(signInButton()).not.toBeNull());
  await click(signInButton() as HTMLElement);
  await chooseWhere();
  await screen.findByRole("dialog");
  await choose();
  await waitText(T.waiting, dialog());
  await emit({ loginId: LOGIN_ID, phase: "url", url: PRINTED });
};

const statusLines = () =>
  within(dialog())
    .getAllByRole("status")
    .map((s) => (s.textContent ?? "").trim());

beforeEach(() => {
  resetAll();
  clipboard({ readText: vi.fn().mockResolvedValue(CODE), writeText: vi.fn() });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("checking_reads_in_the_one_status_line", async () => {
  account.accountSignInCode.mockImplementation(() => new Promise(() => {}));
  await waiting();
  await openCodePart();
  await type(field(dialog()) as HTMLInputElement, CODE);
  await pressEnter(field(dialog()) as HTMLInputElement, account.accountSignInCode);
  await flush();
  expect(statusLines()).toEqual([T.checking]);
});

test("the_status_line_waits_again_when_the_check_ends", async () => {
  await waiting();
  await openCodePart();
  account.accountSignInCode.mockImplementation(() => Promise.reject(new Error(T.notWaiting)));
  await type(field(dialog()) as HTMLInputElement, CODE);
  await pressEnter(field(dialog()) as HTMLInputElement, account.accountSignInCode);
  await waitText(T.notWaiting, dialog());
  expect(statusLines()).toEqual([T.waiting]);
});

test("the_disclosure_names_the_part_it_opens", async () => {
  await waiting();
  const toggle = within(dialog()).getByRole("button", { name: T.toggle });
  const id = toggle.getAttribute("aria-controls");
  expect(id).toBeTruthy();
  await openCodePart();
  const part = document.getElementById(id as string);
  expect(part).not.toBeNull();
  expect(part?.contains(field(dialog()))).toBe(true);
});

test("folding_while_checking_keeps_the_check", async () => {
  account.accountSignInCode.mockImplementation(() => new Promise(() => {}));
  await waiting();
  await openCodePart();
  await type(field(dialog()) as HTMLInputElement, CODE);
  await pressEnter(field(dialog()) as HTMLInputElement, account.accountSignInCode);
  await flush();
  const toggle = within(dialog()).getByRole("button", { name: T.toggle });
  await click(toggle);
  await flush();
  expect(statusLines()).toEqual([T.checking]);
  await click(toggle);
  await flush();
  expect(field(dialog())).toBeDisabled();
  expect(account.accountSignInCode).toHaveBeenCalledTimes(1);
});
