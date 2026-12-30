import { cleanup, fireEvent, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as watch from "../../src/workspace/mcpWatch";
import { ext, freshFolder, toastMessages } from "../extensions/mcp/mocks";
import { renderPanel } from "../extensions/mcp/render";
import {
  endPanelTest,
  loginCalls,
  openSessions,
  problemRow,
  problemSection,
  ptyEnded,
  reconnectConnects,
  resetPanelApis,
} from "./panel";
import { hintFor, NAME, OTHER } from "./support";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/extensions/api", async () =>
  (await import("../extensions/mcp/mocks")).createExtApiMock(),
);

beforeEach(() => resetPanelApis(true));

afterEach(() => {
  endPanelTest();
  cleanup();
});

const AGENT_BUTTON = /through the agent/;

// Two sessions need a sign-in to NAME, a third to OTHER; "Sign in" on NAME's row opens the login.
const signInFromTheRow = async () => {
  const alpha = freshFolder("alpha");
  const beta = freshFolder("beta");
  const gamma = freshFolder("gamma");
  openSessions([
    ["e1", alpha, [[NAME, "needs-auth"]]],
    ["e2", beta, [[NAME, "needs-auth"]]],
    ["e3", gamma, [[OTHER, "needs-auth"]]],
  ]);
  reconnectConnects();
  ext.extMcpLogin.mockResolvedValue({ ptyId: "pty-login", hint: null, via: "login" });
  const panel = renderPanel({ folder: alpha });
  const row = await problemRow(NAME);
  fireEvent.click(within(row).getByRole("button", { name: `Sign in to ${NAME}` }));
  await waitFor(() =>
    expect(panel.onOpenTerminal).toHaveBeenCalledWith("pty-login", `Sign in: ${NAME}`),
  );
  expect(ext.agentMcpReconnect).not.toHaveBeenCalled();
  return { panel, alpha };
};

test("a_finished_login_reconnects_everywhere", async () => {
  await signInFromTheRow();
  await ptyEnded("pty-login", 0);

  await waitFor(() => {
    expect(ext.agentMcpReconnect).toHaveBeenCalledWith("e1", NAME);
    expect(ext.agentMcpReconnect).toHaveBeenCalledWith("e2", NAME);
  });
  expect(ext.agentMcpReconnect.mock.calls.map((c) => c[1])).not.toContain(OTHER);

  // The row clears once both sessions answer `connected`; the other server's stays.
  await waitFor(() => expect(watch.problems().map((p) => p.name)).toEqual([OTHER]));
  const section = await problemSection(OTHER);
  await waitFor(() => expect(section.textContent).not.toContain(NAME));
  expect(within(section).queryByRole("button", { name: `Sign in to ${NAME}` })).toBeNull();
});

test("a_failed_login_offers_the_agent", async () => {
  await signInFromTheRow();
  await ptyEnded("pty-login", 1);

  const row = await problemRow(NAME);
  const agent = await within(row).findByRole("button", { name: AGENT_BUTTON });
  expect(agent.textContent).toBe("Sign in through the agent");
  expect(within(row).queryByRole("button", { name: `Sign in to ${NAME}` })).toBeNull();
  expect(ext.agentMcpReconnect).not.toHaveBeenCalled();
  expect(ext.extMcpLogin).toHaveBeenCalledTimes(1);
});

test("sign_in_through_the_agent_forces_its_route", async () => {
  const { panel, alpha } = await signInFromTheRow();
  await ptyEnded("pty-login", 1);
  const row = await problemRow(NAME);
  ext.extMcpLogin.mockResolvedValue({ ptyId: "pty-agent", hint: hintFor(NAME), via: "agent" });
  fireEvent.click(await within(row).findByRole("button", { name: AGENT_BUTTON }));

  await waitFor(() => expect(ext.extMcpLogin).toHaveBeenCalledTimes(2));
  const [name, folder, cols, rows, agent] = loginCalls()[1];
  expect([name, folder, agent]).toEqual([NAME, alpha, true]);
  expect(typeof cols).toBe("number");
  expect(typeof rows).toBe("number");
  await waitFor(() =>
    expect(panel.onOpenTerminal).toHaveBeenCalledWith("pty-agent", `Sign in: ${NAME}`),
  );
  await waitFor(() => expect(toastMessages(panel.toast)).toContain(hintFor(NAME)));

  // Followed as the agent's route: its tab's end reconnects.
  expect(ext.agentMcpReconnect).not.toHaveBeenCalled();
  await ptyEnded("pty-agent", 0);
  await waitFor(() => {
    expect(ext.agentMcpReconnect).toHaveBeenCalledWith("e1", NAME);
    expect(ext.agentMcpReconnect).toHaveBeenCalledWith("e2", NAME);
  });
});
