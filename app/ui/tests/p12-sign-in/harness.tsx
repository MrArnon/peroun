import { act, render, screen, waitFor, within } from "@testing-library/react";
import { expect, vi } from "vitest";
import { TerminalOpener } from "../../src/workspace/terminalOpener";
import { chooseWhere } from "../helpers/chooser";
import { emit, LOGIN_ID, status } from "../p10-account/helpers";
import {
  account,
  choose,
  click,
  dialog,
  field,
  flush,
  fresh,
  guide,
  openCodePart,
  opener,
  PRINTED,
  signInButton,
  T,
  TAB_TITLE,
  type TabState,
  tab,
  waitText,
} from "../p11-sign-in/harness";
import { mocks } from "../workspace/helpers";

export const STEP_MS = 5_000;
export const KEEP_MS = 60_000;
export const ENDED_CLASS = "sign-in-guide-ended";

let n = 0;
// The follow-up is kept per tab for the whole module, so each case signs in through a tab of its own.
export const freshPty = (): string => {
  n += 1;
  return `pty-fake-p12-${n}`;
};

type AccountSignInView = typeof import("../../src/profiles/AccountSignIn").default;

export const mountRow = (View: AccountSignInView, connection: string = fresh()) => {
  const onSignedIn = vi.fn();
  const view = render(
    <TerminalOpener.Provider value={opener}>
      <View connection={connection} place="row" onSignedIn={onSignedIn} />
    </TerminalOpener.Provider>,
  );
  return { connection, onSignedIn, ...view };
};

// The agent offers no hidden sign-in, so "Sign in…" opens the terminal tab `ptyId` at once.
export const openGuide = async (View: AccountSignInView, ptyId: string = freshPty()) => {
  account.accountSignInChoices.mockResolvedValue([]);
  account.accountSignInTerminal.mockResolvedValue({ ptyId, title: TAB_TITLE, login: true });
  mocks.ptyList = vi
    .fn()
    .mockResolvedValue([{ id: ptyId, sessionId: "", exited: null, title: TAB_TITLE }]);
  const mounted = mountRow(View);
  await waitText("Not signed in");
  await click(signInButton() as HTMLElement);
  await chooseWhere();
  await waitFor(() => expect(guide()).not.toBeNull());
  await flush();
  return { ...mounted, ptyId, region: () => guide() as HTMLElement };
};

// The hidden run printed its address and the code part is open.
export const atTheCode = async (View: AccountSignInView) => {
  const mounted = mountRow(View);
  await waitFor(() => expect(signInButton()).not.toBeNull());
  await click(signInButton() as HTMLElement);
  await chooseWhere();
  await screen.findByRole("dialog");
  await choose();
  await waitText(T.waiting, dialog());
  await emit({ loginId: LOGIN_ID, phase: "url", url: PRINTED });
  await openCodePart();
  return { ...mounted, input: field(dialog()) as HTMLInputElement };
};

export const endedLine = (region: HTMLElement) =>
  region.querySelector(`.${ENDED_CLASS}`) as HTMLElement | null;

export const advance = async (ms: number) => {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
};

// Records when each tab-state call came in and answers through `answer`.
export const recordTabState = (answer: (at: number) => Promise<TabState>) => {
  const times: number[] = [];
  account.accountSignInTabState.mockImplementation(() => {
    const at = Date.now();
    times.push(at);
    return answer(at);
  });
  return times;
};

// Every status answer reads signed in; `at` is the time of the first one, the guide's signed-in read.
export const signInNow = () => {
  const seen: { at: number | null } = { at: null };
  account.accountAuthStatus.mockImplementation(async () => {
    seen.at ??= Date.now();
    return status("signedIn", "subscription");
  });
  return seen;
};

export const notSignedIn = () => account.accountAuthStatus.mockResolvedValue(status("signedOut"));

export const waitingTab = () => Promise.resolve(tab({ atPrompt: true }));

export const startAgain = (region: HTMLElement) =>
  within(region).getByRole("button", { name: "Start again" });

export { tab };
