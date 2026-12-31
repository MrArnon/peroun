import { cleanup, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { account, G, pageText, ptyExited, resetAll, T, waitText } from "../p11-sign-in/harness";
import { endedLine, openGuide, startAgain, tab } from "./harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p10-account/helpers")).accountApiMock(),
);

const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

beforeEach(() => resetAll());
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("the_ended_line_region_is_mounted_empty", async () => {
  const { region } = await openGuide(AccountSignIn);
  const line = endedLine(region());
  expect(line).not.toBeNull();
  expect(line?.tagName).toBe("P");
  expect(line?.getAttribute("role")).toBe("status");
  expect(within(region()).getAllByRole("status")).toContain(line);
  expect(line?.textContent).toBe("");
  expect(pageText(region())).not.toContain(G.ended);
});

test("the_ended_line_fills_the_same_region", async () => {
  const { region, ptyId } = await openGuide(AccountSignIn);
  const line = endedLine(region()) as HTMLElement;
  expect(line).not.toBeNull();
  account.accountSignInTabState.mockResolvedValue(tab({ ended: true, code: 1, atPrompt: false }));
  await ptyExited(ptyId, 1);
  await waitFor(() => expect(line.textContent?.trim()).toBe(G.ended));
  expect(line.isConnected).toBe(true);
  expect(endedLine(region())).toBe(line);
  expect(line.getAttribute("role")).toBe("status");
});

test("a_refused_tab_code_shows_only_the_refused_alert", async () => {
  const { region, ptyId } = await openGuide(AccountSignIn);
  const line = endedLine(region()) as HTMLElement;
  expect(line).not.toBeNull();
  account.accountSignInTabState.mockResolvedValue(
    tab({ refused: true, ended: true, code: 1, atPrompt: false }),
  );
  await ptyExited(ptyId, 1);
  const alert = await within(region()).findByRole("alert");
  await waitText(T.refused, alert);
  expect(startAgain(region())).toBeInTheDocument();
  expect(endedLine(region())).toBe(line);
  expect(line.textContent).toBe("");
  expect(pageText(region())).not.toContain(G.ended);
});
