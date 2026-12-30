import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  ACCOUNT,
  AUTH_REQUIRED,
  agents,
  choice,
  click,
  describeAs,
  describeCheck,
  emitExit,
  naming,
  progressShown,
  READY,
  ROW_A,
  ROW_G,
  renderAgents,
  resetAll,
  rowOf,
  rowText,
  seen,
  setStatus,
  shared,
  signInOpener,
  stateCheck,
} from "./harness";

vi.mock("../../src/agents/agentsApi", async () => (await import("./harness")).agentsApiMock());
vi.mock("../../src/api", async (importOriginal) =>
  (await import("./harness")).apiMock(importOriginal as () => Promise<Record<string, unknown>>),
);
vi.mock("@tauri-apps/api/event", async (importOriginal) =>
  (await import("./harness")).eventMock(importOriginal as () => Promise<Record<string, unknown>>),
);
vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(() => new Promise(() => {})),
}));

beforeEach(() => resetAll());
afterEach(cleanup);

const reopen = async () => {
  cleanup();
  await renderAgents();
};

const describeAgent = async (agent: typeof ROW_A) => {
  const before = agents.agentsDescribe.mock.calls.length;
  await click(describeCheck(agent));
  await waitFor(() => expect(agents.agentsDescribe.mock.calls.length).toBeGreaterThan(before));
  await waitFor(() => expect(document.body.textContent).toContain("Fake Agent Program"));
};

const askedOnOpen = (id: string) =>
  agents.agentsAuthStatus.mock.calls.filter((c) => c[0] === id && c[1] !== true);

test("settings_shows_each_agent_s_state", async () => {
  shared.descriptions[ROW_A.id] = describeAs({ authStatus: true, logout: true });
  shared.descriptions[ROW_G.id] = describeAs();
  setStatus(ROW_A.id, "authenticated", ACCOUNT);
  setStatus(ROW_G.id, "notDeclared");
  await renderAgents();
  await describeAgent(ROW_A);
  await describeAgent(ROW_G);
  await reopen();

  await waitFor(() => expect(rowText(ROW_A)).toContain("Signed in"));
  expect(rowText(ROW_A)).toContain(ACCOUNT);
  await waitFor(() => expect(rowText(ROW_G)).toContain("Not checked"));
  expect(rowText(ROW_G)).not.toContain("Signed in");
  expect(rowText(ROW_A)).not.toContain("Not checked");

  for (const agent of [ROW_A, ROW_G]) {
    const opener = signInOpener(agent);
    expect(opener).toBeEnabled();
    expect(opener.textContent).toContain("Sign in…");
    const other = agent === ROW_A ? ROW_G : ROW_A;
    expect(
      within(rowOf(agent)).queryAllByRole("button", { name: naming("Sign in", other) }),
    ).toEqual([]);
  }
  const stateLine = within(rowOf(ROW_A)).getByText(/Signed in/);
  expect(stateLine.textContent?.trim()).not.toBe("");
});

test("declared_status_is_asked_on_open", async () => {
  shared.descriptions[ROW_A.id] = describeAs({ authStatus: true });
  setStatus(ROW_A.id, "notChecked");
  await renderAgents();
  await waitFor(() => expect(rowText(ROW_A)).toContain("Not checked"));

  setStatus(ROW_A.id, "authenticated", ACCOUNT);
  const before = agents.agentsAuthStatus.mock.calls.length;
  await click(stateCheck(ROW_A));
  await waitFor(() =>
    expect(agents.agentsAuthStatus.mock.calls.slice(before)).toContainEqual([ROW_A.id, true]),
  );
  await waitFor(() => expect(rowText(ROW_A)).toContain("Signed in"));
  expect(rowText(ROW_A)).toContain(ACCOUNT);

  await describeAgent(ROW_A);
  const cases: [string, string][] = [
    ["authenticated", "Signed in"],
    ["unauthenticated", "Not signed in"],
    ["notRequired", "No sign-in needed"],
    ["unknown", "Unknown"],
  ];
  for (const [state, shown] of cases) {
    setStatus(ROW_A.id, state, state === "authenticated" ? ACCOUNT : null);
    agents.agentsAuthStatus.mockClear();
    await reopen();
    await waitFor(() => expect(askedOnOpen(ROW_A.id)).not.toEqual([]));
    await waitFor(() => expect(rowText(ROW_A)).toContain(shown));
    if (state === "unauthenticated") expect(rowText(ROW_A)).not.toContain("Signed in");
    expect(rowText(ROW_A)).not.toContain("Not checked");
  }

  shared.status[ROW_A.id] = new Error("fake failure: no answer");
  agents.agentsAuthStatus.mockClear();
  await reopen();
  await waitFor(() => expect(rowText(ROW_A)).toContain("Could not check"));
  expect(stateCheck(ROW_A)).toBeEnabled();
});

