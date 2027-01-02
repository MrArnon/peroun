// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, type Mock, vi } from "vitest";
import type { PtyExit } from "../../src/api";
import { offer, SIGN_IN } from "../helpers/chooser";
import {
  account,
  accountListeners,
  CHOICES,
  flush,
  pageText,
  resetAccount,
  waitText,
} from "../p10-account/helpers";
import { mocks, resetApi } from "../workspace/helpers";

const fixtures: string = fileURLToPath(
  new URL("../../../../fixtures/release-1-1-1/account/", import.meta.url),
);
const pipes: string = readFileSync(`${fixtures}login-pipes.txt`, "utf8");

// The address the agent prints after its "visit" line: the page that shows a code.
export const PRINTED: string =
  pipes.match(/https:\/\/example\.invalid\/oauth\/authorize\?z-FAKE_CHALLENGE_0000/)?.[0] ?? "";
export const PRINTED_2 = "https://example.invalid/oauth/authorize?z-FAKE_CHALLENGE_0002";
export const CODE = "FAKE_CODE_0000#FAKE_STATE_0000";
export const AGENT = "fake-agent";
export const TAB_TITLE = `Sign in: ${AGENT}`;
export const PTY = "pty-fake-guide-1";
export const PTY_2 = "pty-fake-guide-2";

export const T = {
  title: "Sign in to the agent",
  waiting: "Waiting for you to finish in the browser…",
  line: "A sign-in page opened in your browser. Approve the sign-in there; this closes on its own.",
  again: "Open the page again",
  toggle: "The page shows a code instead?",
  step1: "After you approve, the page shows a sign-in code with a Copy button. Press Copy.",
  step2: "Press Paste, or paste the code into the field, then press Enter.",
  step3:
    "Peroun types the code into the waiting sign-in and presses Enter. When the agent says you are signed in, this closes, the connection reads Signed in, and a session waiting for the sign-in starts.",
  step4: "No page opened? Open this address in your browser:",
  step4End: "It shows the code to paste here.",
  field: "Paste the code",
  clipboardRefused: "Peroun could not read the clipboard; paste into the field and press Enter.",
  checking: "Checking the code…",
  refused:
    "The agent did not accept the code. It may be mistyped, or older than the page allows. Start again for a new page.",
  notACode: "This does not look like a sign-in code.",
  notWaiting: "The sign-in is not waiting for a code.",
  newPage: "A new sign-in page opened; use that one.",
  slow: "The agent did not answer; try again.",
  signingIn: "Signing in…",
} as const;

export const G = {
  region: "Finish signing in",
  heading: "Finish signing in in the terminal",
  opened: `Peroun opened the agent's own sign-in in the terminal tab Sign in: ${AGENT}.`,
  slashLogin: "In the terminal, type /login and press Enter.",
  step1:
    "Approve the sign-in in the browser page the agent opened. If none opened, open the address the terminal prints after “If the browser didn't open, visit:”, shown here too:",
  step1End: "Use the newest page; an earlier one no longer works.",
  step2: "If the page then shows a sign-in code, press its Copy button.",
  step3: "Press Paste, or paste it here, then press Enter:",
  step3End:
    "Peroun types it at the terminal's “Paste code here if prompted >” line and presses Enter. You can also click the terminal, paste the code there and press Enter.",
  step4:
    "When the agent says you are signed in, this closes and the connection reads Signed in. If the terminal says the code was wrong or has expired, press Start again.",
  noField: "Paste the code in the terminal and press Enter.",
  ended: "The sign-in in the terminal ended without signing in.",
  tabRefusal: "Paste it in the terminal",
} as const;

export const opener = { open: vi.fn(), focus: vi.fn() };

let n = 0;
// The page keeps a sign-in in progress per connection, so each case uses a connection of its own.
export const fresh = (): string => {
  n += 1;
  offer(`acct-fake-${n}`);
  return `acct-fake-${n}`;
};

