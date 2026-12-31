import { cleanup, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { emit, LOGIN_ID } from "../p10-account/helpers";
import {
  account,
  CODE,
  dialog,
  field,
  flush,
  pageText,
  pressEnter,
  resetAll,
  T,
  type,
  waitText,
} from "../p11-sign-in/harness";
import { atTheCode } from "./harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p10-account/helpers")).accountApiMock(),
);

const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

const SEND_FAILED = "Fake send failure 0000.";
const RUN_FAILED = "Fake run failure 0000.";

beforeEach(() => resetAll());
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("a_refused_run_code_keeps_its_alert_over_failed", async () => {
  const { input } = await atTheCode(AccountSignIn);
  await type(input, CODE);
  await pressEnter(input, account.accountSignInCode);
  await emit({ loginId: LOGIN_ID, phase: "codeRefused" });
  await flush();
  await emit({ loginId: LOGIN_ID, phase: "failed", message: RUN_FAILED });
  await flush();
  const alert = within(dialog()).getByRole("alert");
  expect(pageText(alert)).toContain(T.refused);
  expect(within(dialog()).getByRole("button", { name: "Start again" })).toBeInTheDocument();
  expect(pageText()).not.toContain(RUN_FAILED);
  expect(within(dialog()).queryByRole("button", { name: "Try again" })).toBeNull();
  for (const shown of within(dialog()).getAllByRole("alert")) {
    expect(pageText(shown)).not.toContain(RUN_FAILED);
  }
});

test("a_failed_send_focuses_the_field", async () => {
  account.accountSignInCode.mockRejectedValueOnce(SEND_FAILED);
  const { input } = await atTheCode(AccountSignIn);
  await type(input, CODE);
  await pressEnter(input, account.accountSignInCode);
  expect(account.accountSignInCode).toHaveBeenCalledWith(LOGIN_ID, CODE);
  await waitText(SEND_FAILED, dialog());
  await waitFor(() => {
    const now = field(dialog());
    expect(now).toBeEnabled();
    expect(document.activeElement).toBe(now);
  });
  const now = field(dialog()) as HTMLInputElement;
  const alert = within(dialog())
    .getAllByRole("alert")
    .find((a) => pageText(a).includes(SEND_FAILED));
  expect(alert).toBeDefined();
  const named = (now.getAttribute("aria-errormessage") ?? "").split(/\s+/).filter(Boolean);
  if (named.length > 0) expect(named).toContain((alert as HTMLElement).id);
});

test("a_sent_code_keeps_the_status_focus", async () => {
  account.accountSignInCode.mockResolvedValue(undefined);
  const { input } = await atTheCode(AccountSignIn);
  await type(input, CODE);
  await pressEnter(input, account.accountSignInCode);
  expect(account.accountSignInCode).toHaveBeenCalledWith(LOGIN_ID, CODE);
  const line = within(dialog()).getByRole("status");
  await waitFor(() => expect(document.activeElement).toBe(line));
  await flush();
  await flush();
  expect(document.activeElement).toBe(line);
  expect(document.activeElement).not.toBe(field(dialog()));
});
