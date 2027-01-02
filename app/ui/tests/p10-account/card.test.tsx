import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { TerminalOpener } from "../../src/workspace/terminalOpener";
import { chooseWhere, offer, SIGN_IN } from "../helpers/chooser";
import { listeners, mocks, resetApi } from "../workspace/helpers";
import {
  account,
  CHOICES,
  emit,
  flush,
  LOGIN_ID,
  ROUTED_HOST,
  resetAccount,
  status,
  waitText,
} from "./helpers";

const calls = vi.hoisted(() => [] as { name: string; args: unknown[] }[]);

vi.mock("../../src/api", async () => {
  const base = (await import("../workspace/helpers")).createApiMock() as Record<
    string,
    (...args: unknown[]) => unknown
  >;
  return new Proxy(
    {},
    {
      get: (_t, name: string) => {
        if (name === "then" || name === "__esModule") return undefined;
        return (...args: unknown[]) => {
          calls.push({ name, args });
          return base[name](...args);
        };
      },
      has: (_t, name: string) => name in base,
    },
  );
});
vi.mock("../../src/agents/agentsApi", () => ({
  agentsPickProgram: vi.fn(),
  agentsClearProgram: vi.fn(),
  agentsAddCustom: vi.fn(),
  agentsUpdateCustom: vi.fn(),
  agentsRemoveCustom: vi.fn(),
  agentsForget: vi.fn(),
  agentsDescribe: vi.fn(),
}));
vi.mock("../../src/profiles/accountApi", async () => (await import("./helpers")).accountApiMock());

const api = await import("../../src/api");
const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

const opener = { open: vi.fn(), focus: vi.fn() };
const WAITING = "Waiting for you to finish in the browser…";
const RESTART = /^agent(Start|Authenticate|Restart|Resume|Prompt|Retry)/;

const card = (connection: string, onSignedIn = vi.fn()) => {
  render(
    <TerminalOpener.Provider value={opener}>
      <AccountSignIn connection={connection} place="card" onSignedIn={onSignedIn} />
    </TerminalOpener.Provider>,
  );
  return onSignedIn;
};

let seq = 0;
const push = (sessionKey: string, event: Record<string, unknown>) =>
  act(() => {
    seq += 1;
    listeners.agentEvent?.({ sessionKey, event: event as never, ...{ seq } });
  });

const chat = (key: string) =>
  render(
    <TerminalOpener.Provider value={opener}>
      <ChatView
        sessionKey={key}
        title="Fake chat"
        cwd="/fake/work"
        onStartAgain={() => void api.agentStart({ cwd: "/fake/work" } as never)}
      />
    </TerminalOpener.Provider>,
  );

const accountRequired = (connection: string) => ({
  kind: "authRequired",
  methods: [],
  account: connection,
});

const inlineChoices = () =>
  CHOICES.filter((c) => screen.queryByRole("button", { name: c.label }) !== null);

const signInButton = () => screen.queryByRole("button", { name: SIGN_IN });

const restartsSince = (from: number) => calls.slice(from).filter((c) => RESTART.test(c.name));

beforeEach(() => {
  resetApi();
  offer("acct-fake-1");
  resetAccount();
  calls.length = 0;
  opener.open.mockReset();
  localStorage.clear();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  mocks.agentAuthenticate = vi.fn().mockResolvedValue(undefined);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("the_card_signs_in_and_restarts", async () => {
  const onSignedIn = card("acct-fake-1");
  await waitFor(() => expect(account.accountAuthStatus).toHaveBeenCalledWith("acct-fake-1"));
  const button = await screen.findByRole("button", { name: /^Sign in/ });
  expect(inlineChoices()).toEqual([]);
  await act(async () => {
    fireEvent.click(button);
  });
  await chooseWhere();
  const dialog = await screen.findByRole("dialog");
  expect(account.accountSignInChoices).toHaveBeenCalledWith("acct-fake-1");
  await act(async () => {
    fireEvent.click(await within(dialog).findByRole("button", { name: CHOICES[0].label }));
  });
  expect(account.accountSignIn).toHaveBeenCalledWith("acct-fake-1", CHOICES[0].id);
  expect(onSignedIn).not.toHaveBeenCalled();
  await emit({ loginId: LOGIN_ID, phase: "done" });
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(onSignedIn).toHaveBeenCalledTimes(1);
  cleanup();

  resetAccount();
  chat("k-card");
  push("k-card", accountRequired("acct-fake-1"));
  const inCard = await screen.findByRole("button", { name: /^Sign in/ });
  expect(account.accountAuthStatus).toHaveBeenCalledWith("acct-fake-1");
  await act(async () => {
    fireEvent.click(inCard);
  });
  await chooseWhere();
  const panel = await screen.findByRole("dialog");
  await act(async () => {
    fireEvent.click(await within(panel).findByRole("button", { name: CHOICES[1].label }));
  });
  expect(account.accountSignIn).toHaveBeenCalledWith("acct-fake-1", CHOICES[1].id);
  const before = calls.length;
  await emit({ loginId: LOGIN_ID, phase: "done" });
  await waitFor(() => expect(restartsSince(before)).not.toEqual([]));
});

test("first_run_opens_the_choices_in_the_card", async () => {
  card("inherit");
  for (const choice of CHOICES) {
    expect(await screen.findByRole("button", { name: choice.label })).toBeEnabled();
  }
  expect(account.accountAuthStatus).toHaveBeenCalledWith("inherit");
  expect(account.accountSignInChoices).toHaveBeenCalledWith("inherit");
  expect(signInButton()).toBeNull();
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: CHOICES[2].label }));
  });
  expect(account.accountSignIn).toHaveBeenCalledWith("inherit", CHOICES[2].id);
  await waitText(WAITING);
  // The run ends here, so the next card finds no sign-in in progress for the connection.
  await emit({ loginId: LOGIN_ID, phase: "failed", message: "Cancelled" });
  cleanup();

  resetAccount();
  chat("k-first");
  push("k-first", accountRequired("inherit"));
  expect(await screen.findByRole("button", { name: CHOICES[0].label })).toBeEnabled();
  expect(account.accountAuthStatus).toHaveBeenCalledWith("inherit");
  expect(account.accountSignIn).not.toHaveBeenCalled();
});

