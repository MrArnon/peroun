import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ProfilesPanel } from "../../src/profiles/ProfilesPanel";
import { TerminalOpener } from "../../src/workspace/terminalOpener";
import { mocks, resetApi } from "../workspace/helpers";
import {
  account,
  CHOICES,
  emit,
  FALLBACK,
  flush,
  LOGIN_ID,
  resetAccount,
  status,
  waitText,
} from "./helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () => {
  const h = await import("./helpers");
  return {
    ...h.accountApiMock(),
    accountSignInOpen: (...args: unknown[]) => h.account.accountSignInOpen?.(...args),
  };
});

const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

const opener = { open: vi.fn() };
const signInButton = () => screen.queryByRole("button", { name: /^Sign in/ });

const mount = (connection: string, place: "row" | "card") =>
  render(
    <TerminalOpener.Provider value={opener}>
      <AccountSignIn connection={connection} place={place} />
    </TerminalOpener.Provider>,
  );

beforeEach(() => {
  resetApi();
  resetAccount();
  account.accountSignInOpen = vi.fn().mockResolvedValue(undefined);
  opener.open.mockReset();
  localStorage.clear();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("a_first_run_without_choices_opens_one_tab_then_offers_the_button", async () => {
  const tab: { exit: ((p: { id: string; code: number | null }) => void) | null } = { exit: null };
  mocks.onPtyExit = vi.fn((cb: (p: { id: string; code: number | null }) => void) => {
    tab.exit = cb;
    return Promise.resolve(() => {});
  });
  account.accountSignInChoices.mockResolvedValue([]);
  mount("inherit", "card");
  await waitFor(() => expect(opener.open).toHaveBeenCalledTimes(1));
  await flush();
  await flush();
  expect(account.accountSignInTerminal).toHaveBeenCalledTimes(1);
  expect(account.accountSignInChoices).toHaveBeenCalledTimes(1);
  expect(opener.open).toHaveBeenCalledTimes(1);
  expect(account.accountAuthStatus.mock.calls.filter((c) => c[1] !== true)).toHaveLength(2);
  // The tab ends here, so the next cases find no sign-in in progress for the connection.
  await act(async () => {
    tab.exit?.({ id: FALLBACK.ptyId, code: 0 });
  });
  await flush();
  await waitFor(() => expect(signInButton()).toBeInTheDocument());
});

test("cancelling_the_first_run_leaves_the_button", async () => {
  mount("inherit", "card");
  const choice = await screen.findByRole("button", { name: CHOICES[0].label });
  await act(async () => {
    fireEvent.click(choice);
  });
  const cancel = await screen.findByRole("button", { name: "Cancel" });
  await act(async () => {
    fireEvent.click(cancel);
  });
  await waitFor(() => expect(signInButton()).toBeInTheDocument());
  expect(screen.queryByRole("button", { name: CHOICES[0].label })).toBeNull();
  await waitFor(() => expect(account.accountSignInCancel).toHaveBeenCalledWith(LOGIN_ID));
  expect(account.accountAuthStatus).toHaveBeenCalledTimes(2);
});

test("without_a_logout_the_button_reads_how_to_sign_out", async () => {
  account.accountAuthStatus.mockResolvedValue(status("signedIn", "subscription"));
  account.accountSignOut.mockResolvedValue({ supported: false, done: false });
  mount("inherit", "row");
  const out = await screen.findByRole("button", { name: "Sign out" });
  await act(async () => {
    fireEvent.click(out);
  });
  const how = await screen.findByRole("button", { name: "How to sign out" });
  await waitText("This agent does not sign out through Peroun; use its own command.");
  expect(screen.getByRole("status").textContent).toBe(
    "This agent does not sign out through Peroun; use its own command.",
  );
  await act(async () => {
    fireEvent.click(how);
  });
  expect(account.accountSignOut).toHaveBeenCalledTimes(1);
});

test("open_again_shows_why_it_could_not", async () => {
  account.accountSignInOpen.mockRejectedValue(new Error("This sign-in has ended"));
  mount("acct-fake-1", "row");
  const button = await screen.findByRole("button", { name: /^Sign in/ });
  await act(async () => {
    fireEvent.click(button);
  });
  const choice = await screen.findByRole("button", { name: CHOICES[0].label });
  await act(async () => {
    fireEvent.click(choice);
  });
  await emit({ loginId: LOGIN_ID, phase: "url", url: "https://example.invalid/fake" });
  const panel = screen.getByRole("dialog");
  await act(async () => {
    fireEvent.click(within(panel).getByRole("button", { name: "Open again" }));
  });
  await waitText("This sign-in has ended", panel);
  expect(
    within(panel)
      .getAllByRole("status")
      .map((n) => n.textContent),
  ).toContain("This sign-in has ended");
  expect(account.accountSignInOpen).toHaveBeenCalledWith(LOGIN_ID);
});

test("each_row_says_whose_buttons_they_are", async () => {
  mocks.profilesList.mockResolvedValue([
    { id: "inherit", name: "Use my settings", kind: { type: "inherit" }, models: null },
    {
      id: "a1",
      name: "Fake subscription",
      kind: { type: "account", signIn: "subscription" },
      models: null,
    },
  ]);
  mocks.profilesDefaultGet = account.profilesDefaultGet;
  render(<ProfilesPanel />);
  await waitFor(() => expect(screen.getAllByRole("button", { name: /^Sign in/ })).toHaveLength(2));
  const described = (name: RegExp) =>
    screen.getAllByRole("button", { name }).map((b) => b.getAttribute("aria-describedby"));
  const owners = (name: RegExp) =>
    described(name).map((id) => (id ? document.getElementById(id)?.textContent : null));
  expect(owners(/^Sign in/)).toEqual(["Use my settings", "Fake subscription"]);
  expect(owners(/^Sign out/)).toEqual(["Use my settings", "Fake subscription"]);
  expect(owners(/Make default/)).toEqual(["Fake subscription"]);
});

test("a_missing_answer_reads_unknown", async () => {
  account.accountAuthStatus.mockResolvedValue(null);
  mount("inherit", "row");
  await waitText("Unknown");
});
