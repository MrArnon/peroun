import { cleanup, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  account,
  click,
  E,
  entry,
  flush,
  mount,
  openChooser,
  opener,
  P,
  PTY,
  resetAll,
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
