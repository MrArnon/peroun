import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { PtyExit } from "../../src/api";
import { TerminalOpener } from "../../src/workspace/terminalOpener";
import NoticeSlot from "../../src/workspace/toast/NoticeSlot";
import { type NoticeAsk, onNoticeAsked } from "../../src/workspace/toast/signal";
import {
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
} from "../p10-account/helpers";
import { installMatchMedia } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p10-account/helpers")).accountApiMock(),
);

const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

const SENTENCE = "Peroun did not recognise this sign-in; finish it here";
const opener = { open: vi.fn(), focus: vi.fn() };
const onSignedIn = vi.fn();
let exit: ((p: PtyExit) => void) | null = null;
let notices: NoticeAsk[] = [];
let stopNotices = () => {};

const mount = (place: "row" | "card") =>
  render(
    <TerminalOpener.Provider value={opener}>
      <AccountSignIn connection="inherit" place={place} onSignedIn={onSignedIn} />
    </TerminalOpener.Provider>,
  );

const exited = (id: string, code: number | null) =>
  act(async () => {
    exit?.({ id, code });
    await new Promise((r) => setTimeout(r, 20));
  });

beforeEach(() => {
  installMatchMedia(false);
  resetApi();
  resetAccount();
  opener.open.mockReset();
  onSignedIn.mockReset();
  exit = null;
  mocks.onPtyExit = vi.fn((cb: (p: PtyExit) => void) => {
    exit = cb;
    return Promise.resolve(() => {
      exit = null;
    });
  });
  mocks.ptyList = vi
    .fn()
    .mockResolvedValue([
      { id: "pty-fake-event", sessionId: "", exited: null, title: "Sign in: fake-agent" },
    ]);
  notices = [];
  stopNotices = onNoticeAsked((n) => notices.push(n));
});

afterEach(() => {
  stopNotices();
  cleanup();
  vi.restoreAllMocks();
});

async function fallBackFromTheRow() {
  mount("row");
  await waitText("Not signed in");
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: /^Sign in/ }));
  });
  const choice = await screen.findByRole("button", { name: CHOICES[0].label });
  await act(async () => {
    fireEvent.click(choice);
  });
  await flush();
  await emit({ loginId: LOGIN_ID, phase: "fallback", ptyId: "pty-fake-event" });
  await waitFor(() => expect(opener.open).toHaveBeenCalledTimes(1));
}

test("the_fallback_tab_takes_the_core_title_and_says_why", async () => {
  await fallBackFromTheRow();
  expect(opener.open).toHaveBeenCalledWith("pty-fake-event", "Sign in: fake-agent");
  expect(notices).toEqual([expect.objectContaining({ sessionKey: "", title: SENTENCE })]);
});

test("the_no_choices_tab_says_why", async () => {
  account.accountSignInChoices.mockResolvedValue([]);
  mount("card");
  await waitFor(() => expect(opener.open).toHaveBeenCalledWith(FALLBACK.ptyId, FALLBACK.title));
  expect(notices).toEqual([expect.objectContaining({ title: SENTENCE })]);
});

test("a_sign_in_finished_in_the_tab_ends_done", async () => {
  account.accountSignInChoices.mockResolvedValue([]);
  mount("card");
  await waitFor(() => expect(screen.getByRole("button", { name: /^Sign in/ })).toBeInTheDocument());
  await waitFor(() => expect(exit).not.toBeNull());
  account.accountAuthStatus.mockResolvedValue(status("signedIn", "subscription"));
  await exited("pty-fake-other", 0);
  expect(onSignedIn).not.toHaveBeenCalled();
  await exited(FALLBACK.ptyId, 0);
  await waitFor(() => expect(onSignedIn).toHaveBeenCalledTimes(1));
  await waitText("Signed in (subscription)");
  expect(screen.queryByRole("button", { name: /^Sign in/ })).toBeNull();
});

test("a_tab_that_ends_signed_out_leaves_the_button", async () => {
  await fallBackFromTheRow();
  await waitFor(() => expect(exit).not.toBeNull());
  await exited("pty-fake-event", 0);
  await exited("pty-fake-event", 0);
  expect(onSignedIn).not.toHaveBeenCalled();
  expect(screen.getByRole("button", { name: /^Sign in/ })).toBeInTheDocument();
});

test("a_failed_tab_asks_nothing_more", async () => {
  await fallBackFromTheRow();
  await waitFor(() => expect(exit).not.toBeNull());
  const asked = account.accountAuthStatus.mock.calls.length;
  account.accountAuthStatus.mockResolvedValue(status("signedIn", "subscription"));
  await exited("pty-fake-event", 1);
  expect(account.accountAuthStatus).toHaveBeenCalledTimes(asked);
  expect(onSignedIn).not.toHaveBeenCalled();
});

test("an_older_answer_never_overwrites_a_newer_one", async () => {
  let slow: (s: unknown) => void = () => {};
  account.accountAuthStatus.mockImplementation((c: string) =>
    c === "fake-a" ? new Promise((r) => (slow = r)) : Promise.resolve(status("signedOut")),
  );
  const at = (connection: string) => (
    <TerminalOpener.Provider value={opener}>
      <AccountSignIn connection={connection} place="row" />
    </TerminalOpener.Provider>
  );
  const view = render(at("fake-a"));
  view.rerender(at("fake-b"));
  await waitText("Not signed in");
  await act(async () => slow(status("signedIn", "subscription")));
  await flush();
  expect(pageText()).toContain("Not signed in");
  expect(pageText()).not.toContain("Signed in (");
});

test("a_plain_notice_has_no_state_word", async () => {
  render(
    <NoticeSlot
      asks={[{ sessionKey: "", title: SENTENCE, state: "needsYou", plain: true, seq: 1 }]}
      onShow={() => {}}
    />,
  );
  await screen.findByRole("button", { name: `Dismiss ${SENTENCE}` });
  expect(document.querySelector(".notice-text")?.textContent).toBe(SENTENCE);
});