test("seen_outcomes_fill_the_rest", async () => {
  const { noteAuth, seenState } = await seen();
  expect(seenState("fake-other")).toBe("notChecked");
  noteAuth("fake-other", READY);
  expect(seenState("fake-other")).toBe("signedIn");
  noteAuth("fake-other", AUTH_REQUIRED);
  expect(seenState("fake-other")).toBe("notSignedIn");
  noteAuth("fake-other", { kind: "other" } as unknown as Parameters<typeof noteAuth>[1]);
  expect(seenState("fake-other")).toBe("notSignedIn");
  noteAuth("fake-other", READY);
  expect(seenState("fake-other")).toBe("signedIn");
  expect(seenState("fake-unrelated")).toBe("notChecked");
  expect(localStorage.length).toBe(0);
  expect(sessionStorage.length).toBe(0);

  shared.descriptions[ROW_G.id] = describeAs();
  setStatus(ROW_G.id, "notDeclared");
  await renderAgents();
  await waitFor(() => expect(rowText(ROW_G)).toContain("Not checked"));

  noteAuth(ROW_G.id, AUTH_REQUIRED);
  await reopen();
  await waitFor(() => expect(rowText(ROW_G)).toContain("Not signed in"));

  noteAuth(ROW_G.id, READY);
  await reopen();
  await waitFor(() => expect(rowText(ROW_G)).toContain("Signed in"));
  expect(rowText(ROW_G)).not.toContain("Not signed in");
  expect(rowText(ROW_A)).toContain("Not checked");
  expect(localStorage.length).toBe(0);
  expect(sessionStorage.length).toBe(0);
});

test("sign_in_lists_the_methods", async () => {
  await renderAgents();
  await click(signInOpener(ROW_A));
  await waitFor(() => expect(agents.agentsDescribe).toHaveBeenCalledWith(ROW_A.id));
  await waitFor(() => choice(/Fake browser sign-in/));
  choice(/Fake terminal sign-in/);
  const shown = document.body.textContent ?? "";
  expect(shown).toContain("Opens a fake page");
  expect(shown).toContain("Runs a fake command in a terminal");
  expect(agents.agentsSignIn).not.toHaveBeenCalled();
  expect(agents.agentsSignInTerminal).not.toHaveBeenCalled();
});

test("own_method_signs_in_with_progress_and_stop_waiting", async () => {
  setStatus(ROW_A.id, "notDeclared");
  await renderAgents();
  const first = new Promise<void>(() => {});
  agents.agentsSignIn.mockReturnValueOnce(first);
  await click(signInOpener(ROW_A));
  await waitFor(() => choice(/Fake browser sign-in/));
  await click(choice(/Fake browser sign-in/));
  expect(agents.agentsSignIn).toHaveBeenCalledWith(ROW_A.id, "fake-browser");
  await waitFor(() => expect(progressShown()).toBe(true));
  const stop = within(rowOf(ROW_A)).getByRole("button", { name: /^Stop waiting\b/ });
  await click(stop);
  await waitFor(() => expect(progressShown()).toBe(false));
  expect(signInOpener(ROW_A)).toBeEnabled();
  expect(agents.agentsSignOut).not.toHaveBeenCalled();

  let finish: () => void = () => {};
  agents.agentsSignIn.mockReturnValueOnce(
    new Promise<void>((resolve) => {
      finish = resolve;
    }),
  );
  await click(signInOpener(ROW_A));
  await waitFor(() => choice(/Fake browser sign-in/));
  await click(choice(/Fake browser sign-in/));
  await waitFor(() => expect(progressShown()).toBe(true));
  expect(agents.agentsSignIn).toHaveBeenCalledTimes(2);
  const asked = agents.agentsAuthStatus.mock.calls.length;
  await act(async () => finish());
  await waitFor(() => expect(progressShown()).toBe(false));
  await waitFor(() =>
    expect(agents.agentsAuthStatus.mock.calls.slice(asked).map((c) => c[0])).toContain(ROW_A.id),
  );
});

