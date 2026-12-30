import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { TerminalOpener } from "../../src/workspace/terminalOpener";
import { resetApi } from "../workspace/helpers";
import {
  ADDRESS,
  ADDRESS_HOST,
  account,
  CHOICES,
  emit,
  FALLBACK,
  flush,
  LOGIN_ID,
  pageText,
  resetAccount,
  status,
  waitText,
} from "./helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () => (await import("./helpers")).accountApiMock());

const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

const opener = { open: vi.fn(), focus: vi.fn() };
const WAITING = "Waiting for you to finish in the browser…";

const row = (connection = "inherit") =>
  render(
    <TerminalOpener.Provider value={opener}>
      <AccountSignIn connection={connection} place="row" />
    </TerminalOpener.Provider>,
  );

const openPanel = async (connection = "inherit") => {
  row(connection);
  await waitText("Not signed in");
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: /^Sign in/ }));
  });
  return screen.findByRole("dialog");
};

const choose = async (dialog: HTMLElement, label = CHOICES[0].label) => {
  const button = await within(dialog).findByRole("button", { name: label });
  await act(async () => {
    fireEvent.click(button);
  });
};

const dialogGone = () => waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

const stored = () =>
  [localStorage, sessionStorage]
    .flatMap((s) => Object.keys(s).map((k) => `${k}=${s.getItem(k)}`))
    .join("\n");

beforeEach(() => {
  resetApi();
  resetAccount();
  opener.open.mockReset();
  localStorage.clear();
  sessionStorage.clear();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("the_panel_lists_the_choices", async () => {
  const dialog = await openPanel();
  expect(dialog).toHaveAccessibleName();
  expect(account.accountSignInChoices).toHaveBeenCalledWith("inherit");
  for (const choice of CHOICES) {
    expect(await within(dialog).findByRole("button", { name: choice.label })).toBeEnabled();
  }
  expect(account.accountSignIn).not.toHaveBeenCalled();
  expect(within(dialog).queryByRole("button", { name: "Copy" })).toBeNull();

  await choose(dialog, "Organization account (SSO)");
  expect(account.accountSignIn).toHaveBeenCalledTimes(1);
  expect(account.accountSignIn).toHaveBeenCalledWith("inherit", "fake-sso");
  await waitText(WAITING, screen.getByRole("dialog"));
  expect(within(screen.getByRole("dialog")).getByRole("button", { name: "Cancel" })).toBeEnabled();
  expect(within(screen.getByRole("dialog")).queryByRole("button", { name: "Copy" })).toBeNull();
  expect(account.accountSignInTerminal).not.toHaveBeenCalled();
  expect(opener.open).not.toHaveBeenCalled();
});

test("no_choices_go_straight_to_a_terminal", async () => {
  account.accountSignInChoices.mockResolvedValue([]);
  row();
  await waitText("Not signed in");
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: /^Sign in/ }));
  });
  await waitFor(() => expect(account.accountSignInTerminal).toHaveBeenCalledTimes(1));
  expect(account.accountSignInTerminal).toHaveBeenCalledWith("inherit", null);
  await waitFor(() => expect(opener.open).toHaveBeenCalledWith(FALLBACK.ptyId, FALLBACK.title));
  expect(account.accountSignIn).not.toHaveBeenCalled();
  for (const choice of CHOICES) {
    expect(screen.queryByRole("button", { name: choice.label })).toBeNull();
  }
  await dialogGone();
});

test("the_address_shows_with_copy_and_open_again", async () => {
  const writeText = vi.fn().mockResolvedValue(undefined);
  Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
  const dialog = await openPanel();
  await choose(dialog);
  expect(account.accountSignIn).toHaveBeenCalledWith("inherit", "fake-subscription");

  await emit({ loginId: "login-fake-other", phase: "url", url: "https://example.invalid/other" });
  await flush();
  expect(pageText()).not.toContain("https://example.invalid/other");

  await emit({ loginId: LOGIN_ID, phase: "url", url: ADDRESS });
  const panel = screen.getByRole("dialog");
  await waitText(ADDRESS, panel);
  expect(pageText(panel)).toContain(WAITING);
  const copy = within(panel).getByRole("button", { name: "Copy" });
  const again = within(panel).getByRole("button", { name: "Open again" });
  expect(within(panel).getByRole("button", { name: "Cancel" })).toBeEnabled();

  await act(async () => {
    fireEvent.click(copy);
  });
  expect(writeText).toHaveBeenCalledWith(ADDRESS);
  expect(again).toBeEnabled();
  await act(async () => {
    fireEvent.click(again);
  });
  expect(screen.getByRole("dialog")).toBeInTheDocument();
  await waitFor(() => expect(account.accountSignInCancel).toHaveBeenCalledWith(LOGIN_ID));
});

