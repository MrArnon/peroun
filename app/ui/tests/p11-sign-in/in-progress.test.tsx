import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { TerminalOpener } from "../../src/workspace/terminalOpener";
import { chooseWhere } from "../helpers/chooser";
import { emit, LOGIN_ID, status } from "../p10-account/helpers";
import { mocks } from "../workspace/helpers";
import {
  account,
  choose,
  click,
  dialog,
  dialogGone,
  flush,
  fresh,
  G,
  guide,
  opener,
  PRINTED,
  PTY,
  pageText,
  resetAll,
  signInButton,
  T,
  TAB_TITLE,
  waitText,
} from "./harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p10-account/helpers")).accountApiMock(),
);

const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

const mount = (connection: string, place: "row" | "card" = "row", onSignedIn = vi.fn()) =>
  render(
    <TerminalOpener.Provider value={opener}>
      <AccountSignIn connection={connection} place={place} onSignedIn={onSignedIn} />
    </TerminalOpener.Provider>,
  );

const showGuide = (root: HTMLElement) =>
  within(root).queryByRole("button", { name: "Show the guide" });

const terminalRoute = () => {
  account.accountSignInChoices.mockResolvedValue([]);
  account.accountSignInTerminal.mockResolvedValue({ ptyId: PTY, title: TAB_TITLE, login: true });
};

beforeEach(() => {
  resetAll();
  mocks.ptyClose = vi.fn().mockResolvedValue(undefined);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("the_row_reads_signing_in", async () => {
  const connection = fresh();
  const first = mount(connection);
  const second = mount(connection, "card");
  await waitFor(() => expect(signInButton(second.container)).not.toBeNull());
  await click(signInButton(first.container) as HTMLElement);
  await chooseWhere();
  await screen.findByRole("dialog");
  await choose();
  await waitText(T.waiting, dialog());
  await waitText(T.signingIn, second.container);
  expect(signInButton(second.container)).toBeNull();
  const cancel = within(second.container).getByRole("button", { name: "Cancel" });
  expect(pageText(first.container)).toContain(T.signingIn);

  await click(cancel);
  await waitFor(() => expect(account.accountSignInCancel).toHaveBeenCalledWith(LOGIN_ID));
  await emit({ loginId: LOGIN_ID, phase: "failed", message: "Cancelled" });
  await waitFor(() => expect(signInButton(second.container)).not.toBeNull());
  expect(pageText(second.container)).not.toContain(T.signingIn);
  cleanup();

  terminalRoute();
  const tabConnection = fresh();
  const a = mount(tabConnection);
  const b = mount(tabConnection);
  await waitFor(() => expect(signInButton(a.container)).not.toBeNull());
  await click(signInButton(a.container) as HTMLElement);
  await chooseWhere();
  await waitFor(() => expect(guide()).not.toBeNull());
  await waitText(T.signingIn, b.container);
  expect(signInButton(b.container)).toBeNull();
  expect(showGuide(b.container)).not.toBeNull();
  expect(within(b.container).queryByRole("button", { name: "Cancel" })).toBeNull();

  await click(within(guide() as HTMLElement).getByRole("button", { name: "Close" }));
  await waitFor(() => expect(guide()).toBeNull());
  await click(showGuide(b.container) as HTMLElement);
  await waitFor(() => expect(guide()).not.toBeNull());
  expect(account.accountSignInTerminal).toHaveBeenCalledTimes(1);
});

test("a_second_window_follows_the_running_sign_in", async () => {
  account.accountSignInChoices.mockResolvedValue([{ id: "plain", label: "Sign in" }]);
  account.accountSignIn.mockResolvedValue({ loginId: "login-fake-running" });
  const connection = fresh();
  const onSignedIn = vi.fn();
  mount(connection, "row", onSignedIn);
  await waitText("Not signed in");
  await click(signInButton() as HTMLElement);
  await chooseWhere();
  await waitFor(() => expect(account.accountSignIn).toHaveBeenCalledWith(connection, "plain"));
  await waitText(T.waiting, dialog());
  await waitText(T.signingIn);

  await emit({ loginId: LOGIN_ID, phase: "failed", message: "Fake other run" });
  await flush();
  expect(pageText()).not.toContain("Fake other run");
  await emit({ loginId: "login-fake-running", phase: "url", url: PRINTED });
  account.accountAuthStatus.mockResolvedValue(status("signedIn", "subscription"));
  await emit({ loginId: "login-fake-running", phase: "done" });
  await dialogGone();
  await waitText("Signed in (subscription)");
  expect(onSignedIn).toHaveBeenCalledTimes(1);
  expect(account.accountSignIn).toHaveBeenCalledTimes(1);
});

test("a_second_sign_in_shows_the_first", async () => {
  const connection = fresh();
  const first = mount(connection);
  await waitFor(() => expect(signInButton(first.container)).not.toBeNull());
  await click(signInButton(first.container) as HTMLElement);
  await chooseWhere();
  await screen.findByRole("dialog");
  await choose();
  await waitText(T.waiting, dialog());
  const later = mount(connection, "card");
  await waitText(T.signingIn, later.container);
  expect(signInButton(later.container)).toBeNull();
  await flush();
  expect(account.accountSignIn).toHaveBeenCalledTimes(1);
  expect(account.accountSignInChoices).toHaveBeenCalledTimes(1);
  expect(screen.getAllByRole("dialog")).toHaveLength(1);
  cleanup();

  terminalRoute();
  const tabConnection = fresh();
  const a = mount(tabConnection);
  await waitFor(() => expect(signInButton(a.container)).not.toBeNull());
  await click(signInButton(a.container) as HTMLElement);
  await chooseWhere();
  await waitFor(() => expect(guide()).not.toBeNull());
  const b = mount(tabConnection, "card");
  await waitText(T.signingIn, b.container);
  expect(signInButton(b.container)).toBeNull();
  await click(showGuide(b.container) as HTMLElement);
  await flush();
  expect(screen.getAllByRole("region", { name: G.region })).toHaveLength(1);
  expect(account.accountSignInTerminal).toHaveBeenCalledTimes(1);
  expect(opener.open).toHaveBeenCalledTimes(1);
});

test("the_guide_comes_back_after_the_row_unmounts", async () => {
  terminalRoute();
  const connection = fresh();
  const first = mount(connection);
  await waitFor(() => expect(signInButton(first.container)).not.toBeNull());
  await click(signInButton(first.container) as HTMLElement);
  await chooseWhere();
  await waitFor(() => expect(guide()).not.toBeNull());
  await waitFor(() => expect(opener.open).toHaveBeenCalledWith(PTY, TAB_TITLE));

  first.unmount();
  await waitFor(() => expect(guide()).toBeNull());
  expect(account.accountSignInCancel).not.toHaveBeenCalled();
  expect(mocks.ptyClose).not.toHaveBeenCalled();

  const again = mount(connection);
  await waitText(T.signingIn, again.container);
  expect(signInButton(again.container)).toBeNull();
  await click(showGuide(again.container) as HTMLElement);
  await waitFor(() => expect(guide()).not.toBeNull());
  expect(pageText(guide() as HTMLElement)).toContain(G.heading);
  expect(account.accountSignInTerminal).toHaveBeenCalledTimes(1);
});
