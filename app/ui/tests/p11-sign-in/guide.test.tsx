import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ACCOUNT_STATUS_POLL_MS } from "../../src/releaseLimits";
import { TerminalOpener } from "../../src/workspace/terminalOpener";
import { type NoticeAsk, onNoticeAsked } from "../../src/workspace/toast/signal";
import { chooseWhere } from "../helpers/chooser";
import { emit, LOGIN_ID, status } from "../p10-account/helpers";
import {
  account,
  CODE,
  choose,
  click,
  clipboard,
  codeSpans,
  field,
  flush,
  fresh,
  G,
  guide,
  opener,
  PRINTED,
  PTY,
  PTY_2,
  pageText,
  pressEnter,
  ptyExited,
  resetAll,
  signInButton,
  T,
  TAB_TITLE,
  tab,
  type,
  waitText,
} from "./harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p10-account/helpers")).accountApiMock(),
);

const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

const FALLBACK_NOTICE = "Peroun did not recognise this sign-in; finish it here";
let notices: NoticeAsk[] = [];
let stopNotices = () => {};

const mount = (connection: string, onSignedIn = vi.fn()) => {
  const view = render(
    <TerminalOpener.Provider value={opener}>
      <AccountSignIn connection={connection} place="row" onSignedIn={onSignedIn} />
    </TerminalOpener.Provider>,
  );
  return { onSignedIn, container: view.container };
};

const shown = () => waitFor(() => expect(guide()).not.toBeNull());
const region = () => guide() as HTMLElement;

// The hidden run met a line it does not know and handed the sign-in to a tab.
const fromFallback = async () => {
  const connection = fresh();
  const mounted = mount(connection);
  await waitText("Not signed in");
  await click(signInButton() as HTMLElement);
  await chooseWhere();
  await screen.findByRole("dialog");
  await choose();
  await emit({ loginId: LOGIN_ID, phase: "fallback", ptyId: PTY });
  await shown();
  return { connection, ...mounted };
};

// The agent offers no hidden sign-in, so "Sign in…" opens the terminal at once.
const fromTerminal = async (login = true) => {
  account.accountSignInChoices.mockResolvedValue([]);
  account.accountSignInTerminal.mockResolvedValue({ ptyId: PTY, title: TAB_TITLE, login });
  const connection = fresh();
  const mounted = mount(connection);
  await waitText("Not signed in");
  await click(signInButton() as HTMLElement);
  await chooseWhere();
  await shown();
  return { connection, ...mounted };
};

const poll = async () => {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ACCOUNT_STATUS_POLL_MS + 100);
  });
  await flush();
};

beforeEach(() => {
  vi.useFakeTimers({
    shouldAdvanceTime: true,
    toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "Date"],
  });
  resetAll();
  notices = [];
  stopNotices = onNoticeAsked((n: NoticeAsk) => notices.push(n));
});

