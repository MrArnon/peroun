import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { TerminalOpener } from "../../src/workspace/terminalOpener";
import { resetApi } from "../workspace/helpers";
import { account, flush, pageText, resetAccount, status, waitText } from "./helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () => (await import("./helpers")).accountApiMock());

const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

const opener = { open: vi.fn(), focus: vi.fn() };

const row = (connection = "inherit") =>
  render(
    <TerminalOpener.Provider value={opener}>
      <AccountSignIn connection={connection} place="row" />
    </TerminalOpener.Provider>,
  );

const signInButton = () => screen.queryByRole("button", { name: /^Sign in/ });
const signOutButton = () => screen.queryByRole("button", { name: /^Sign out/ });

beforeEach(() => {
  resetApi();
  resetAccount();
  opener.open.mockReset();
  localStorage.clear();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("the_row_shows_state_and_kind", async () => {
  const cases: [ReturnType<typeof status>, string][] = [
    [status("signedIn", "subscription"), "Signed in (subscription)"],
    [status("signedIn", "organization"), "Signed in (organization)"],
    [status("signedIn", "console"), "Signed in (developer console)"],
    [status("signedIn", "key"), "Signed in (key)"],
    [status("signedOut"), "Not signed in"],
    [status("unknown"), "Unknown"],
    [status("notChecked"), "Not checked"],
  ];
  for (const [answer, line] of cases) {
    account.accountAuthStatus.mockReset();
    account.accountAuthStatus.mockResolvedValue(answer);
    row();
    await waitText(line);
    expect(account.accountAuthStatus).toHaveBeenCalledWith("inherit");
    if (answer.state === "signedOut") expect(signInButton()).toBeInTheDocument();
    if (answer.state === "signedIn") {
      expect(signOutButton()).toBeInTheDocument();
      expect(pageText()).not.toContain("Not signed in");
    }
    cleanup();
  }

  account.accountAuthStatus.mockReset();
  account.accountAuthStatus.mockResolvedValue(status("signedOut"));
  row("acct-fake-1");
  await waitText("Not signed in");
  expect(account.accountAuthStatus).toHaveBeenCalledWith("acct-fake-1");
  expect(signInButton()).toBeInTheDocument();
  expect(signOutButton()).toBeInTheDocument();
});

test("sign_out_reads_signed_out", async () => {
  const confirm = vi.spyOn(window, "confirm").mockReturnValue(true);
  account.accountAuthStatus.mockResolvedValue(status("signedIn", "subscription"));
  row();
  await waitText("Signed in (subscription)");
  // A status asked again never answers here, so the sign-out's own outcome is what shows.
  account.accountAuthStatus.mockImplementation(() => new Promise(() => {}));

  await act(async () => {
    fireEvent.click(signOutButton() as HTMLElement);
  });
  expect(account.accountSignOut).toHaveBeenCalledTimes(1);
  expect(account.accountSignOut).toHaveBeenCalledWith("inherit");
  expect(confirm).not.toHaveBeenCalled();
  await waitText("Signed out");
  expect(pageText()).not.toContain("Signed in (subscription)");
  cleanup();

  account.accountAuthStatus.mockReset();
  account.accountAuthStatus.mockResolvedValue(status("signedIn", "subscription"));
  account.accountSignOut.mockResolvedValue({ supported: true, done: false });
  row();
  await waitText("Signed in (subscription)");
  account.accountAuthStatus.mockImplementation(() => new Promise(() => {}));
  await act(async () => {
    fireEvent.click(signOutButton() as HTMLElement);
  });
  expect(account.accountSignOut).toHaveBeenCalledTimes(2);
  await flush();
  await waitFor(() => expect(pageText()).toContain("Signed in (subscription)"));
  expect(pageText()).not.toContain("Signed out");
});
