import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { TerminalOpener } from "../../src/workspace/terminalOpener";
import { chooseWhere } from "../helpers/chooser";
import { emit, LOGIN_ID } from "../p10-account/helpers";
import {
  choose,
  click,
  dialog,
  fresh,
  openCodePart,
  opener,
  PRINTED,
  resetAll,
  signInButton,
  T,
  waitText,
} from "../p11-sign-in/harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p10-account/helpers")).accountApiMock(),
);

const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

// The code part opened once, then folded again.
const folded = async () => {
  render(
    <TerminalOpener.Provider value={opener}>
      <AccountSignIn connection={fresh()} place="row" />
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
  const toggle = within(dialog()).getByRole("button", { name: T.toggle });
  await click(toggle);
  expect(toggle).toHaveAttribute("aria-expanded", "false");
  return { toggle, first: within(dialog()).getByRole("button", { name: T.again }) };
};

const tab = (from: HTMLElement, shiftKey = false) =>
  act(() => {
    from.focus();
    fireEvent.keyDown(from, { key: "Tab", shiftKey });
  });

beforeEach(() => resetAll());
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("tab_from_the_folded_disclosure_wraps_to_the_first_control", async () => {
  const { toggle, first } = await folded();
  await tab(toggle);
  expect(document.activeElement).toBe(first);
});

test("shift_tab_from_the_first_control_reaches_the_disclosure", async () => {
  const { toggle, first } = await folded();
  await tab(first, true);
  expect(document.activeElement).toBe(toggle);
});
