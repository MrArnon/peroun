import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ACCOUNT_STATUS_POLL_MS } from "../../src/releaseLimits";
import { CHOICES } from "../p10-account/helpers";
import { listeners, mocks } from "../workspace/helpers";
import {
  account,
  C,
  CHOOSER,
  chooser,
  chooserGone,
  click,
  E,
  entry,
  flush,
  focused,
  inOrder,
  key,
  mount,
  openChooser,
  opener,
  P,
  PTY,
  pageText,
  resetAll,
  signInButton,
  status,
  statusLine,
  WORLD,
} from "./harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () => (await import("./harness")).accountApiMock());
vi.mock("../../src/agents/agentsApi", async () => (await import("./harness")).agentsApiMock());

const GUIDE = "Finish signing in in the terminal";
const OWN_TITLE = (command: string) => `Sign in to ${command}`;

// A default-agent connection offers today's choices; an agent connection offers none.
const choicesFor = (connection: string) =>
  Promise.resolve(connection.startsWith("agent-") ? [] : CHOICES);

const chooserOpen = () => screen.queryByRole("dialog", { name: CHOOSER }) !== null;

const deferred = <T,>() => {
  let resolve: (value: T) => void = () => {};
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
};

beforeEach(() => {
  resetAll();
  account.accountSignInChoices.mockImplementation(choicesFor);
});

