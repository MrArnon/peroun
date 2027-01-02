import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { TerminalOpener } from "../../src/workspace/terminalOpener";
import { chooseWhere } from "../helpers/chooser";
import { emit, LOGIN_ID } from "../p10-account/helpers";
import {
  account,
  CHOICES,
  choose,
  click,
  clipboard,
  codeSpans,
  dialog,
  dialogGone,
  field,
  flush,
  folded,
  fresh,
  openCodePart,
  opener,
  PRINTED,
  PRINTED_2,
  pageText,
  resetAll,
  signInButton,
  T,
  waitText,
} from "./harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () => {
  const h = await import("../p10-account/helpers");
  return {
    ...h.accountApiMock(),
    accountSignInOpen: (...args: unknown[]) => h.account.accountSignInOpen?.(...args),
  };
});

const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

const row = (connection: string) =>
  render(
    <TerminalOpener.Provider value={opener}>
      <AccountSignIn connection={connection} place="row" />
    </TerminalOpener.Provider>,
  );

const startRun = async (connection = fresh()) => {
  row(connection);
  await waitText("Not signed in");
  await click(signInButton() as HTMLElement);
  await chooseWhere();
  await screen.findByRole("dialog");
  await choose();
  await waitText(T.waiting, dialog());
  return connection;
};

