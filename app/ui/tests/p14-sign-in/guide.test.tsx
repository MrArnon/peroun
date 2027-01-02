import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ACCOUNT_STATUS_POLL_MS } from "../../src/releaseLimits";
import { mocks } from "../workspace/helpers";
import {
  account,
  agents,
  C,
  click,
  clipboard,
  codeSpans,
  E,
  entry,
  flush,
  focused,
  GEMINI_STEP,
  mount,
  openChooser,
  opener,
  P,
  PERSON,
  PTY,
  pageText,
  ptyExited,
  resetAll,
  setOwn,
  status,
  tab,
  waitText,
} from "./harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () => (await import("./harness")).accountApiMock());
vi.mock("../../src/agents/agentsApi", async () => (await import("./harness")).agentsApiMock());

const A = {
  heading: "Finish signing in in the terminal",
  step1: "Open the address and enter the code the terminal shows.",
  step2: "Peroun sees the sign-in when the agent reports it.",
} as const;

const O = {
  step1:
    "Follow what the agent shows in this terminal. It opens a page or prints an address; open it, enter the code it shows if any, and finish there.",
  last: "Close the terminal tab when the agent says you are signed in.",
  note: "The agent keeps this sign-in in its own setup. Peroun does not read, copy or keep it.",
  key: "Type a key only where the agent asks for one.",
} as const;

// What the default agent's guide says and the agent guide must not.
const DEFAULT_AGENT_TEXT = [
  "/login",
  "Paste code here if prompted",
  "If the browser didn't open, visit:",
  "If the page then shows a sign-in code, press its Copy button.",
  "Press Paste, or paste it here, then press Enter:",
  "Paste the code in the terminal and press Enter.",
];

const ADDRESS = "https://example.invalid/device?user_code=FAKE-CODE-0000";

const regionOf = (heading: HTMLElement) =>
  (heading.closest('[role="region"], section, aside, [role="dialog"]') ??
    heading.parentElement ??
    document.body) as HTMLElement;

const poll = async () => {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ACCOUNT_STATUS_POLL_MS + 100);
  });
  await flush();
};

const agentGuide = async (onSignedIn = vi.fn()) => {
  await mount({ connection: P.one.id, place: "row", onSignedIn });
  await openChooser();
  await click(entry(E.one));
  const heading = await screen.findByRole("heading", { name: A.heading });
  return { region: regionOf(heading), onSignedIn };
};

const ownGuide = async (id: string) => {
  account.agentsOwnSignIn.mockResolvedValue({ ptyId: PTY, title: `Sign in: ${id}` });
  await mount({ own: id, place: "row" });
  await openChooser();
  await click(entry(id));
  const heading = await screen.findByRole("heading", { name: `Sign in to ${id}` });
  return regionOf(heading);
};

const inOrderIn = (text: string, parts: readonly string[]) => {
  const at = parts.map((p) => text.indexOf(p));
  for (const [i, where] of at.entries()) expect(where, parts[i]).toBeGreaterThanOrEqual(0);
  expect([...at].sort((a, b) => a - b)).toEqual(at);
};

beforeEach(() => {
  vi.useFakeTimers({
    shouldAdvanceTime: true,
    toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "Date"],
  });
  resetAll();
  mocks.ptyClose = vi.fn().mockResolvedValue(undefined);
});