afterEach(async () => {
  await flush();
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

test("the_default_agent_opens_today_s_panel", async () => {
  const cases: [string, string, string][] = [
    ["inherit", E.default, "inherit"],
    [P.org.id, E.sub, P.sub.id],
  ];
  for (const [from, name, connection] of cases) {
    resetAll();
    account.accountSignInChoices.mockImplementation(choicesFor);
    await mount({ connection: from, place: "row" });
    await openChooser();
    await click(entry(name));
    await chooserGone();
    const panel = await screen.findByRole("dialog");
    expect(panel).not.toHaveAccessibleName(CHOOSER);
    await waitFor(() => expect(account.accountSignInChoices).toHaveBeenCalledWith(connection));
    for (const choice of CHOICES) {
      expect(await within(panel).findByRole("button", { name: choice.label })).toBeEnabled();
    }
    await click(within(panel).getByRole("button", { name: CHOICES[0].label }));
    await waitFor(() =>
      expect(account.accountSignIn).toHaveBeenCalledWith(connection, CHOICES[0].id),
    );
    expect(account.accountSignInTerminal).not.toHaveBeenCalled();
    cleanup();
  }
});

test("choosing_a_panel_leaves_one_dialog", async () => {
  await mount({ connection: "inherit", place: "row" });
  await openChooser();
  let most = 0;
  const count = () => document.querySelectorAll('[role="dialog"], dialog[open]').length;
  const seen = new MutationObserver(() => {
    most = Math.max(most, count());
  });
  seen.observe(document.body, { subtree: true, childList: true, attributes: true });
  try {
    await click(entry(E.default));
    const panel = await waitFor(() => {
      const shown = screen.getByRole("dialog");
      expect(shown).not.toHaveAccessibleName(CHOOSER);
      return shown;
    });
    await within(panel).findByRole("button", { name: CHOICES[0].label });
    await flush();
  } finally {
    seen.disconnect();
  }
  expect(most, "the chooser and the panel never show together").toBeLessThanOrEqual(1);
  expect(screen.getAllByRole("dialog")).toHaveLength(1);
  expect(chooserOpen()).toBe(false);
});

test("escape_in_the_panel_keeps_nothing_else_closed", async () => {
  await mount({ connection: "inherit", place: "row" });
  await openChooser();
  await click(entry(E.default));
  await chooserGone();
  const panel = await screen.findByRole("dialog");
  await within(panel).findByRole("button", { name: CHOICES[0].label });
  const at = focused();
  await key("Escape", at && panel.contains(at) ? at : panel);
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await flush();
  expect(chooserOpen(), "the chooser does not come back").toBe(false);
  expect(signInButton()).toBeInTheDocument();
  await waitFor(() => expect(focused()).toBe(signInButton()));
  expect(pageText()).toContain("Not signed in");
  expect(account.accountSignIn).not.toHaveBeenCalled();
});

test("a_tab_keeps_focus_after_choosing", async () => {
  const cases: [string, string, string][] = [
    ["an own row", E.copilot, "Sign in: copilot"],
    ["an agent connection", E.one, "Sign in: codex-acp"],
  ];
  for (const [where, name, title] of cases) {
    resetAll();
    account.accountSignInChoices.mockImplementation(choicesFor);
    const openWhileShown: boolean[] = [];
    account.agentsOwnSignIn.mockImplementation(() => {
      openWhileShown.push(chooserOpen());
      return Promise.resolve({ ptyId: PTY, title });
    });
    account.accountSignInTerminal.mockImplementation(() => {
      openWhileShown.push(chooserOpen());
      return Promise.resolve({ ptyId: PTY, title, login: false });
    });
    await mount({ connection: "inherit", place: "row" });
    const { button } = await openChooser();
    await click(entry(name));
    await waitFor(() => expect(opener.open, where).toHaveBeenCalledWith(PTY, title));
    await chooserGone();
    await flush();
    expect(openWhileShown, where).toEqual([true]);
    expect(focused(), `${where}: no focus return`).not.toBe(button);
    expect(focused(), where).not.toBe(signInButton());
    cleanup();
  }
});

test("an_agent_connection_opens_the_terminal_at_once", async () => {
  const shownAtCall: boolean[] = [];
  account.accountSignInTerminal.mockImplementation(() => {
    shownAtCall.push(chooserOpen());
    return Promise.resolve({ ptyId: PTY, title: "Sign in: codex-acp", login: false });
  });
  await mount({ connection: P.one.id, place: "row" });
  await openChooser();
  await click(entry(E.one));
  await waitFor(() => expect(account.accountSignInTerminal).toHaveBeenCalledTimes(1));
  expect(account.accountSignInTerminal.mock.calls[0][0]).toBe(P.one.id);
  expect(shownAtCall).toEqual([true]);
  await waitFor(() => expect(opener.open).toHaveBeenCalledWith(PTY, "Sign in: codex-acp"));
  await chooserGone();
  expect(account.accountSignIn).not.toHaveBeenCalled();
  for (const choice of CHOICES) {
    expect(screen.queryByRole("button", { name: choice.label })).toBeNull();
  }
  expect(await screen.findByRole("heading", { name: GUIDE })).toBeInTheDocument();
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("a_signed_in_refusal_offers_sign_out", async () => {
  vi.spyOn(window, "confirm").mockReturnValue(true);
  account.accountSignInTerminal.mockRejectedValue(C.signedInAlready);
  await mount({ connection: P.two.id, place: "row" });
  const { dialog } = await openChooser();
  await click(entry(E.two));
  await waitFor(() => expect(statusLine(dialog)).toHaveTextContent(C.signedInAlready));
  expect(chooser()).toBeInTheDocument();
  await waitFor(() => expect(focused()).toBe(entry(E.two)));
  expect(opener.open).not.toHaveBeenCalled();
  const signOut = within(dialog).getByRole("button", { name: /^Sign out/ });
  expect(signOut).toBeEnabled();
  await click(signOut);
  await waitFor(() => expect(account.accountSignOut).toHaveBeenCalledWith(P.two.id));
});

test("an_own_row_opens_its_tab_and_guide", async () => {
  account.agentsOwnSignIn.mockResolvedValue({ ptyId: PTY, title: "Sign in: gemini" });
  await mount({ own: "gemini", place: "row" });
  await openChooser();
  await click(entry(E.gemini));
  await waitFor(() => expect(account.agentsOwnSignIn).toHaveBeenCalledWith("gemini"));
  expect(account.agentsOwnSignIn).toHaveBeenCalledTimes(1);
  await waitFor(() => expect(opener.open).toHaveBeenCalledWith(PTY, "Sign in: gemini"));
  await chooserGone();
  expect(await screen.findByRole("heading", { name: OWN_TITLE("gemini") })).toBeInTheDocument();
  expect(account.accountSignInTerminal).not.toHaveBeenCalled();
  expect(account.accountSignIn).not.toHaveBeenCalled();
});

test("a_failure_shows_in_the_status", async () => {
  account.agentsOwnSignIn.mockRejectedValue(C.notFound);
  await mount({ connection: "inherit", place: "row" });
  const { dialog } = await openChooser();
  await click(entry(E.copilot));
  await waitFor(() => expect(statusLine(dialog)).toHaveTextContent(C.notFound));
  expect(chooser()).toBeInTheDocument();
  await waitFor(() => expect(focused()).toBe(entry(E.copilot)));
  expect(entry(E.copilot)).not.toHaveAttribute("aria-busy", "true");
  expect(within(dialog).queryByRole("button", { name: /^Sign out/ })).toBeNull();
  expect(opener.open).not.toHaveBeenCalled();
  expect(screen.queryByRole("heading", { name: OWN_TITLE("copilot") })).toBeNull();
});

test("the_card_offers_somewhere_else", async () => {
  await mount({ connection: "inherit", place: "card", onSignedIn: vi.fn() });
  for (const choice of CHOICES) {
    expect(await screen.findByRole("button", { name: choice.label })).toBeEnabled();
  }
  await openChooser(document.body, /^Sign in somewhere else…$/);
  await waitFor(() => expect(focused()).toBe(entry(E.default)));
  expect(account.accountSignIn).not.toHaveBeenCalled();
  await click(within(chooser()).getByRole("button", { name: "Close" }));
  await chooserGone();
  expect(screen.getByRole("button", { name: CHOICES[0].label })).toBeEnabled();
});

let seq = 0;
const push = (sessionKey: string, event: Record<string, unknown>) =>
  act(() => {
    seq += 1;
    listeners.agentEvent?.({ sessionKey, event: event as never, ...{ seq } });
  });

test("an_agent_connection_session_card_opens_the_chooser", async () => {
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  mocks.agentAuthenticate = vi.fn().mockResolvedValue(undefined);
  const { ChatView } = await import("../../src/chat/ChatView");
  const { TerminalOpener } = await import("../../src/workspace/terminalOpener");
  render(
    <TerminalOpener.Provider value={opener}>
      <ChatView sessionKey="k-fake-card" title="Fake chat" cwd="/fake/work" />
    </TerminalOpener.Provider>,
  );
  await push("k-fake-card", { kind: "authRequired", methods: [], account: P.one.id });
  await waitFor(() =>
    expect(chooserOpen() || signInButton() !== null, "the card offers a sign-in").toBe(true),
  );
  if (!chooserOpen()) await openChooser();
  await waitFor(() => expect(focused()).toBe(entry(E.one)));
  for (const choice of CHOICES) {
    expect(screen.queryByRole("button", { name: choice.label })).toBeNull();
  }
  expect(mocks.agentAuthenticate).not.toHaveBeenCalled();
  await click(entry(E.one));
  await waitFor(() => expect(account.accountSignInTerminal).toHaveBeenCalledTimes(1));
  expect(account.accountSignInTerminal.mock.calls[0][0]).toBe(P.one.id);
  await waitFor(() => expect(opener.open).toHaveBeenCalledWith(PTY, "Sign in: codex-acp"));
  expect(await screen.findByRole("heading", { name: GUIDE })).toBeInTheDocument();
});

test("the_card_s_sign_in_starts_the_chat_again", async () => {
  vi.useFakeTimers({
    shouldAdvanceTime: true,
    toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "Date"],
  });
  const onSignedIn = vi.fn();
  await mount({ connection: P.one.id, place: "card", onSignedIn });
  await openChooser();
  await click(entry(E.one));
  await screen.findByRole("heading", { name: GUIDE });
  const poll = async () => {
    await act(async () => {
      await vi.advanceTimersByTimeAsync(ACCOUNT_STATUS_POLL_MS + 100);
    });
    await flush();
  };
  await poll();
  expect(onSignedIn).not.toHaveBeenCalled();
  account.accountAuthStatus.mockImplementation((connection: string) =>
    Promise.resolve(
      connection === P.one.id
        ? status("signedIn")
        : (WORLD.statuses[connection] ?? status("signedOut")),
    ),
  );
  await poll();
  await waitFor(() => expect(onSignedIn).toHaveBeenCalledTimes(1));
  await poll();
  await poll();
  expect(onSignedIn).toHaveBeenCalledTimes(1);
});

test("a_tab_choice_waits_busy_in_the_chooser", async () => {
  const own = deferred<{ ptyId: string; title: string }>();
  account.agentsOwnSignIn.mockReturnValue(own.promise);
  await mount({ connection: "inherit", place: "row" });
  await openChooser();
  await click(entry(E.copilot));
  await waitFor(() => expect(entry(E.copilot)).toHaveAttribute("aria-busy", "true"));
  await flush();
  expect(chooser()).toBeInTheDocument();
  expect(opener.open).not.toHaveBeenCalled();
  await act(async () => own.resolve({ ptyId: PTY, title: "Sign in: copilot" }));
  await chooserGone();
  await waitFor(() => expect(opener.open).toHaveBeenCalledWith(PTY, "Sign in: copilot"));
  cleanup();

  resetAll();
  const tabbed = deferred<{ ptyId: string; title: string; login: boolean }>();
  account.accountSignInTerminal.mockReturnValue(tabbed.promise);
  await mount({ connection: P.one.id, place: "row" });
  await openChooser();
  await click(entry(E.one));
  await waitFor(() => expect(entry(E.one)).toHaveAttribute("aria-busy", "true"));
  expect(chooser()).toBeInTheDocument();
  await act(async () => tabbed.resolve({ ptyId: PTY, title: "Sign in: codex-acp", login: false }));
  await chooserGone();
  await waitFor(() => expect(opener.open).toHaveBeenCalledWith(PTY, "Sign in: codex-acp"));
});

test("the_list_button_opens_on_the_first_entry", async () => {
  await mount({ place: "list", onNewConnection: vi.fn() });
  expect(await screen.findByRole("button", { name: C.somewhereElse })).toBeEnabled();
  const { dialog } = await openChooser(document.body, /^Sign in somewhere else…$/);
  const first = inOrder(
    [E.default, E.sub, E.one, E.newKimi, E.copilot].map((name) => entry(name, dialog)),
  )[0];
  expect(first).toBe(entry(E.default));
  await waitFor(() => expect(focused()).toBe(first));
  await key("Escape");
  await chooserGone();
  await waitFor(() =>
    expect(focused()).toBe(screen.getByRole("button", { name: C.somewhereElse })),
  );
});
