import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { TerminalOpener } from "../../src/workspace/terminalOpener";
import { chooseWhere } from "../helpers/chooser";
import { emit, LOGIN_ID, status } from "../p10-account/helpers";
import {
  account,
  CHOICES,
  CODE,
  choose,
  click,
  clipboard,
  dialog,
  dialogGone,
  field,
  flush,
  fresh,
  openCodePart,
  opener,
  PRINTED,
  pageText,
  pressEnter,
  resetAll,
  signInButton,
  stored,
  T,
  type,
  waitText,
} from "./harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p10-account/helpers")).accountApiMock(),
);

const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

const mount = (connection: string, place: "row" | "card", onSignedIn = vi.fn()) => {
  render(
    <TerminalOpener.Provider value={opener}>
      <AccountSignIn connection={connection} place={place} onSignedIn={onSignedIn} />
    </TerminalOpener.Provider>,
  );
  return onSignedIn;
};

// A hidden run waiting at its prompt, its code part open.
const atTheCode = async (place: "row" | "card" = "row") => {
  const connection = fresh();
  const onSignedIn = mount(connection, place);
  await waitFor(() => expect(signInButton()).not.toBeNull());
  await click(signInButton() as HTMLElement);
  await chooseWhere();
  await screen.findByRole("dialog");
  await choose();
  await waitText(T.waiting, dialog());
  await emit({ loginId: LOGIN_ID, phase: "url", url: PRINTED });
  await openCodePart();
  return { connection, onSignedIn, input: field(dialog()) as HTMLInputElement };
};

const pasteButton = () => within(dialog()).getByRole("button", { name: "Paste" });