test("done_closes_and_refreshes", async () => {
  const dialog = await openPanel();
  await choose(dialog);
  const asked = account.accountAuthStatus.mock.calls.length;
  account.accountAuthStatus.mockResolvedValue(status("signedIn", "subscription"));

  await emit({ loginId: "login-fake-other", phase: "done" });
  await flush();
  expect(screen.getByRole("dialog")).toBeInTheDocument();

  await emit({ loginId: LOGIN_ID, phase: "done" });
  await dialogGone();
  await waitFor(() => expect(account.accountAuthStatus.mock.calls.length).toBeGreaterThan(asked));
  expect(account.accountAuthStatus).toHaveBeenLastCalledWith("inherit");
  await waitText("Signed in (subscription)");
  expect(pageText()).not.toContain("Not signed in");
});

test("failed_shows_the_message_and_try_again", async () => {
  const dialog = await openPanel();
  await choose(dialog);
  await emit({ loginId: LOGIN_ID, phase: "failed", message: "Fake login ended early" });
  const panel = screen.getByRole("dialog");
  await waitText("Fake login ended early", panel);
  const retry = within(panel).getByRole("button", { name: "Try again" });

  await act(async () => {
    fireEvent.click(retry);
  });
  await waitFor(() => {
    const rerun = account.accountSignIn.mock.calls.length === 2;
    const offered = screen.queryByRole("button", { name: CHOICES[0].label }) !== null;
    expect(rerun || offered).toBe(true);
  });
});

test("cancel_stops_the_sign_in", async () => {
  const dialog = await openPanel();
  await choose(dialog);
  await waitText(WAITING, screen.getByRole("dialog"));
  await act(async () => {
    fireEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Cancel" }));
  });
  await waitFor(() => expect(account.accountSignInCancel).toHaveBeenCalledWith(LOGIN_ID));
  expect(account.accountSignInCancel).toHaveBeenCalledTimes(1);

  await emit({ loginId: LOGIN_ID, phase: "failed", message: "Cancelled" });
  await flush();
  expect(account.accountSignIn).toHaveBeenCalledTimes(1);
  expect(pageText()).not.toContain(WAITING);
  expect(pageText()).not.toContain("Signed in (");
});

test("fallback_focuses_the_tab", async () => {
  const dialog = await openPanel();
  await choose(dialog);
  await emit({ loginId: LOGIN_ID, phase: "fallback", ptyId: "pty-fake-fallback-2" });
  await dialogGone();
  await waitFor(() =>
    expect(opener.open).toHaveBeenCalledWith("pty-fake-fallback-2", expect.any(String)),
  );
  expect(opener.open).toHaveBeenCalledTimes(1);
  expect(account.accountSignInTerminal).not.toHaveBeenCalled();
});

test("nothing_secret_is_kept", async () => {
  let dialog = await openPanel();
  await choose(dialog);
  await emit({ loginId: LOGIN_ID, phase: "url", url: ADDRESS });
  await waitText(ADDRESS, screen.getByRole("dialog"));
  await emit({ loginId: LOGIN_ID, phase: "fallback", ptyId: "pty-fake-fallback-3" });
  await dialogGone();
  expect(document.body.innerHTML).not.toContain(ADDRESS_HOST);
  expect(stored()).not.toContain(ADDRESS_HOST);

  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: /^Sign in/ }));
  });
  dialog = await screen.findByRole("dialog");
  expect(pageText(dialog)).not.toContain(ADDRESS_HOST);
  expect(within(dialog).queryByRole("button", { name: "Copy" })).toBeNull();
  cleanup();

  account.accountSignIn.mockResolvedValue({ loginId: "login-fake-2" });
  dialog = await openPanel();
  await choose(dialog);
  await emit({ loginId: "login-fake-2", phase: "url", url: ADDRESS });
  await waitText(ADDRESS, screen.getByRole("dialog"));
  account.accountAuthStatus.mockResolvedValue(status("signedIn", "subscription"));
  await emit({ loginId: "login-fake-2", phase: "done" });
  await dialogGone();
  await waitText("Signed in (subscription)");
  expect(document.body.innerHTML).not.toContain(ADDRESS_HOST);
  expect(stored()).not.toContain(ADDRESS_HOST);
});
