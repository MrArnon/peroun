import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { deferred, ext, freshFolder, toastMessages } from "../extensions/mcp/mocks";
import { BRANDS, renderPanel } from "../extensions/mcp/render";
import {
  endPanelTest,
  loginCalls,
  openSessions,
  PROBLEMS,
  problemRow,
  ptyEnded,
  reconnectConnects,
  resetPanelApis,
} from "./panel";
import { hintFor, NAME, OTHER, PLUGIN } from "./support";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/extensions/api", async () =>
  (await import("../extensions/mcp/mocks")).createExtApiMock(),
);

beforeEach(() => resetPanelApis(true));

afterEach(() => {
  endPanelTest();
  cleanup();
});

test("needs_sign_in_rows_offer_sign_in", async () => {
  const alpha = freshFolder("alpha");
  openSessions([["r1", alpha, [[NAME, "needs-auth"]]]]);
  renderPanel({ folder: alpha });
  const row = await problemRow(NAME);

  const signIn = within(row).getByRole("button", { name: `Sign in to ${NAME}` });
  expect(signIn.textContent).toBe("Sign in");
  expect(within(row).queryByRole("button", { name: /Reconnect/ })).toBeNull();
  expect(row.textContent).not.toMatch(BRANDS);

  // Busy while the call runs: a second press asks nothing.
  const answer = deferred<{ ptyId: string; hint: string | null; via: "login" }>();
  ext.extMcpLogin.mockReturnValue(answer.promise);
  fireEvent.click(signIn);
  await waitFor(() => expect(signIn).toHaveAttribute("aria-busy", "true"));
  fireEvent.click(signIn);
  expect(ext.extMcpLogin).toHaveBeenCalledTimes(1);
  answer.resolve({ ptyId: "pty-login", hint: null, via: "login" });
  await waitFor(() => expect(signIn).not.toHaveAttribute("aria-busy"));
});

test("failed_rows_keep_reconnect", async () => {
  const alpha = freshFolder("alpha");
  openSessions([["r2", alpha, [[OTHER, "failed"]]]]);
  renderPanel({ folder: alpha });
  const row = await problemRow(OTHER);

  expect(within(row).getAllByRole("button", { name: /Reconnect/ }).length).toBeGreaterThan(0);
  expect(within(row).queryByRole("button", { name: /Sign in/ })).toBeNull();
});

test("sign_in_opens_the_login_tab_in_the_first_session_folder", async () => {
  const alpha = freshFolder("alpha");
  const beta = freshFolder("beta");
  const panelFolder = freshFolder("gamma");
  openSessions([
    ["r3", alpha, [[NAME, "needs-auth"]]],
    ["r4", beta, [[NAME, "needs-auth"]]],
  ]);
  ext.extMcpLogin.mockResolvedValue({ ptyId: "pty-login", hint: null, via: "login" });
  const panel = renderPanel({ folder: panelFolder });
  const row = await problemRow(NAME);
  fireEvent.click(within(row).getByRole("button", { name: `Sign in to ${NAME}` }));

  await waitFor(() => expect(ext.extMcpLogin).toHaveBeenCalledTimes(1));
  const [name, folder, cols, rows, agent] = loginCalls()[0];
  expect([name, folder]).toEqual([NAME, alpha]);
  expect(typeof cols).toBe("number");
  expect(typeof rows).toBe("number");
  expect(agent ?? false).toBe(false);
  await waitFor(() =>
    expect(panel.onOpenTerminal).toHaveBeenCalledWith("pty-login", `Sign in: ${NAME}`),
  );
  expect(panel.onOpenTerminal).toHaveBeenCalledTimes(1);
  // Nothing reconnects before the tab ends.
  expect(ext.agentMcpReconnect).not.toHaveBeenCalled();
});

test("the_agent_route_shows_its_hint", async () => {
  const alpha = freshFolder("alpha");
  const beta = freshFolder("beta");
  openSessions([
    ["r5", alpha, [[PLUGIN, "needs-auth"]]],
    ["r6", beta, [[PLUGIN, "needs-auth"]]],
  ]);
  reconnectConnects();
  ext.extMcpLogin.mockResolvedValue({ ptyId: "pty-agent", hint: hintFor(PLUGIN), via: "agent" });
  const panel = renderPanel({ folder: alpha });
  const row = await problemRow(PLUGIN);
  fireEvent.click(within(row).getByRole("button", { name: `Sign in to ${PLUGIN}` }));

  await waitFor(() =>
    expect(panel.onOpenTerminal).toHaveBeenCalledWith("pty-agent", `Sign in: ${PLUGIN}`),
  );
  await waitFor(() => expect(toastMessages(panel.toast)).toContain(hintFor(PLUGIN)));
  expect(hintFor(PLUGIN)).toBe(
    "In the terminal, type `/mcp`, pick `plugin:sample-plugin:docs` and choose its sign-in. Peroun reconnects it in your open sessions when you come back.",
  );
  expect(ext.agentMcpReconnect).not.toHaveBeenCalled();

  // The agent's tab ends: the server is reconnected in every session that lists it.
  await ptyEnded("pty-agent", 0);
  await waitFor(() => {
    expect(ext.agentMcpReconnect).toHaveBeenCalledWith("r5", PLUGIN);
    expect(ext.agentMcpReconnect).toHaveBeenCalledWith("r6", PLUGIN);
  });
  await waitFor(() => expect(screen.queryByText(PROBLEMS)).toBeNull());
});
