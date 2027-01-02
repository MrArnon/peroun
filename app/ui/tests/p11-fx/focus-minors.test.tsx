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
  G,
  guide,
  openCodePart,
  opener,
  PRINTED,
  PTY,
  pageText,
  pressEnter,
  ptyExited,
  resetAll,
  signInButton,
  T,
  tab,
  type,
  waitText,
} from "../p11-sign-in/harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p10-account/helpers")).accountApiMock(),
);

const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

const mount = () =>
  render(
    <TerminalOpener.Provider value={opener}>
      <AccountSignIn connection={fresh()} place="row" />
    </TerminalOpener.Provider>,
  );

const atTheCode = async () => {
  mount();
  await waitFor(() => expect(signInButton()).not.toBeNull());
  await click(signInButton() as HTMLElement);
  await chooseWhere();
  await screen.findByRole("dialog");
  await choose();
  await waitText(T.waiting, dialog());
  await emit({ loginId: LOGIN_ID, phase: "url", url: PRINTED });
  await openCodePart();
  return field(dialog()) as HTMLInputElement;
};

beforeEach(() => {
  resetAll();
  clipboard({ readText: vi.fn().mockResolvedValue(CODE), writeText: vi.fn() });
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("a_pasted_code_leaves_the_focus_in_the_field_so_enter_sends_it", async () => {
  const input = await atTheCode();
  await click(within(dialog()).getByRole("button", { name: "Paste" }));
  await waitFor(() => expect(input.value).toBe(CODE));
  await waitFor(() => expect(document.activeElement).toBe(input));
});

test("a_sent_code_moves_the_focus_to_the_status_line", async () => {
  account.accountSignInCode.mockImplementation(() => new Promise(() => {}));
  const input = await atTheCode();
  await type(input, CODE);
  await pressEnter(input, account.accountSignInCode);
  await waitFor(() => expect(input).toBeDisabled());
  const line = within(dialog()).getByRole("status");
  expect(pageText(line)).toContain(T.checking);
  await waitFor(() => expect(document.activeElement).toBe(line));
});

test("a_refused_code_moves_the_focus_to_start_again", async () => {
  const input = await atTheCode();
  await type(input, CODE);
  await pressEnter(input, account.accountSignInCode);
  await emit({ loginId: LOGIN_ID, phase: "codeRefused" });
  await flush();
  const again = within(dialog()).getByRole("button", { name: "Start again" });
  await waitFor(() => expect(document.activeElement).toBe(again));
});

const fromTerminal = async () => {
  account.accountSignInChoices.mockResolvedValue([]);
  mount();
  await waitText("Not signed in");
  await click(signInButton() as HTMLElement);
  await chooseWhere();
  await waitFor(() => expect(guide()).not.toBeNull());
  return () => guide() as HTMLElement;
};

test("a_refused_tab_code_shows_one_ending", async () => {
  const region = await fromTerminal();
  account.accountSignInTabState.mockResolvedValue(
    tab({ refused: true, ended: true, code: 1, atPrompt: false }),
  );
  await ptyExited(PTY, 1);
  await waitText(T.refused, region());
  expect(pageText(region())).not.toContain(G.ended);
});

test("an_ended_tab_is_announced", async () => {
  const region = await fromTerminal();
  account.accountSignInTabState.mockResolvedValue(tab({ ended: true, code: 1, atPrompt: false }));
  await ptyExited(PTY, 1);
  const line = await within(region()).findByRole("status");
  expect(pageText(line)).toContain(G.ended);
});
