import { cleanup, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  account,
  agents,
  C,
  click,
  E,
  entry,
  flush,
  focused,
  mount,
  openChooser,
  PERSON,
  pageText,
  resetAll,
  setOwn,
  waitText,
} from "./harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () => (await import("./harness")).accountApiMock());
vi.mock("../../src/agents/agentsApi", async () => (await import("./harness")).agentsApiMock());

beforeEach(() => resetAll());

afterEach(async () => {
  await flush();
  cleanup();
  vi.restoreAllMocks();
});

const asked = (id: string) => agents.agentsAuthStatus.mock.calls.filter((c) => c[0] === id);

test("unknown_says_where_the_sign_in_shows", async () => {
  setOwn("gemini", "unknown");
  await mount({ own: "gemini", place: "row" });
  await waitText("Unknown");
  expect(pageText()).toContain(C.unknownOwn);
  expect(asked("gemini").length).toBeGreaterThan(0);
  for (const call of asked("gemini")) expect(call[1]).not.toBe(true);
  expect(account.accountAuthStatus.mock.calls.map((c) => c[0])).not.toContain("gemini");
  cleanup();

  const lines: [string, string | null, string][] = [
    ["authenticated", null, "Signed in"],
    ["authenticated", PERSON, `Signed in as ${PERSON}`],
    ["unauthenticated", null, "Not signed in"],
    ["notRequired", null, "No sign-in needed"],
  ];
  for (const [state, who, line] of lines) {
    resetAll();
    setOwn("gemini", state, who);
    await mount({ own: "gemini", place: "row" });
    await waitText(line);
    expect(pageText(), state).not.toContain(C.unknownOwn);
    cleanup();
  }
});

test("not_checked_offers_check", async () => {
  setOwn("copilot", "notChecked");
  await mount({ own: "copilot", place: "row" });
  await waitText("Not checked");
  expect(asked("copilot").some((c) => c[1] === true)).toBe(false);
  expect(account.agentsOwnSignIn).not.toHaveBeenCalled();
  setOwn("copilot", "unauthenticated");
  await click(screen.getByRole("button", { name: /^Check/ }));
  await waitFor(() => expect(agents.agentsAuthStatus).toHaveBeenCalledWith("copilot", true));
  await waitText("Not signed in");
  expect(account.agentsOwnSignIn).not.toHaveBeenCalled();
});

test("how_to_sign_out_shows_the_row_s_text", async () => {
  await mount({ own: "copilot", place: "row" });
  await click(await screen.findByRole("button", { name: /^How to sign out/ }));
  await waitFor(() => expect(pageText()).toMatch(/Run `?copilot`?, then type \/logout\./));
  expect(account.accountSignOut).not.toHaveBeenCalled();
  cleanup();

  resetAll();
  await mount({ own: "gemini", place: "row" });
  await click(await screen.findByRole("button", { name: /^How to sign out/ }));
  await waitText(C.noSignOut);
  expect(account.accountSignOut).not.toHaveBeenCalled();
  expect(agents.agentsSignOut).not.toHaveBeenCalled();
});

test("no_sign_out_button", async () => {
  setOwn("copilot", "authenticated", PERSON);
  await mount({ own: "copilot", place: "row" });
  await waitText(`Signed in as ${PERSON}`);
  expect(screen.queryByRole("button", { name: /^Sign out/ })).toBeNull();
  expect(screen.getByRole("button", { name: /^How to sign out/ })).toBeEnabled();
  await openChooser();
  await waitFor(() => expect(focused()).toBe(entry(E.copilot)));
  expect(account.accountSignOut).not.toHaveBeenCalled();
  expect(agents.agentsSignOut).not.toHaveBeenCalled();
});