afterEach(() => {
  stopNotices();
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

test("a_fallback_shows_the_guide_not_the_notice", async () => {
  const { container } = await fromFallback();
  await waitFor(() => expect(opener.open).toHaveBeenCalledWith(PTY, TAB_TITLE));
  expect(opener.open).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(region().getAttribute("aria-modal")).not.toBe("true");
  expect(container.contains(region())).toBe(false);
  expect(notices.map((n) => n.title)).not.toContain(FALLBACK_NOTICE);
  expect(pageText()).not.toContain(FALLBACK_NOTICE);
  cleanup();

  await fromTerminal();
  await waitFor(() => expect(opener.open).toHaveBeenCalledWith(PTY, TAB_TITLE));
  expect(notices.map((n) => n.title)).not.toContain(FALLBACK_NOTICE);
});

test("the_guide_reads_as_the_spec_says", async () => {
  await fromFallback();
  expect(within(region()).getByRole("heading", { name: G.heading })).toBeInTheDocument();
  const text = pageText(region());
  const order = [G.opened, G.step1, G.step1End, G.step2, G.step3, G.step3End, G.step4].map((s) =>
    text.indexOf(s),
  );
  for (const at of order) expect(at).toBeGreaterThanOrEqual(0);
  expect([...order].sort((a, b) => a - b)).toEqual(order);
  expect(codeSpans(region())).toContain("fake-agent");
  expect(field(region())).not.toBeNull();
  for (const name of ["Paste", "Show the terminal", "Start again", "Close"]) {
    expect(within(region()).getByRole("button", { name })).toBeEnabled();
  }
  expect(text).not.toContain(G.slashLogin);
  expect(text).not.toMatch(/Claude|Anthropic/);
});

test("the_guide_types_into_its_tab", async () => {
  await fromFallback();
  const input = field(region()) as HTMLInputElement;
  await type(input, CODE);
  await pressEnter(input, account.accountSignInTabCode);
  expect(account.accountSignInTabCode).toHaveBeenCalledTimes(1);
  expect(account.accountSignInTabCode).toHaveBeenCalledWith(PTY, CODE);
  expect(account.accountSignInCode).not.toHaveBeenCalled();
  expect(input.value).toBe("");
  cleanup();

  account.accountSignInTabCode.mockRejectedValue(G.tabRefusal);
  await fromTerminal();
  const second = field(region()) as HTMLInputElement;
  await type(second, CODE);
  await pressEnter(second, account.accountSignInTabCode);
  expect(account.accountSignInTabCode).toHaveBeenLastCalledWith(PTY, CODE);
  await waitText(G.tabRefusal, region());
  expect(pageText()).not.toContain("FAKE_CODE_0000");
});

test("the_guide_asks_the_status_and_closes", async () => {
  const { connection, onSignedIn } = await fromFallback();
  const states = account.accountSignInTabState.mock.calls.length;
  await poll();
  expect(account.accountAuthStatus).toHaveBeenCalledWith(connection, true);
  expect(account.accountSignInTabState.mock.calls.length).toBeGreaterThan(states);
  expect(account.accountSignInTabState).toHaveBeenLastCalledWith(PTY);
  expect(guide()).not.toBeNull();

  account.accountAuthStatus.mockResolvedValue(status("signedIn", "subscription"));
  await poll();
  await waitFor(() => expect(guide()).toBeNull());
  await waitFor(() => expect(onSignedIn).toHaveBeenCalledTimes(1));
  await waitText("Signed in (subscription)");
  // After the hand-over the tab is followed until it ends; it answers ended from here on.
  account.accountSignInTabState.mockResolvedValue(tab({ ended: true, code: 0, atPrompt: false }));
  const after = account.accountSignInTabState.mock.calls.length;
  await poll();
  await poll();
  expect(account.accountSignInTabState.mock.calls.length).toBe(after + 1);
  cleanup();

  account.accountAuthStatus.mockResolvedValue(status("signedOut"));
  const ended = await fromFallback();
  account.accountAuthStatus.mockResolvedValue(status("signedIn", "subscription"));
  account.accountSignInTabState.mockResolvedValue(tab({ ended: true, code: 0, atPrompt: false }));
  await ptyExited(PTY, 0);
  await waitFor(() => expect(guide()).toBeNull());
  expect(account.accountAuthStatus).toHaveBeenCalledWith(ended.connection, true);
  await waitFor(() => expect(ended.onSignedIn).toHaveBeenCalledTimes(1));
  cleanup();

  account.accountAuthStatus.mockResolvedValue(status("signedOut"));
  account.accountSignInTabState.mockResolvedValue(tab());
  await fromFallback();
  await click(within(region()).getByRole("button", { name: "Close" }));
  await waitFor(() => expect(guide()).toBeNull());
  const closed = account.accountSignInTabState.mock.calls.length;
  await poll();
  await poll();
  expect(account.accountSignInTabState.mock.calls.length).toBe(closed);
});

test("the_guide_asks_with_during", async () => {
  const { connection } = await fromFallback();
  const from = account.accountAuthStatus.mock.calls.length;
  await poll();
  await poll();
  const asks = account.accountAuthStatus.mock.calls.slice(from);
  expect(asks.length).toBeGreaterThanOrEqual(2);
  for (const ask of asks) expect(ask).toEqual([connection, true]);

  const before = account.accountAuthStatus.mock.calls.length;
  account.accountSignInTabState.mockResolvedValue(tab({ ended: true, code: 1, atPrompt: false }));
  await ptyExited(PTY, 1);
  await waitFor(() =>
    expect(account.accountAuthStatus.mock.calls.slice(before)).toContainEqual([connection, true]),
  );
});

test("an_ended_tab_offers_start_again", async () => {
  const { connection } = await fromTerminal();
  account.accountSignInTabState.mockResolvedValue(tab({ ended: true, code: 1, atPrompt: false }));
  await ptyExited(PTY, 1);
  await waitText(G.ended, region());
  expect(account.accountAuthStatus).toHaveBeenCalledWith(connection, true);
  const again = within(region()).getByRole("button", { name: "Start again" });
  const opened = account.accountSignInTerminal.mock.calls.length;
  account.accountSignInTerminal.mockResolvedValue({ ptyId: PTY_2, title: TAB_TITLE, login: true });
  account.accountSignInTabState.mockResolvedValue(tab());
  await click(again);
  await waitFor(() => expect(account.accountSignInTerminal.mock.calls.length).toBe(opened + 1));
  expect(account.accountSignInTerminal.mock.calls.at(-1)?.[0]).toBe(connection);
  await waitFor(() => expect(opener.open).toHaveBeenCalledWith(PTY_2, TAB_TITLE));
  await shown();
  expect(pageText(region())).not.toContain(G.ended);
});

test("an_agent_without_login_gets_the_slash_login_line", async () => {
  await fromTerminal(false);
  const text = pageText(region());
  expect(text).toContain(G.slashLogin);
  expect(codeSpans(region())).toContain("/login");
  expect(text.indexOf(G.slashLogin)).toBeLessThan(text.indexOf(G.step1));
  if (text.includes(G.opened)) {
    expect(text.indexOf(G.slashLogin)).toBeLessThan(text.indexOf(G.opened));
  }
  cleanup();

  await fromTerminal(true);
  expect(pageText(region())).not.toContain(G.slashLogin);
});

test("a_login_false_guide_has_no_field", async () => {
  await fromTerminal(false);
  const text = pageText(region());
  const order = [G.step1, G.step2, G.noField, G.step4].map((s) => text.indexOf(s));
  for (const at of order) expect(at).toBeGreaterThanOrEqual(0);
  expect([...order].sort((a, b) => a - b)).toEqual(order);
  expect(text).not.toContain(G.step3);
  expect(field(region())).toBeNull();
  expect(within(region()).queryByRole("button", { name: "Paste" })).toBeNull();
  expect(within(region()).queryAllByRole("textbox")).toEqual([]);
  expect(account.accountSignInTabCode).not.toHaveBeenCalled();
});

test("the_guide_names_the_printed_address", async () => {
  await fromFallback();
  await poll();
  expect(within(region()).queryByRole("button", { name: "Copy address" })).toBeNull();
  expect(pageText(region())).not.toContain("example.invalid");

  account.accountSignInTabState.mockResolvedValue(tab({ address: PRINTED }));
  await poll();
  await waitFor(() => expect(codeSpans(region())).toContain(PRINTED));
  const text = pageText(region());
  expect(text.indexOf(G.step1)).toBeLessThan(text.indexOf(PRINTED));
  expect(text.indexOf(PRINTED)).toBeLessThan(text.indexOf(G.step2));
  const writeText = vi.fn().mockResolvedValue(undefined);
  clipboard({ writeText, readText: vi.fn().mockResolvedValue("") });
  await click(within(region()).getByRole("button", { name: "Copy address" }));
  expect(writeText).toHaveBeenCalledWith(PRINTED);
});

test("the_guide_says_a_refused_code", async () => {
  await fromFallback();
  const input = field(region()) as HTMLInputElement;
  await type(input, CODE);
  await pressEnter(input, account.accountSignInTabCode);
  account.accountSignInTabState.mockResolvedValue(tab({ refused: true, atPrompt: false }));
  await poll();
  const alert = await within(region()).findByRole("alert");
  expect(pageText(alert)).toContain(T.refused);
  expect(within(region()).getByRole("button", { name: "Start again" })).toBeEnabled();
  expect(guide()).not.toBeNull();
});

test("show_the_terminal_focuses_the_tab", async () => {
  await fromFallback();
  await click(within(region()).getByRole("button", { name: "Show the terminal" }));
  expect(opener.focus).toHaveBeenCalledWith(PTY);
  expect(guide()).not.toBeNull();
});

test("the_guide_closes_when_signed_in_elsewhere", async () => {
  const { onSignedIn } = await fromFallback();
  await poll();
  expect(guide()).not.toBeNull();
  account.accountSignInTabState.mockResolvedValue(tab({ atPrompt: true }));
  account.accountAuthStatus.mockResolvedValue(status("signedIn", "subscription"));
  await poll();
  await waitFor(() => expect(guide()).toBeNull());
  await waitText("Signed in (subscription)");
  expect(pageText()).not.toContain(T.signingIn);
  expect(onSignedIn).toHaveBeenCalledTimes(1);
});