test("first_run_sends_the_kept_message_after_sign_in", async () => {
  let onSignedIn = card("inherit");
  let choice = await screen.findByRole("button", { name: CHOICES[0].label });
  await act(async () => {
    fireEvent.click(choice);
  });
  await emit({ loginId: LOGIN_ID, phase: "url", url: "https://example.invalid/fake" });
  await flush();
  expect(onSignedIn).not.toHaveBeenCalled();
  await emit({ loginId: LOGIN_ID, phase: "done" });
  await waitFor(() => expect(onSignedIn).toHaveBeenCalledTimes(1));
  cleanup();

  resetAccount();
  onSignedIn = card("inherit");
  choice = await screen.findByRole("button", { name: CHOICES[0].label });
  await act(async () => {
    fireEvent.click(choice);
  });
  await emit({ loginId: LOGIN_ID, phase: "failed", message: "Fake login ended early" });
  await waitText("Fake login ended early");
  expect(onSignedIn).not.toHaveBeenCalled();
  cleanup();

  resetAccount();
  const KEPT = "Fake first question for the agent";
  chat("k-kept");
  push("k-kept", { kind: "promptsReturned", prompts: [{ text: KEPT }] });
  push("k-kept", accountRequired("inherit"));
  choice = await screen.findByRole("button", { name: CHOICES[0].label });
  await act(async () => {
    fireEvent.click(choice);
  });
  const before = calls.length;
  expect(restartsSince(0).filter((c) => JSON.stringify(c.args).includes(KEPT))).toEqual([]);
  await emit({ loginId: LOGIN_ID, phase: "done" });
  await waitFor(() => expect(restartsSince(before)).not.toEqual([]));
});

test("configured_sessions_keep_the_error", async () => {
  account.accountAuthStatus.mockResolvedValue(status("signedOut", null, ROUTED_HOST));
  card("inherit");
  await waitFor(() => expect(account.accountAuthStatus).toHaveBeenCalledWith("inherit"));
  await flush();
  expect(inlineChoices()).toEqual([]);
  expect(account.accountSignIn).not.toHaveBeenCalled();
  cleanup();

  for (const [connection, answer] of [
    ["acct-fake-1", status("signedOut")],
    ["inherit", status("unknown")],
    ["inherit", status("notChecked")],
  ] as const) {
    resetAccount();
    account.accountAuthStatus.mockResolvedValue(answer);
    card(connection);
    expect(await screen.findByRole("button", { name: /^Sign in/ })).toBeEnabled();
    await flush();
    expect(inlineChoices()).toEqual([]);
    expect(account.accountSignIn).not.toHaveBeenCalled();
    cleanup();
  }

  resetAccount();
  chat("k-methods");
  push("k-methods", {
    kind: "authRequired",
    methods: [{ id: "fake-key", name: "Fake key sign-in", description: null, terminal: false }],
  });
  await screen.findByRole("heading", { name: "Sign in to the agent" });
  await flush();
  expect(inlineChoices()).toEqual([]);
  expect(account.accountAuthStatus).not.toHaveBeenCalled();
});