afterEach(async () => {
  await flush();
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

test("the_agent_guide_has_no_code_field", async () => {
  const { region } = await agentGuide();
  expect(within(region).queryByRole("textbox")).toBeNull();
  expect(region.querySelector("input, textarea")).toBeNull();
  expect(within(region).queryByRole("button", { name: /^Paste/ })).toBeNull();
  for (const name of ["Show the terminal", "Start again", "Close"]) {
    expect(within(region).getByRole("button", { name })).toBeEnabled();
  }
  await poll();
  expect(within(region).queryByRole("textbox")).toBeNull();
  expect(account.accountSignInTabCode).not.toHaveBeenCalled();
  expect(account.accountSignInCode).not.toHaveBeenCalled();
});

test("the_agent_guide_shows_no_default_agent_text", async () => {
  const { region } = await agentGuide();
  const text = pageText(region);
  inOrderIn(text, [A.step1, A.step2]);
  for (const line of DEFAULT_AGENT_TEXT) expect(text, line).not.toContain(line);
  expect(text).not.toMatch(/Claude|Anthropic/);
  expect(text).not.toContain(O.step1);
});

test("the_address_shows_with_copy", async () => {
  account.accountSignInTabState.mockResolvedValue(tab(ADDRESS));
  const { region } = await agentGuide();
  await poll();
  await waitFor(() => expect(codeSpans(region)).toContain(ADDRESS));
  expect(account.accountSignInTabState).toHaveBeenLastCalledWith(PTY);
  const writeText = vi.fn().mockResolvedValue(undefined);
  clipboard({ writeText, readText: vi.fn().mockResolvedValue("") });
  await click(within(region).getByRole("button", { name: /^Copy/ }));
  expect(writeText).toHaveBeenCalledWith(ADDRESS);
});

test("signed_in_ends_the_wait", async () => {
  const { onSignedIn } = await agentGuide();
  await poll();
  expect(screen.getByRole("heading", { name: A.heading })).toBeInTheDocument();
  expect(account.accountAuthStatus).toHaveBeenCalledWith(P.one.id, true);
  account.accountAuthStatus.mockResolvedValue(status("signedIn"));
  await poll();
  await waitFor(() => expect(screen.queryByRole("heading", { name: A.heading })).toBeNull());
  await waitFor(() => expect(onSignedIn).toHaveBeenCalledTimes(1));
  await waitText("Signed in");
  expect(pageText()).not.toContain("Not signed in");
});

test("the_own_guide_reads_in_order", async () => {
  let region = await ownGuide("gemini");
  let text = pageText(region);
  inOrderIn(text, [O.step1, GEMINI_STEP, O.last, O.note]);
  expect(text).toContain(O.key);
  expect(text.indexOf(O.key)).toBeGreaterThan(text.indexOf(O.last));
  for (const name of ["Check sign-in", "Show the terminal", "Close"]) {
    expect(within(region).getByRole("button", { name })).toBeEnabled();
  }
  cleanup();

  resetAll();
  region = await ownGuide("copilot");
  text = pageText(region);
  inOrderIn(text, [O.step1, O.last, O.note]);
  expect(text).not.toContain(GEMINI_STEP);
  expect(codeSpans(region)).toContain("copilot");
});

test("the_own_guide_has_no_address", async () => {
  account.accountSignInTabState.mockResolvedValue(tab(ADDRESS));
  const region = await ownGuide("gemini");
  await poll();
  await poll();
  expect(pageText(region)).not.toContain("https://");
  expect(within(region).queryByRole("button", { name: /^Copy/ })).toBeNull();
  expect(within(region).queryByRole("textbox")).toBeNull();
  expect(within(region).queryByRole("button", { name: /^Paste/ })).toBeNull();
  expect(account.accountSignInTabState).not.toHaveBeenCalled();
});

test("check_asks_with_check", async () => {
  const region = await ownGuide("gemini");
  expect(agents.agentsAuthStatus).not.toHaveBeenCalledWith("gemini", true);
  await click(within(region).getByRole("button", { name: "Check sign-in" }));
  await waitFor(() => expect(agents.agentsAuthStatus).toHaveBeenCalledWith("gemini", true));
  expect(account.agentsOwnSignIn).toHaveBeenCalledTimes(1);
});

test("the_own_guide_never_polls", async () => {
  await ownGuide("gemini");
  await flush();
  const own = agents.agentsAuthStatus.mock.calls.length;
  const accounts = account.accountAuthStatus.mock.calls.length;
  await poll();
  await poll();
  await poll();
  expect(agents.agentsAuthStatus.mock.calls.length).toBe(own);
  expect(account.accountAuthStatus.mock.calls.length).toBe(accounts);
  expect(account.accountAuthStatus.mock.calls.map((c) => c[0])).not.toContain("gemini");
  expect(account.accountSignInTabState).not.toHaveBeenCalled();
});

test("the_own_guide_shows_its_answer", async () => {
  const region = await ownGuide("gemini");
  setOwn("gemini", "authenticated", PERSON);
  await click(within(region).getByRole("button", { name: "Check sign-in" }));
  await waitFor(() =>
    expect(within(region).getByRole("status")).toHaveTextContent(`Signed in as ${PERSON}`),
  );
  await flush();
  expect(screen.getByRole("heading", { name: "Sign in to gemini" })).toBeInTheDocument();
  await waitFor(() =>
    expect(focused()).toBe(within(region).getByRole("button", { name: "Close" })),
  );

  setOwn("gemini", "unknown");
  await click(within(region).getByRole("button", { name: "Check sign-in" }));
  await waitFor(() => expect(within(region).getByRole("status")).toHaveTextContent("Unknown"));
  expect(within(region).getByRole("status")).toHaveTextContent(C.unknownOwn);

  // The tab's end asks too.
  setOwn("gemini", "unauthenticated");
  const before = agents.agentsAuthStatus.mock.calls.length;
  await ptyExited(PTY, 0);
  await waitFor(() =>
    expect(agents.agentsAuthStatus.mock.calls.slice(before)).toContainEqual(["gemini", true]),
  );
  await waitFor(() =>
    expect(within(region).getByRole("status")).toHaveTextContent("Not signed in"),
  );

  await click(within(region).getByRole("button", { name: "Close" }));
  await waitFor(() =>
    expect(screen.queryByRole("heading", { name: "Sign in to gemini" })).toBeNull(),
  );
  expect(mocks.ptyClose).not.toHaveBeenCalled();
});

test("the_own_guide_shows_the_terminal", async () => {
  const region = await ownGuide("copilot");
  await click(within(region).getByRole("button", { name: "Show the terminal" }));
  await waitFor(() => expect(opener.focus).toHaveBeenCalledWith(PTY));
  expect(account.agentsOwnSignIn).toHaveBeenCalledTimes(1);
});