beforeEach(() => {
  resetAll();
  account.accountSignInOpen = vi.fn().mockResolvedValue(undefined);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("the_panel_reads_as_the_spec_says", async () => {
  await startRun();
  const panel = dialog();
  expect(panel).toHaveAccessibleName();
  expect(pageText(panel)).toContain(T.title);
  expect(pageText(panel)).toContain(T.waiting);
  expect(pageText(panel)).toContain(T.line);
  expect(within(panel).getByRole("button", { name: T.again })).toBeEnabled();
  expect(within(panel).getByRole("button", { name: "Cancel" })).toBeEnabled();
  expect(within(panel).getByText(T.toggle)).toBeInTheDocument();

  await emit({ loginId: LOGIN_ID, phase: "url", url: PRINTED });
  await openCodePart();
  const text = pageText(dialog());
  const order = [T.step1, T.step2, T.step3, T.step4, T.step4End].map((s) => text.indexOf(s));
  for (const at of order) expect(at).toBeGreaterThanOrEqual(0);
  expect([...order].sort((a, b) => a - b)).toEqual(order);
  expect(field(dialog())).not.toBeNull();
  expect(within(dialog()).getByRole("button", { name: "Paste" })).toBeEnabled();
  expect(within(dialog()).getByRole("button", { name: "Copy address" })).toBeEnabled();
  expect(codeSpans(dialog())).toContain(PRINTED);
  expect(text).not.toMatch(/Claude|Anthropic/);
});

test("the_code_part_is_folded_first", async () => {
  await startRun();
  expect(folded()).toBe(true);
  expect(pageText(dialog())).not.toContain(T.step1);
  await emit({ loginId: LOGIN_ID, phase: "url", url: PRINTED });
  await flush();
  expect(folded()).toBe(true);
  expect(pageText(dialog())).not.toContain(PRINTED);
  await openCodePart();
  expect(folded()).toBe(false);
  await waitText(T.step1, dialog());
});

test("one_choice_starts_at_once", async () => {
  for (const only of [{ id: "plain", label: "Sign in" }, CHOICES[1]]) {
    account.accountSignInChoices.mockResolvedValue([only]);
    account.accountSignIn.mockClear();
    const connection = fresh();
    row(connection);
    await waitText("Not signed in");
    await click(signInButton() as HTMLElement);
    await chooseWhere();
    await waitFor(() => expect(account.accountSignIn).toHaveBeenCalledTimes(1));
    expect(account.accountSignIn).toHaveBeenCalledWith(connection, only.id);
    await waitText(T.waiting, dialog());
    expect(within(dialog()).queryByRole("button", { name: only.label })).toBeNull();
    expect(account.accountSignInTerminal).not.toHaveBeenCalled();
    cleanup();
  }
});

test("a_slow_agent_offers_try_again", async () => {
  account.accountSignInChoices.mockRejectedValueOnce(T.slow);
  const connection = fresh();
  row(connection);
  await waitText("Not signed in");
  await click(signInButton() as HTMLElement);
  await chooseWhere();
  await waitText(T.slow);
  const retry = screen.getByRole("button", { name: "Try again" });
  expect(account.accountSignInTerminal).not.toHaveBeenCalled();
  expect(opener.open).not.toHaveBeenCalled();
  expect(account.accountSignIn).not.toHaveBeenCalled();

  await click(retry);
  await waitFor(() => expect(account.accountSignInChoices).toHaveBeenCalledTimes(2));
  expect(account.accountSignInChoices).toHaveBeenLastCalledWith(connection);
  expect(await within(dialog()).findByRole("button", { name: CHOICES[0].label })).toBeEnabled();
  expect(account.accountSignInTerminal).not.toHaveBeenCalled();
});

test("step_four_waits_for_an_address", async () => {
  await startRun();
  await openCodePart();
  expect(pageText(dialog())).toContain(T.step3);
  expect(pageText(dialog())).not.toContain(T.step4);
  expect(within(dialog()).queryByRole("button", { name: "Copy address" })).toBeNull();

  await emit({ loginId: "login-fake-other", phase: "url", url: PRINTED_2 });
  await flush();
  expect(pageText(dialog())).not.toContain(T.step4);
  expect(pageText()).not.toContain(PRINTED_2);

  await emit({ loginId: LOGIN_ID, phase: "url", url: PRINTED });
  await waitText(T.step4, dialog());
  expect(pageText(dialog())).toContain(T.step4End);
  expect(codeSpans(dialog())).toContain(PRINTED);
  const writeText = vi.fn().mockResolvedValue(undefined);
  clipboard({ writeText, readText: vi.fn().mockResolvedValue("") });
  await click(within(dialog()).getByRole("button", { name: "Copy address" }));
  expect(writeText).toHaveBeenCalledWith(PRINTED);
});

test("open_the_page_again_restarts", async () => {
  account.accountSignIn
    .mockResolvedValueOnce({ loginId: LOGIN_ID })
    .mockResolvedValueOnce({ loginId: "login-fake-2" });
  const connection = await startRun();
  expect(account.accountSignIn).toHaveBeenCalledWith(connection, CHOICES[0].id);
  await emit({ loginId: LOGIN_ID, phase: "url", url: PRINTED });

  await click(within(dialog()).getByRole("button", { name: T.again }));
  await waitFor(() => expect(account.accountSignIn).toHaveBeenCalledTimes(2));
  expect(account.accountSignInCancel).toHaveBeenCalledWith(LOGIN_ID);
  expect(account.accountSignIn).toHaveBeenLastCalledWith(connection, CHOICES[0].id);
  expect(account.accountSignInCancel.mock.invocationCallOrder[0]).toBeLessThan(
    account.accountSignIn.mock.invocationCallOrder[1],
  );
  await waitText(T.newPage, dialog());
  expect(account.accountSignInOpen).not.toHaveBeenCalled();

  await emit({ loginId: LOGIN_ID, phase: "done" });
  await emit({ loginId: LOGIN_ID, phase: "failed", message: "Fake old run ended" });
  await flush();
  expect(dialog()).toBeInTheDocument();
  expect(pageText()).not.toContain("Fake old run ended");

  await openCodePart();
  await emit({ loginId: LOGIN_ID, phase: "url", url: PRINTED_2 });
  await flush();
  expect(pageText()).not.toContain(PRINTED_2);
  await emit({ loginId: "login-fake-2", phase: "url", url: PRINTED_2 });
  await waitText(PRINTED_2, dialog());

  await emit({ loginId: "login-fake-2", phase: "done" });
  await dialogGone();
});

test("no_copy_on_the_waiting_line", async () => {
  await startRun();
  await emit({ loginId: LOGIN_ID, phase: "url", url: PRINTED });
  await flush();
  expect(within(dialog()).queryByRole("button", { name: "Copy" })).toBeNull();
  expect(pageText(dialog())).not.toContain(PRINTED);
  expect(pageText(dialog())).not.toContain("example.invalid");
  await openCodePart();
  expect(within(dialog()).queryByRole("button", { name: "Copy" })).toBeNull();
  expect(within(dialog()).getByRole("button", { name: "Copy address" })).toBeEnabled();
  expect(account.accountSignInOpen).not.toHaveBeenCalled();
});

test("the_printed_address_is_named_as_the_code_page", async () => {
  await startRun();
  await emit({ loginId: LOGIN_ID, phase: "url", url: PRINTED });
  await openCodePart();
  const text = pageText(dialog());
  expect(text.split(PRINTED)).toHaveLength(2);
  const at = text.indexOf(PRINTED);
  expect(text.indexOf(T.step4)).toBeGreaterThanOrEqual(0);
  expect(text.indexOf(T.step4)).toBeLessThan(at);
  expect(text.indexOf(T.step4End)).toBeGreaterThan(at);
  const span = Array.from(dialog().querySelectorAll("code")).find(
    (c) => c.textContent?.trim() === PRINTED,
  );
  expect(span).toBeDefined();
  expect(span?.closest("a")).toBeNull();
  expect(text.indexOf(T.waiting)).toBeLessThan(text.indexOf(T.toggle));
  expect(text.indexOf(T.toggle)).toBeLessThan(at);
});

test("no_browser_opens_step_four", async () => {
  await startRun();
  await emit({ loginId: LOGIN_ID, phase: "url", url: PRINTED, noBrowser: true });
  await waitFor(() => expect(folded()).toBe(false));
  await waitText(T.step4, dialog());
  expect(codeSpans(dialog())).toContain(PRINTED);
  expect(within(dialog()).getByRole("button", { name: "Copy address" })).toBeEnabled();
  cleanup();

  await startRun();
  await emit({ loginId: LOGIN_ID, phase: "url", url: PRINTED });
  await flush();
  expect(folded()).toBe(true);
});
