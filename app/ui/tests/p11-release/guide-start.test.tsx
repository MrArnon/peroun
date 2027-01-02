import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ACCOUNT_STATUS_POLL_MS } from "../../src/releaseLimits";
import { chooseWhere, offer } from "../helpers/chooser";
import { account, flush, resetAccount, status } from "../p10-account/helpers";
import { listeners, live } from "../workspace/helpers";
import { ALPHA, mocks, renderApp, resetAll } from "./harness";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p10-account/helpers")).accountApiMock(),
);

await import("../../src/api");
await import("../../src/profiles/accountApi");

const CONNECTION = "acct-fake-guide";
const PTY = "pty-fake-guide-start";
const TITLE = "Sign in: fake-agent";
const CODE = "FAKE_CODE_0000#FAKE_STATE_0000";
const FIRST = "first fake message";
const GUIDE = "Finish signing in";

let seq = 0;
const push = (sessionKey: string, event: Record<string, unknown>) =>
  act(() => {
    seq += 1;
    listeners.agentEvent?.({ sessionKey, event: event as never, ...{ seq } });
  });

const poll = async () => {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ACCOUNT_STATUS_POLL_MS + 100);
  });
  await flush();
};

const guide = () => screen.queryByRole("region", { name: GUIDE });

beforeEach(() => {
  vi.useFakeTimers({
    shouldAdvanceTime: true,
    toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "Date"],
  });
  resetAll();
  resetAccount();
  account.accountSignInChoices.mockResolvedValue([]);
  account.accountSignInTerminal.mockResolvedValue({ ptyId: PTY, title: TITLE, login: true });
  account.accountSignInTabState.mockResolvedValue({
    address: "https://example.invalid/oauth/authorize?z-FAKE_CHALLENGE_0000",
    atPrompt: true,
    refused: false,
    ended: false,
    code: null,
  });
  mocks.ptyList.mockResolvedValue([{ id: PTY, sessionId: "", exited: null, title: TITLE }]);
  offer(CONNECTION);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

test("the_guide_starts_the_waiting_session_end_to_end", async () => {
  mocks.agentList.mockResolvedValue([live("k1", ALPHA, "ready")]);
  mocks.agentStart.mockResolvedValue("k2");
  await renderApp();
  await screen.findByRole("tab", { name: /alpha/ });
  push("k1", { kind: "authRequired", methods: [], account: CONNECTION });
  push("k1", { kind: "promptsReturned", prompts: [{ text: FIRST }] });

  // The start card's sign-in: the agent offers no hidden one, so a sign-in tab opens with the guide.
  const signIn = await screen.findByRole("button", { name: /^Sign in/ });
  await act(async () => {
    fireEvent.click(signIn);
  });
  await chooseWhere();
  await waitFor(() => expect(account.accountSignInTerminal).toHaveBeenCalledTimes(1));
  expect(account.accountSignInTerminal.mock.calls[0][0]).toBe(CONNECTION);
  expect(await screen.findByRole("tab", { name: new RegExp(TITLE) })).toBeInTheDocument();
  await waitFor(() => expect(guide()).not.toBeNull());
  expect(mocks.agentStart).not.toHaveBeenCalled();

  // Lane B's field sends the code to the core's tab command; the status still reads signed out.
  const region = guide() as HTMLElement;
  const field = within(region).getByRole("textbox", { name: "Paste the code" });
  await act(async () => {
    fireEvent.change(field, { target: { value: CODE } });
  });
  await act(async () => {
    fireEvent.keyDown(field, { key: "Enter", code: "Enter", keyCode: 13 });
  });
  await flush();
  if (account.accountSignInTabCode.mock.calls.length === 0 && (field as HTMLInputElement).form) {
    await act(async () => {
      fireEvent.submit((field as HTMLInputElement).form as HTMLFormElement);
    });
    await flush();
  }
  expect(account.accountSignInTabCode).toHaveBeenCalledWith(PTY, CODE);
  await poll();
  expect(guide()).not.toBeNull();
  expect(mocks.agentStart).not.toHaveBeenCalled();

  // The guide's next status ask reads signed in: it closes and the waiting session starts.
  account.accountAuthStatus.mockResolvedValue(status("signedIn", "subscription"));
  await poll();
  await waitFor(() => expect(guide()).toBeNull());
  expect(account.accountAuthStatus).toHaveBeenCalledWith(CONNECTION, true);
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(1));
  const start = mocks.agentStart.mock.calls[0][0] as Record<string, unknown>;
  expect(start.cwd).toBe(ALPHA);
  expect("resumeId" in start, "a new session, not the unanswered one resumed").toBe(false);
  await waitFor(() => expect(mocks.agentPrompt).toHaveBeenCalledWith("k2", FIRST));
  expect(mocks.agentPrompt).toHaveBeenCalledTimes(1);
  expect(mocks.agentClose).toHaveBeenCalledWith("k1");
});
