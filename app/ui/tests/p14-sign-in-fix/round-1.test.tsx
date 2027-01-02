import { cleanup, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  account,
  agents,
  C,
  click,
  described,
  E,
  entry,
  flush,
  mount,
  openChooser,
  opener,
  P,
  PERSON,
  PTY,
  pageText,
  R,
  resetAll,
  setOwn,
  status,
  statusLine,
  WORLD,
} from "../p14-sign-in/harness";
import { mocks } from "../workspace/helpers";
// Loads the mocked account api now, so its reset runs before a case sets the world.
import "../../src/profiles/accountApi";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p14-sign-in/harness")).accountApiMock(),
);
vi.mock("../../src/agents/agentsApi", async () =>
  (await import("../p14-sign-in/harness")).agentsApiMock(),
);

const GUIDE = "Finish signing in in the terminal";
const PTY_2 = "pty-fake-p14-2";
const NO_LOGOUT = "This agent does not sign out through Peroun; use its own command.";
const close = vi.fn();

beforeEach(() => {
  resetAll();
  mocks.ptyClose = vi.fn().mockResolvedValue(undefined);
  close.mockReset();
  Object.assign(opener, { close });
});

afterEach(async () => {
  await flush();
  cleanup();
  vi.restoreAllMocks();
});

const agentGuide = async () => {
  await mount({ connection: P.one.id, place: "row" });
  await openChooser();
  await click(entry(E.one));
  await screen.findByRole("heading", { name: GUIDE });
  await waitFor(() => expect(opener.open).toHaveBeenCalledWith(PTY, "Sign in: codex-acp"));
};

test("start_again_in_the_agent_guide_ends_the_old_tab_first", async () => {
  await agentGuide();
  const order: string[] = [];
  mocks.ptyClose = vi.fn((id: string) => {
    order.push(`close ${id}`);
    return Promise.resolve();
  });
  account.accountSignInTerminal.mockImplementation((c: string) => {
    order.push(`start ${c}`);
    return Promise.resolve({ ptyId: PTY_2, title: "Sign in: codex-acp", login: false });
  });
  await click(screen.getByRole("button", { name: "Start again" }));
  await waitFor(() => expect(opener.open).toHaveBeenCalledWith(PTY_2, "Sign in: codex-acp"));
  expect(order).toEqual([`close ${PTY}`, `start ${P.one.id}`]);
  expect(close).not.toHaveBeenCalledWith(PTY_2);
  expect(await screen.findByRole("heading", { name: GUIDE })).toBeInTheDocument();
});

test("start_again_never_closes_the_tab_it_gets_back", async () => {
  await agentGuide();
  opener.open.mockClear();
  await click(screen.getByRole("button", { name: "Start again" }));
  await waitFor(() => expect(opener.open).toHaveBeenCalledWith(PTY, "Sign in: codex-acp"));
  await flush();
  expect(close).not.toHaveBeenCalled();
  expect(screen.getByRole("heading", { name: GUIDE })).toBeInTheDocument();
});

test("a_sign_out_that_did_not_happen_keeps_its_button", async () => {
  vi.spyOn(window, "confirm").mockReturnValue(true);
  account.accountSignInTerminal.mockRejectedValue(C.signedInAlready);
  account.accountSignOut.mockResolvedValue({ supported: false, done: false });
  await mount({ connection: P.two.id, place: "row" });
  const { dialog } = await openChooser();
  await click(entry(E.two));
  const signOut = await waitFor(() => within(dialog).getByRole("button", { name: /^Sign out/ }));
  await click(signOut);
  await waitFor(() => expect(statusLine(dialog)).toHaveTextContent(NO_LOGOUT));
  expect(within(dialog).getByRole("button", { name: /^Sign out/ })).toBeInTheDocument();
});

test("a_sign_out_that_failed_says_so", async () => {
  vi.spyOn(window, "confirm").mockReturnValue(true);
  account.accountSignInTerminal.mockRejectedValue(C.signedInAlready);
  account.accountSignOut.mockResolvedValue({ supported: true, done: false });
  await mount({ connection: P.two.id, place: "row" });
  const { dialog } = await openChooser();
  await click(entry(E.two));
  const signOut = await waitFor(() => within(dialog).getByRole("button", { name: /^Sign out/ }));
  await click(signOut);
  await waitFor(() =>
    expect(statusLine(dialog)).toHaveTextContent("Could not sign out; try again."),
  );
  expect(within(dialog).getByRole("button", { name: /^Sign out/ })).toBeInTheDocument();
});

test("a_profile_without_a_kind_leaves_the_rest_of_the_list", async () => {
  mocks.profilesList = vi
    .fn()
    .mockResolvedValue([{ id: "legacy-fake", name: "Fake legacy" }, ...WORLD.profiles]);
  await mount({ connection: "inherit", place: "row" });
  const { dialog } = await openChooser();
  expect(entry(E.one, dialog)).toBeInTheDocument();
  expect(within(dialog).queryByRole("alert")).toBeNull();
  expect(pageText(dialog)).not.toContain("Fake legacy");
});

test("each_check_names_its_entry", async () => {
  resetAll({ statuses: { ...WORLD.statuses, [P.one.id]: status("notChecked") } });
  setOwn("copilot", "notChecked");
  await mount({ connection: "inherit", place: "row" });
  const { dialog } = await openChooser();
  const checks = await waitFor(() => {
    const all = within(dialog).getAllByRole("button", { name: /^Check/ });
    expect(all).toHaveLength(2);
    return all;
  });
  const lines = checks.map(described);
  expect(lines.some((l) => l.includes(E.one))).toBe(true);
  expect(lines.some((l) => l.includes(E.copilot))).toBe(true);
});

test("an_own_row_asks_again_when_its_guide_ends", async () => {
  account.agentsOwnSignIn.mockResolvedValue({ ptyId: PTY, title: "Sign in: gemini" });
  await mount({ own: "gemini", place: "row" });
  await openChooser();
  await click(entry(E.gemini));
  const heading = await screen.findByRole("heading", { name: "Sign in to gemini" });
  setOwn("gemini", "authenticated", PERSON);
  const before = agents.agentsAuthStatus.mock.calls.length;
  const guide = (heading.closest('[role="dialog"], section, aside') ??
    document.body) as HTMLElement;
  await click(within(guide).getByRole("button", { name: "Close" }));
  await waitFor(() =>
    expect(screen.queryByRole("heading", { name: "Sign in to gemini" })).toBeNull(),
  );
  await waitFor(() => expect(pageText()).toContain(`Signed in as ${PERSON}`));
  expect(agents.agentsAuthStatus.mock.calls.slice(before)).toContainEqual(["gemini", undefined]);
});

test("a_sign_out_text_with_one_command_twice_keeps_both", async () => {
  const error = vi.spyOn(console, "error").mockImplementation(() => {});
  resetAll({ rows: [{ ...R.copilot, signOut: "Run `copilot`, then run `copilot` again." }] });
  await mount({ own: "copilot", place: "row" });
  await click(await screen.findByRole("button", { name: /^How to sign out/ }));
  await waitFor(() => expect(document.querySelectorAll("code")).toHaveLength(2));
  expect(error.mock.calls.flat().join(" ")).not.toMatch(/same key/);
});