export type TabState = {
  address: string | null;
  atPrompt: boolean;
  refused: boolean;
  ended: boolean;
  code: number | null;
};
export const tab = (over: Partial<TabState> = {}): TabState => ({
  address: null,
  atPrompt: true,
  refused: false,
  ended: false,
  code: null,
  ...over,
});

const exits = new Set<(p: PtyExit) => void>();

// Keeps whatever subscribed outside a mounted part, so a record kept by the page still hears.
export const resetAll = () => {
  const kept = [...accountListeners];
  resetApi();
  resetAccount();
  for (const cb of kept) accountListeners.add(cb);
  account.accountSignInTabState.mockResolvedValue(tab());
  account.accountSignInTerminal.mockResolvedValue({ ptyId: PTY, title: TAB_TITLE, login: true });
  mocks.ptyList = vi
    .fn()
    .mockResolvedValue([{ id: PTY, sessionId: "", exited: null, title: TAB_TITLE }]);
  mocks.onPtyExit = vi.fn((cb: (p: PtyExit) => void) => {
    exits.add(cb);
    return Promise.resolve(() => {
      exits.delete(cb);
    });
  });
  opener.open.mockReset();
  opener.focus.mockReset();
  localStorage.clear();
  sessionStorage.clear();
};

export const ptyExited = (id: string, code: number | null) =>
  act(async () => {
    for (const cb of [...exits]) cb({ id, code });
    await new Promise((r) => setTimeout(r, 20));
  });

export const click = (el: Element) =>
  act(async () => {
    fireEvent.click(el);
  });

export const dialog = () => screen.getByRole("dialog");
export const dialogGone = () => waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
export const signInButton = (root: HTMLElement = document.body) =>
  within(root).queryByRole("button", { name: SIGN_IN });

export const field = (root: HTMLElement = document.body) =>
  within(root).queryByRole("textbox", { name: T.field }) as HTMLInputElement | null;

// The code part is folded while its field is absent, hidden, or inside a closed disclosure.
export const folded = (): boolean => {
  const toggle = screen.getByText(T.toggle);
  const control = toggle.closest("button");
  if (control?.getAttribute("aria-expanded") === "true") return false;
  const input = field();
  if (!input) return true;
  const details = input.closest("details");
  return details ? !details.open : control?.getAttribute("aria-expanded") === "false";
};

export const openCodePart = async () => {
  const toggle = screen.getByText(T.toggle);
  await click(toggle.closest("summary, button") ?? toggle);
  await waitFor(() => expect(field()).not.toBeNull());
  await flush();
};

// Presses Enter in the field; a form that sends on submit is submitted the way a browser would.
export const pressEnter = async (input: HTMLInputElement, sent: Mock) => {
  const before = sent.mock.calls.length;
  await act(async () => {
    fireEvent.keyDown(input, { key: "Enter", code: "Enter", keyCode: 13 });
  });
  await flush();
  if (sent.mock.calls.length === before && input.form) {
    await act(async () => {
      fireEvent.submit(input.form as HTMLFormElement);
    });
    await flush();
  }
};

export const type = (input: HTMLInputElement, value: string) =>
  act(async () => {
    fireEvent.change(input, { target: { value } });
  });

export const choose = async (label: string = CHOICES[0].label) => {
  const button = await within(dialog()).findByRole("button", { name: label });
  await click(button);
};

export const clipboard = (api: Record<string, unknown> | undefined) =>
  Object.defineProperty(navigator, "clipboard", { value: api, configurable: true });

export const stored = () =>
  [localStorage, sessionStorage]
    .flatMap((s) => Object.keys(s).map((k) => `${k}=${s.getItem(k)}`))
    .join("\n");

export const codeSpans = (root: Element = document.body) =>
  Array.from(root.querySelectorAll("code")).map((c) => (c.textContent ?? "").trim());

export const guide = () => screen.queryByRole("region", { name: G.region });

export { account, CHOICES, flush, pageText, waitText };
