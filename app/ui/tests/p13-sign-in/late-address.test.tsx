import { act, cleanup, render, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ACCOUNT_STATUS_POLL_MS } from "../../src/releaseLimits";
import { TerminalOpener } from "../../src/workspace/terminalOpener";
import { chooseWhere } from "../helpers/chooser";
import { emit } from "../p10-account/helpers";
import {
  account,
  click,
  clipboard,
  codeSpans,
  dialog,
  flush,
  fresh,
  guide,
  openCodePart,
  opener,
  PRINTED,
  PRINTED_2,
  PTY,
  pageText,
  resetAll,
  signInButton,
  T,
  TAB_TITLE,
  tab,
  waitText,
} from "../p11-sign-in/harness";
import { mocks } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () => {
  const h = await import("../p10-account/helpers");
  const w = await import("../workspace/helpers");
  return {
    ...h.accountApiMock(),
    accountSignInUrl: (...args: unknown[]) => w.mocks.accountSignInUrl?.(...args),
  };
});

const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

const LATE = "login-fake-late";

const row = (connection: string) =>
  render(
    <TerminalOpener.Provider value={opener}>
      <AccountSignIn connection={connection} place="row" />
    </TerminalOpener.Provider>,
  );

// The core hands this window a login already running, whose url event went out before it listened.
const joinLate = async (loginId = LATE) => {
  account.accountSignInChoices.mockResolvedValue([{ id: "plain", label: "Sign in" }]);
  account.accountSignIn.mockResolvedValue({ loginId });
  const connection = fresh();
  row(connection);
  await waitText("Not signed in");
  await click(signInButton() as HTMLElement);
  await chooseWhere();
  await waitFor(() => expect(account.accountSignIn).toHaveBeenCalledWith(connection, "plain"));
  await waitText(T.waiting, dialog());
  return connection;
};

const copyAddress = async () => {
  const writeText = vi.fn().mockResolvedValue(undefined);
  clipboard({ writeText, readText: vi.fn().mockResolvedValue("") });
  await click(within(dialog()).getByRole("button", { name: "Copy address" }));
  return writeText;
};

beforeEach(() => {
  resetAll();
  mocks.accountSignInUrl = vi.fn().mockResolvedValue(PRINTED);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

test("a_late_code_part_shows_the_url", async () => {
  await joinLate();
  await waitFor(() => expect(mocks.accountSignInUrl).toHaveBeenCalledTimes(1));
  expect(mocks.accountSignInUrl).toHaveBeenCalledWith(LATE);
  await openCodePart();
  await waitText(T.step4, dialog());
  expect(pageText(dialog())).toContain(T.step4End);
  await waitFor(() => expect(codeSpans(dialog())).toContain(PRINTED));
  const writeText = await copyAddress();
  expect(writeText).toHaveBeenCalledWith(PRINTED);
  expect(within(dialog()).getByRole("button", { name: T.again })).toBeEnabled();
  await flush();
  expect(mocks.accountSignInUrl).toHaveBeenCalledTimes(1);
});

test("no_url_keeps_the_waiting_line", async () => {
  mocks.accountSignInUrl = vi.fn().mockResolvedValue(null);
  await joinLate();
  await waitFor(() => expect(mocks.accountSignInUrl).toHaveBeenCalledTimes(1));
  await flush();
  expect(pageText(dialog())).toContain(T.waiting);
  await openCodePart();
  expect(pageText(dialog())).toContain(T.step3);
  expect(pageText(dialog())).not.toContain(T.step4);
  expect(pageText(dialog())).not.toContain("example.invalid");
  expect(within(dialog()).queryByRole("button", { name: "Copy address" })).toBeNull();

  await emit({ loginId: LATE, phase: "url", url: PRINTED });
  await waitText(T.step4, dialog());
  expect(codeSpans(dialog())).toContain(PRINTED);
  expect(mocks.accountSignInUrl).toHaveBeenCalledTimes(1);
});

test("a_live_event_wins", async () => {
  await joinLate();
  await openCodePart();
  await waitFor(() => expect(codeSpans(dialog())).toContain(PRINTED));
  await emit({ loginId: LATE, phase: "url", url: PRINTED_2 });
  await waitFor(() => expect(codeSpans(dialog())).toContain(PRINTED_2));
  expect(pageText(dialog())).not.toContain(PRINTED);
  expect(await copyAddress()).toHaveBeenCalledWith(PRINTED_2);
  cleanup();

  let answer: (url: string | null) => void = () => {};
  mocks.accountSignInUrl = vi.fn(
    () =>
      new Promise<string | null>((resolve) => {
        answer = resolve;
      }),
  );
  const later = `${LATE}-2`;
  await joinLate(later);
  await waitFor(() => expect(mocks.accountSignInUrl).toHaveBeenCalledWith(later));
  await emit({ loginId: later, phase: "url", url: PRINTED_2 });
  await openCodePart();
  await waitFor(() => expect(codeSpans(dialog())).toContain(PRINTED_2));
  await act(async () => {
    answer(PRINTED);
  });
  await flush();
  expect(codeSpans(dialog())).toContain(PRINTED_2);
  expect(pageText(dialog())).not.toContain(PRINTED);
});

test("the_tab_guide_is_unchanged", async () => {
  vi.useFakeTimers({
    shouldAdvanceTime: true,
    toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "Date"],
  });
  mocks.accountSignInUrl = vi.fn().mockResolvedValue(PRINTED_2);
  account.accountSignInTabState.mockResolvedValue(tab({ address: PRINTED }));
  account.accountSignInChoices.mockResolvedValue([]);
  account.accountSignInTerminal.mockResolvedValue({ ptyId: PTY, title: TAB_TITLE, login: true });
  row(fresh());
  await waitText("Not signed in");
  await click(signInButton() as HTMLElement);
  await chooseWhere();
  await waitFor(() => expect(guide()).not.toBeNull());
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ACCOUNT_STATUS_POLL_MS + 100);
  });
  await flush();
  const region = guide() as HTMLElement;
  await waitFor(() => expect(codeSpans(region)).toContain(PRINTED));
  expect(pageText(region)).not.toContain(PRINTED_2);
  const writeText = vi.fn().mockResolvedValue(undefined);
  clipboard({ writeText, readText: vi.fn().mockResolvedValue("") });
  await click(within(region).getByRole("button", { name: "Copy address" }));
  expect(writeText).toHaveBeenCalledWith(PRINTED);
  expect(mocks.accountSignInUrl).not.toHaveBeenCalled();
});