beforeEach(() => {
  resetAll();
  clipboard({ readText: vi.fn().mockResolvedValue(CODE), writeText: vi.fn() });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("paste_reads_the_clipboard_into_the_field", async () => {
  const readText = vi.fn().mockResolvedValue(CODE);
  clipboard({ readText, writeText: vi.fn() });
  const { input } = await atTheCode();
  await click(pasteButton());
  expect(readText).toHaveBeenCalledTimes(1);
  await waitFor(() => expect(input.value).toBe(CODE));
  await flush();
  expect(account.accountSignInCode).not.toHaveBeenCalled();

  await pressEnter(input, account.accountSignInCode);
  expect(account.accountSignInCode).toHaveBeenCalledTimes(1);
  expect(account.accountSignInCode).toHaveBeenCalledWith(LOGIN_ID, CODE);
});

test("a_refused_clipboard_focuses_the_field", async () => {
  for (const api of [
    { readText: vi.fn().mockRejectedValue(new DOMException("Fake refusal", "NotAllowedError")) },
    undefined,
  ]) {
    clipboard(api);
    const { input } = await atTheCode();
    await click(pasteButton());
    await waitText(T.clipboardRefused, dialog());
    await waitFor(() => expect(document.activeElement).toBe(input));
    expect(input.value).toBe("");
    expect(account.accountSignInCode).not.toHaveBeenCalled();
    cleanup();
  }
});

test("enter_sends_the_typed_code", async () => {
  const { input } = await atTheCode();
  await type(input, CODE);
  await pressEnter(input, account.accountSignInCode);
  expect(account.accountSignInCode).toHaveBeenCalledTimes(1);
  expect(account.accountSignInCode).toHaveBeenCalledWith(LOGIN_ID, CODE);
  expect(input.value).toBe("");
  cleanup();

  account.accountSignInCode.mockRejectedValueOnce(T.notWaiting);
  const second = await atTheCode();
  await type(second.input, `  ${CODE}  `);
  await pressEnter(second.input, account.accountSignInCode);
  expect(account.accountSignInCode).toHaveBeenCalledTimes(2);
  const [id, sent] = account.accountSignInCode.mock.calls[1] as [string, string];
  expect(id).toBe(LOGIN_ID);
  expect(sent.trim()).toBe(CODE);
  await waitText(T.notWaiting, dialog());
});

test("checking_disables_the_field", async () => {
  account.accountSignInCode.mockImplementation(() => new Promise(() => {}));
  const { input } = await atTheCode();
  await type(input, CODE);
  await pressEnter(input, account.accountSignInCode);
  await waitText(T.checking, dialog());
  expect(input.value).toBe("");
  expect(field(dialog())).toBeDisabled();
  expect(pasteButton()).toBeDisabled();
});

test("the_field_waits_for_the_outcome", async () => {
  for (const outcome of ["codeRefused", "failed", "done"] as const) {
    const { input } = await atTheCode();
    await type(input, CODE);
    await pressEnter(input, account.accountSignInCode);
    await waitText(T.checking, dialog());
    expect(field(dialog())).toBeDisabled();
    await emit({ loginId: "login-fake-other", phase: outcome, message: "Fake other run" });
    await new Promise((r) => setTimeout(r, 300));
    expect(field(dialog())).toBeDisabled();
    expect(pasteButton()).toBeDisabled();

    await emit({ loginId: LOGIN_ID, phase: outcome, message: "Fake login ended early" });
    await flush();
    if (outcome === "done") {
      await dialogGone();
    } else {
      const now = screen.queryByRole("dialog");
      const left = now ? field(now) : null;
      if (left) expect(left).toBeEnabled();
      expect(pageText()).not.toContain(T.checking);
    }
    cleanup();
  }
});

test("paste_fills_only_without_a_binding", async () => {
  for (const held of [CODE, "FAKE_CODE_0001#FAKE_STATE_9999"]) {
    clipboard({ readText: vi.fn().mockResolvedValue(held), writeText: vi.fn() });
    const { input } = await atTheCode();
    await click(pasteButton());
    await waitFor(() => expect(input.value).toBe(held));
    await new Promise((r) => setTimeout(r, 300));
    expect(account.accountSignInCode).not.toHaveBeenCalled();
    expect(pageText(dialog())).not.toContain(T.checking);
    expect(pageText()).not.toContain("This code belongs to another sign-in page.");
    expect(pageText()).not.toContain("Peroun has not seen this sign-in's address");
    expect(screen.queryByRole("button", { name: "Finish in a terminal instead" })).toBeNull();
    await pressEnter(input, account.accountSignInCode);
    expect(account.accountSignInCode).toHaveBeenCalledTimes(1);
    expect(account.accountSignInCode).toHaveBeenCalledWith(LOGIN_ID, held);
    account.accountSignInCode.mockClear();
    cleanup();
  }
});

const NOT_CODES = [
  "ABC#EFG",
  `${"A".repeat(256)}#${"B".repeat(256)}`,
  "FAKE_CODE 0000#FAKE_STATE_0000",
  "FAKE_CODE_é000#FAKE_STATE_0000",
  "FAKE_CODE_0000FAKE_STATE_0000",
  "FAKE_CODE#0000#FAKE_STATE_0000",
  "#FAKE_CODE_0000_FAKE_STATE",
  "FAKE_CODE_0000_FAKE_STATE#",
];

test("not_a_code_sends_nothing", async () => {
  expect(NOT_CODES[0]).toHaveLength(7);
  expect(NOT_CODES[1]).toHaveLength(513);
  const { input } = await atTheCode();
  for (const text of NOT_CODES) {
    await type(input, text);
    await pressEnter(input, account.accountSignInCode);
    expect(account.accountSignInCode, JSON.stringify(text)).not.toHaveBeenCalled();
    await waitText(T.notACode, dialog());
    expect(field(dialog())).toBeEnabled();
  }
  await type(input, "");
  await pressEnter(input, account.accountSignInCode);
  await type(input, "   ");
  await pressEnter(input, account.accountSignInCode);
  expect(account.accountSignInCode).not.toHaveBeenCalled();

  for (const edge of [
    `${"A".repeat(4)}#${"B".repeat(3)}`,
    `${"A".repeat(255)}#${"B".repeat(256)}`,
  ]) {
    expect([8, 512]).toContain(edge.length);
    cleanup();
    const next = await atTheCode();
    await type(next.input, edge);
    await pressEnter(next.input, account.accountSignInCode);
    expect(account.accountSignInCode).toHaveBeenLastCalledWith(LOGIN_ID, edge);
  }
});

test("signed_in_closes_and_starts_the_waiting_session", async () => {
  const { connection, onSignedIn, input } = await atTheCode("card");
  await type(input, CODE);
  await pressEnter(input, account.accountSignInCode);
  expect(onSignedIn).not.toHaveBeenCalled();
  const asked = account.accountAuthStatus.mock.calls.length;
  account.accountAuthStatus.mockResolvedValue(status("signedIn", "subscription"));
  await emit({ loginId: "login-fake-other", phase: "done" });
  await flush();
  expect(screen.getByRole("dialog")).toBeInTheDocument();

  await emit({ loginId: LOGIN_ID, phase: "done" });
  await dialogGone();
  await waitFor(() => expect(onSignedIn).toHaveBeenCalledTimes(1));
  await waitFor(() => expect(account.accountAuthStatus.mock.calls.length).toBeGreaterThan(asked));
  expect(account.accountAuthStatus.mock.calls.at(-1)?.[0]).toBe(connection);
  await waitText("Signed in (subscription)");
  expect(pageText()).not.toContain(T.signingIn);
});

test("a_refused_code_offers_start_again", async () => {
  account.accountSignIn
    .mockResolvedValueOnce({ loginId: LOGIN_ID })
    .mockResolvedValueOnce({ loginId: "login-fake-3" });
  const { connection, input } = await atTheCode();
  await type(input, CODE);
  await pressEnter(input, account.accountSignInCode);
  await emit({ loginId: LOGIN_ID, phase: "codeRefused" });
  const alert = await within(dialog()).findByRole("alert");
  expect(pageText(alert)).toContain(T.refused);
  expect(within(dialog()).getAllByRole("button", { name: "Cancel" }).length).toBeGreaterThan(0);
  const again = within(dialog()).getByRole("button", { name: "Start again" });

  await click(again);
  await waitFor(() => expect(account.accountSignIn).toHaveBeenCalledTimes(2));
  expect(account.accountSignInCancel).toHaveBeenCalledWith(LOGIN_ID);
  expect(account.accountSignIn).toHaveBeenLastCalledWith(connection, CHOICES[0].id);
  expect(account.accountSignInCancel.mock.invocationCallOrder[0]).toBeLessThan(
    account.accountSignIn.mock.invocationCallOrder[1],
  );
  await waitText(T.waiting, dialog());
  await emit({ loginId: LOGIN_ID, phase: "done" });
  await flush();
  expect(screen.getByRole("dialog")).toBeInTheDocument();
  await emit({ loginId: "login-fake-3", phase: "done" });
  await dialogGone();
});

test("the_field_keeps_nothing", async () => {
  const { input } = await atTheCode();
  expect(input.getAttribute("autocomplete")).toBe("off");
  expect(input.getAttribute("autocorrect")).toBe("off");
  expect(input.getAttribute("autocapitalize")).toBe("off");
  expect(input.getAttribute("spellcheck")).toBe("false");
  expect(input.hasAttribute("name")).toBe(false);
  expect(input.getAttribute("type") ?? "text").not.toBe("password");
});

test("the_code_is_never_stored", async () => {
  const held = (): string[] => {
    const found: string[] = [];
    if (stored().includes("FAKE_CODE_0000")) found.push("storage");
    if (document.body.innerHTML.includes("FAKE_CODE_0000")) found.push("markup");
    if (pageText().includes("FAKE_CODE_0000")) found.push("text");
    for (const el of Array.from(document.querySelectorAll("input, textarea"))) {
      if ((el as HTMLInputElement).value.includes("FAKE_CODE_0000")) found.push("field");
    }
    return found;
  };
  account.accountSignInCode.mockImplementation(() => new Promise(() => {}));
  const typed = await atTheCode();
  await type(typed.input, CODE);
  await pressEnter(typed.input, account.accountSignInCode);
  expect(account.accountSignInCode).toHaveBeenCalledWith(LOGIN_ID, CODE);
  expect(held()).toEqual([]);
  cleanup();

  account.accountSignInCode.mockResolvedValue(undefined);
  account.accountAuthStatus.mockResolvedValue(status("signedOut"));
  const pasted = await atTheCode();
  await click(pasteButton());
  await waitFor(() => expect(pasted.input.value).toBe(CODE));
  await pressEnter(pasted.input, account.accountSignInCode);
  expect(held()).toEqual([]);
  await emit({ loginId: LOGIN_ID, phase: "codeRefused" });
  await flush();
  expect(held()).toEqual([]);
  account.accountAuthStatus.mockResolvedValue(status("signedIn", "subscription"));
  await emit({ loginId: LOGIN_ID, phase: "done" });
  await dialogGone();
  expect(held()).toEqual([]);
});