test("terminal_method_opens_a_focused_tab", async () => {
  const open = vi.fn();
  setStatus(ROW_A.id, "notDeclared");
  await renderAgents(open);

  agents.agentsSignInTerminal.mockResolvedValueOnce({
    ptyId: "pty-fake-s1",
    title: "Sign in: fake-alpha --acp",
  });
  await click(signInOpener(ROW_A));
  await waitFor(() => choice(/Fake terminal sign-in/));
  await click(choice(/Fake terminal sign-in/));
  expect(agents.agentsSignInTerminal).toHaveBeenCalledWith(ROW_A.id, "fake-terminal");
  expect(agents.agentsSignIn).not.toHaveBeenCalled();
  await waitFor(() =>
    expect(open).toHaveBeenCalledWith("pty-fake-s1", "Sign in: fake-alpha --acp"),
  );
  expect(open).toHaveBeenCalledTimes(1);

  let asked = agents.agentsAuthStatus.mock.calls.length;
  await emitExit("pty-fake-unrelated", 0);
  await emitExit("pty-fake-s1", 0);
  await waitFor(() =>
    expect(agents.agentsAuthStatus.mock.calls.slice(asked).map((c) => c[0])).toContain(ROW_A.id),
  );
  expect(document.body.textContent).not.toContain("Signing in did not finish");

  agents.agentsSignInTerminal.mockResolvedValueOnce({
    ptyId: "pty-fake-s2",
    title: "Sign in: fake-alpha --acp",
  });
  await click(signInOpener(ROW_A));
  await waitFor(() => choice(/Fake terminal sign-in/));
  await click(choice(/Fake terminal sign-in/));
  await waitFor(() =>
    expect(open).toHaveBeenCalledWith("pty-fake-s2", "Sign in: fake-alpha --acp"),
  );
  await emitExit("pty-fake-s2", 5);
  await waitFor(() =>
    expect(document.body.textContent).toContain("Signing in did not finish (exit code 5)"),
  );

  asked = agents.agentsAuthStatus.mock.calls.length;
  agents.agentsSignInTerminal.mockResolvedValueOnce(null);
  await click(signInOpener(ROW_A));
  await waitFor(() => choice(/Fake terminal sign-in/));
  await click(choice(/Fake terminal sign-in/));
  await waitFor(() => expect(agents.agentsSignInTerminal).toHaveBeenCalledTimes(3));
  await new Promise((r) => setTimeout(r, 50));
  expect(open).toHaveBeenCalledTimes(2);
  expect(agents.agentsSignIn).not.toHaveBeenCalled();
});

test("sign_out_confirms_then_signs_out", async () => {
  shared.descriptions[ROW_A.id] = describeAs({ logout: true });
  setStatus(ROW_A.id, "notDeclared");
  await renderAgents();
  await describeAgent(ROW_A);
  const signOut = await waitFor(() =>
    within(rowOf(ROW_A)).getByRole("button", { name: naming("Sign out", ROW_A) }),
  );
  expect(within(rowOf(ROW_A)).queryByRole("button", { name: /^How to sign out\b/ })).toBeNull();

  const before = rowText(ROW_A);
  agents.agentsSignOut.mockResolvedValueOnce({ supported: true, done: false });
  await click(signOut);
  expect(agents.agentsSignOut).toHaveBeenCalledWith(ROW_A.id);
  await waitFor(() =>
    expect(
      within(rowOf(ROW_A)).getByRole("button", { name: naming("Sign out", ROW_A) }),
    ).toBeEnabled(),
  );
  expect(rowText(ROW_A)).toBe(before);
  expect(rowText(ROW_A)).not.toContain("Signed out");
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(screen.queryByRole("alertdialog")).toBeNull();

  agents.agentsSignOut.mockResolvedValueOnce({ supported: true, done: true });
  (document.activeElement as HTMLElement | null)?.blur();
  await click(within(rowOf(ROW_A)).getByRole("button", { name: naming("Sign out", ROW_A) }));
  expect(agents.agentsSignOut).toHaveBeenCalledTimes(2);
  expect(screen.queryByRole("dialog")).toBeNull();
  await waitFor(() => expect(rowText(ROW_A)).toContain("Signed out"));
  const { seenState } = await seen();
  expect(seenState(ROW_A.id)).toBe("signedOut");
  await waitFor(() => expect(rowOf(ROW_A).contains(document.activeElement)).toBe(true));
});

test("undeclared_sign_out_explains", async () => {
  shared.descriptions[ROW_A.id] = describeAs({ logout: false });
  setStatus(ROW_A.id, "notDeclared");
  await renderAgents();
  await describeAgent(ROW_A);
  const how = await waitFor(() =>
    within(rowOf(ROW_A)).getByRole("button", { name: naming("How to sign out", ROW_A) }),
  );
  expect(within(rowOf(ROW_A)).queryByRole("button", { name: /^Sign out\b/ })).toBeNull();
  await click(how);
  await waitFor(() =>
    expect(document.body.textContent).toContain(
      "This agent does not sign out through Peroun; use its own command",
    ),
  );
  expect(agents.agentsSignOut).not.toHaveBeenCalled();
  expect(rowText(ROW_A)).not.toContain("Signed out");
});
