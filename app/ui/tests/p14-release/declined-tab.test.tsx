import "@testing-library/jest-dom/vitest";
import { cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  account,
  C,
  chooser,
  click,
  E,
  entry,
  flush,
  focused,
  mount,
  openChooser,
  resetAll,
  statusLine,
} from "../p14-sign-in/harness";
import "../../src/profiles/accountApi";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p14-sign-in/harness")).accountApiMock(),
);
vi.mock("../../src/agents/agentsApi", async () =>
  (await import("../p14-sign-in/harness")).agentsApiMock(),
);

const DECLINED = "The sign-in tab was not opened";

beforeEach(() => resetAll());

afterEach(async () => {
  await flush();
  cleanup();
  vi.restoreAllMocks();
});

test("a_declined_own_sign_in_tab_is_a_cancel", async () => {
  account.agentsOwnSignIn.mockRejectedValue(DECLINED);
  await mount({ own: "copilot", place: "row" });
  await openChooser();
  await click(entry(E.copilot));
  await waitFor(() => expect(account.agentsOwnSignIn).toHaveBeenCalledWith("copilot"));
  await flush();
  expect(statusLine(chooser())).toHaveTextContent(/^$/);
  expect(focused()).toBe(entry(E.copilot));
  expect(entry(E.copilot)).toBeEnabled();

  account.agentsOwnSignIn.mockRejectedValue(C.notFound);
  await click(entry(E.copilot));
  await waitFor(() => expect(statusLine(chooser())).toHaveTextContent(C.notFound));
});
