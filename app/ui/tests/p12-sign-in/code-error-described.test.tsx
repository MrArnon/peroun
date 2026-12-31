import { cleanup, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  account,
  CODE,
  dialog,
  field,
  pageText,
  pressEnter,
  resetAll,
  type,
  waitText,
} from "../p11-sign-in/harness";
import { atTheCode } from "./harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p10-account/helpers")).accountApiMock(),
);

const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

const SEND_FAILED = "Fake send failure 0001.";

beforeEach(() => resetAll());
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("a_failed_send_describes_the_field_with_its_error", async () => {
  account.accountSignInCode.mockRejectedValueOnce(SEND_FAILED);
  const { input } = await atTheCode(AccountSignIn);
  expect(input.getAttribute("aria-invalid")).not.toBe("true");
  await type(input, CODE);
  await pressEnter(input, account.accountSignInCode);
  await waitText(SEND_FAILED, dialog());
  await waitFor(() => expect(field(dialog())).toBeEnabled());
  const now = field(dialog()) as HTMLInputElement;
  expect(now.getAttribute("aria-invalid")).toBe("true");
  const alert = within(dialog())
    .getAllByRole("alert")
    .find((a) => pageText(a).includes(SEND_FAILED)) as HTMLElement;
  expect(alert.id).not.toBe("");
  expect((now.getAttribute("aria-describedby") ?? "").split(/\s+/)).toContain(alert.id);
});
