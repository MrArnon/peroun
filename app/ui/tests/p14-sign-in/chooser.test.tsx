import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { CHOICES, emit, LOGIN_ID } from "../p10-account/helpers";
import {
  account,
  agents,
  C,
  CHOOSER,
  chooser,
  chooserGone,
  click,
  described,
  E,
  entry,
  flush,
  focused,
  inOrder,
  key,
  maybeEntry,
  mount,
  openChooser,
  opener,
  P,
  type Props,
  pageText,
  R,
  ROUTED_HOST,
  resetAll,
  setOwn,
  signInButton,
  status,
  statusLine,
  WORLD,
} from "./harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () => (await import("./harness")).accountApiMock());
vi.mock("../../src/agents/agentsApi", async () => (await import("./harness")).agentsApiMock());

const BRAND = /claude|anthropic|openai|codex|gemini|copilot|kimi|opencode|qwen|vibe/i;

beforeEach(() => resetAll());

afterEach(async () => {
  await flush();
  cleanup();
  vi.restoreAllMocks();
});

const ENTRIES = [
  E.default,
  E.sub,
  E.org,
  E.one,
  E.two,
  E.newCodex,
  E.newKimi,
  E.copilot,
  E.gemini,
] as const;

test("sign_in_opens_the_chooser", async () => {
  const mounts: [string, Props, RegExp][] = [
    ["the Use my settings row", { connection: "inherit", place: "row" }, /^Sign in/],
    ["a connection's row", { connection: P.org.id, place: "row" }, /^Sign in/],
    ["an agent connection's row", { connection: P.one.id, place: "row" }, /^Sign in/],
    ["an own row", { own: "copilot", place: "row" }, /^Sign in/],
    [
      "the form",
      { connection: P.one.id, place: "form", focus: { to: "agent", id: "codex-acp" } },
      /^Sign in/,
    ],
    ["the list", { place: "list", onNewConnection: vi.fn() }, /^Sign in somewhere else/],
    ["the card", { connection: P.org.id, place: "card", onSignedIn: vi.fn() }, /^Sign in/],
  ];
  for (const [where, props, name] of mounts) {
    resetAll();
    await mount(props);
    const { dialog } = await openChooser(document.body, name);
    expect(dialog, where).toHaveAttribute("aria-modal", "true");
    expect(screen.getAllByRole("dialog"), where).toHaveLength(1);
    expect(account.accountSignInChoices, where).not.toHaveBeenCalled();
    expect(account.accountSignIn, where).not.toHaveBeenCalled();
    expect(account.agentsOwnSignIn, where).not.toHaveBeenCalled();
    expect(opener.open, where).not.toHaveBeenCalled();
    cleanup();
  }
});

test("the_texts_are_the_spec_s", async () => {
  await mount({ connection: "inherit", place: "row" });
  const { dialog } = await openChooser();
  expect(dialog).toHaveAccessibleName(CHOOSER);
  const text = pageText(dialog);
  expect(text).toContain(C.under);
  expect(within(dialog).getByRole("heading", { name: C.notOffered })).toBeInTheDocument();
  for (const line of [
    "opencode: not installed",
    "vibe-acp: needs vibe",
    "qwen: connections for this agent are not available on this system",
  ]) {
    expect(text).toContain(line);
  }
  expect(text).toContain(C.addElsewhere);
  expect(within(dialog).queryByRole("button", { name: /^New connection/ })).toBeNull();
  for (const name of ENTRIES.filter((n) => !n.startsWith("New connection"))) {
    expect(entry(name), name).toBeInTheDocument();
  }
  expect(within(dialog).getByRole("button", { name: "Close" })).toBeEnabled();
  expect(statusLine(dialog)).toBeInTheDocument();
  // Agent programs show only as commands in code spans.
  const brands = within(dialog)
    .queryAllByText(BRAND)
    .filter((el) => el.tagName !== "CODE");
  expect(brands.map((el) => el.textContent)).toEqual([]);
  expect(within(dialog).getAllByText("claude", { selector: "code" }).length).toBeGreaterThan(0);
});

test("every_kind_is_named", async () => {
  await mount({ place: "list", onNewConnection: vi.fn() });
  await openChooser(document.body, /^Sign in somewhere else/);
  const kinds: [string, string][] = [
    [E.default, C.own],
    [E.sub, C.folder],
    [E.org, C.folder],
    [E.one, C.folder],
    [E.two, C.folder],
    [E.newCodex, C.folder],
    [E.newKimi, C.folder],
    [E.copilot, C.own],
    [E.gemini, C.own],
  ];
  for (const [name, kind] of kinds) {
    const line = described(entry(name));
    expect(line, name).toContain(kind);
    expect(line, name).not.toContain(kind === C.own ? C.folder : C.own);
  }
});

test("not_offered_rows_are_text", async () => {
  await mount({ place: "list", onNewConnection: vi.fn() });
  const { dialog } = await openChooser(document.body, /^Sign in somewhere else/);
  const heading = within(dialog).getByRole("heading", { name: C.notOffered });
  for (const command of ["opencode", "vibe-acp", "qwen"]) {
    expect(maybeEntry(command), command).toBeNull();
    const buttons = within(dialog)
      .queryAllByRole("button")
      .filter((b) => (b.textContent ?? "").includes(command));
    expect(buttons, command).toEqual([]);
    const code = within(dialog)
      .getAllByText(command, { selector: "code" })
      .find((el) => heading.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_FOLLOWING);
    expect(code, `${command} is listed after the heading`).toBeDefined();
    expect(code?.closest("button")).toBeNull();
  }
  expect(within(dialog).queryByRole("button", { name: /not installed|needs vibe/ })).toBeNull();
});

test("focus_opens_where_pressed", async () => {
  const add = vi.fn();
  const cases: [string, Props, string][] = [
    ["a connection's row", { connection: P.two.id, place: "row" }, E.two],
    ["the Use my settings row", { connection: "inherit", place: "row" }, E.default],
    ["a default-agent connection's card", { connection: P.org.id, place: "card" }, E.org],
    ["an own row", { own: "gemini", place: "row" }, E.gemini],
    // An agent lands on its first connection, else its new connection, else its own entry.
    [
      "an agent with connections",
      { connection: P.org.id, place: "form", focus: { to: "agent", id: "codex-acp" } },
      E.one,
    ],
    [
      "an agent with none",
      {
        connection: P.org.id,
        place: "form",
        focus: { to: "agent", id: "kimi" },
        onNewConnection: add,
      },
      E.newKimi,
    ],
    [
      "an own agent",
      { connection: P.org.id, place: "form", focus: { to: "agent", id: "copilot" } },
      E.copilot,
    ],
    [
      "an agent only under Not offered here",
      { connection: P.org.id, place: "form", focus: { to: "agent", id: "opencode" } },
      E.default,
    ],
    [
      "an agent with no entry here",
      { connection: P.org.id, place: "form", focus: { to: "agent", id: "kimi" } },
      E.default,
    ],
    ["the default", { connection: P.org.id, place: "form", focus: { to: "default" } }, E.default],
    [
      "a named connection",
      { connection: P.org.id, place: "form", focus: { to: "connection", id: P.two.id } },
      E.two,
    ],
  ];
  for (const [where, props, target] of cases) {
    resetAll();
    await mount(props);
    await openChooser();
    await waitFor(() => expect(focused(), where).toBe(entry(target)));
    cleanup();
  }
});

test("arrows_home_and_end_move", async () => {
  await mount({ place: "list", onNewConnection: vi.fn() });
  await openChooser(document.body, /^Sign in somewhere else/);
  const order = inOrder(ENTRIES.map((name) => entry(name)));
  await waitFor(() => expect(focused()).toBe(order[0]));
  await key("ArrowUp");
  expect(focused(), "Up does not wrap").toBe(order[0]);
  for (let at = 1; at < order.length; at += 1) {
    await key("ArrowDown");
    expect(focused()).toBe(order[at]);
  }
  await key("ArrowDown");
  expect(focused(), "Down does not wrap").toBe(order[order.length - 1]);
  await key("ArrowUp");
  expect(focused()).toBe(order[order.length - 2]);
  await key("Home");
  expect(focused()).toBe(order[0]);
  await key("End");
  expect(focused()).toBe(order[order.length - 1]);
  expect(chooser()).toBeInTheDocument();
});

test("escape_returns_focus", async () => {
  await mount({ connection: "inherit", place: "row" });
  await openChooser();
  await key("Escape");
  await chooserGone();
  await waitFor(() => expect(focused()).toBe(signInButton()));

  await openChooser();
  await click(within(chooser()).getByRole("button", { name: "Close" }));
  await chooserGone();
  await waitFor(() => expect(focused()).toBe(signInButton()));
  expect(account.accountSignInChoices).not.toHaveBeenCalled();
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("focus_falls_back_to_the_row_name", async () => {
  resetAll({ profiles: [P.inherit, P.sub] });
  account.accountSignInChoices = vi.fn().mockResolvedValue(CHOICES);
  const { ProfilesPanel } = await import("../../src/profiles/ProfilesPanel");
  const { TerminalOpener } = await import("../../src/workspace/terminalOpener");
  render(
    <TerminalOpener.Provider value={opener}>
      <ProfilesPanel />
    </TerminalOpener.Provider>,
  );
  await screen.findByRole("button", { name: P.inherit.name });
  const pressed = await waitFor(() => {
    const found = screen
      .getAllByRole("button", { name: /^Sign in…?$/ })
      .find((b) => described(b).includes(P.inherit.name));
    expect(found).toBeDefined();
    return found as HTMLElement;
  });
  await click(pressed);
  await waitFor(() => expect(chooser()).toBeInTheDocument());
  await waitFor(() => entry(E.default));
  await click(entry(E.default));
  await chooserGone();
  const panel = await screen.findByRole("dialog");
  await click(await within(panel).findByRole("button", { name: CHOICES[0].label }));
  await waitFor(() => expect(account.accountSignIn).toHaveBeenCalledWith("inherit", CHOICES[0].id));
  // The sign-in ends with the agent's settings sending every run elsewhere: no Sign in comes back.
  account.accountAuthStatus.mockImplementation((connection: string) =>
    Promise.resolve(
      connection === "inherit" ? status("signedOut", null, ROUTED_HOST) : status("signedOut"),
    ),
  );
  await emit({ loginId: LOGIN_ID, phase: "done" });
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await waitFor(() => expect(pressed.isConnected).toBe(false));
  await waitFor(() => expect(focused()).toBe(screen.getByRole("button", { name: P.inherit.name })));
});

test("entries_are_described", async () => {
  resetAll({ statuses: { ...WORLD.statuses, [P.org.id]: "pending" } });
  await mount({ connection: "inherit", place: "row" });
  const { dialog } = await openChooser();
  expect(dialog).toHaveAttribute("aria-modal", "true");
  expect(dialog).toHaveAccessibleName(CHOOSER);
  const states: [string, string][] = [
    [E.default, "Not signed in"],
    [E.sub, "Signed in (subscription)"],
    [E.org, "Checking…"],
    [E.one, "Not signed in"],
    [E.two, "Signed in"],
    [E.copilot, "Not signed in"],
    [E.gemini, "Unknown"],
  ];
  for (const [name, line] of states) {
    await waitFor(() => expect(described(entry(name)), name).toContain(line));
  }
  expect(described(entry(E.one))).not.toContain("Signed in");
  cleanup();

  resetAll();
  setOwn("copilot", "authenticated", "fake.person@example.invalid");
  await mount({ connection: "inherit", place: "row" });
  await openChooser();
  await waitFor(() =>
    expect(described(entry(E.copilot))).toContain("Signed in as fake.person@example.invalid"),
  );
});

test("no_agent_runs_when_it_opens", async () => {
  await mount({ connection: "inherit", place: "row" });
  await openChooser();
  await waitFor(() => expect(described(entry(E.gemini))).toContain("Unknown"));
  await flush();
  const asked = agents.agentsAuthStatus.mock.calls;
  expect(asked.map((c) => c[0])).toEqual(expect.arrayContaining(["copilot", "gemini"]));
  for (const call of asked) expect(call[1], `${call[0]} asked with check`).not.toBe(true);
  for (const id of ["opencode", "vibe-acp", "qwen"]) {
    expect(asked.map((c) => c[0])).not.toContain(id);
  }
  const folders = account.accountAuthStatus.mock.calls.filter((c) =>
    [P.one.id, P.two.id].includes(c[0] as string),
  );
  expect(folders.map((c) => c[0])).toEqual(expect.arrayContaining([P.one.id, P.two.id]));
  for (const call of folders) expect(call[2], `${call[0]} asked with check`).not.toBe(true);
  expect(account.agentsOwnSignIn).not.toHaveBeenCalled();
  expect(account.accountSignInTerminal).not.toHaveBeenCalled();
  expect(account.accountSignIn).not.toHaveBeenCalled();
  expect(opener.open).not.toHaveBeenCalled();
});

test("an_unconsented_program_reads_not_checked", async () => {
  resetAll({ statuses: { ...WORLD.statuses, [P.one.id]: status("notChecked") } });
  await mount({ connection: "inherit", place: "row" });
  const { dialog } = await openChooser();
  await waitFor(() => expect(described(entry(E.one))).toContain("Not checked"));
  const check = within(dialog).getByRole("button", { name: /^Check/ });
  account.accountAuthStatus.mockImplementation(() => Promise.resolve(status("signedOut")));
  await click(check);
  await waitFor(() =>
    expect(account.accountAuthStatus).toHaveBeenCalledWith(P.one.id, false, true),
  );
  await waitFor(() => expect(described(entry(E.one))).toContain("Not signed in"));
  expect(account.accountSignInTerminal).not.toHaveBeenCalled();
  cleanup();

  resetAll();
  setOwn("copilot", "notChecked");
  await mount({ connection: "inherit", place: "row" });
  const second = await openChooser();
  await waitFor(() => expect(described(entry(E.copilot))).toContain("Not checked"));
  expect(agents.agentsAuthStatus).not.toHaveBeenCalledWith("copilot", true);
  setOwn("copilot", "unauthenticated");
  await click(within(second.dialog).getByRole("button", { name: /^Check/ }));
  await waitFor(() => expect(agents.agentsAuthStatus).toHaveBeenCalledWith("copilot", true));
  await waitFor(() => expect(described(entry(E.copilot))).toContain("Not signed in"));
  expect(account.agentsOwnSignIn).not.toHaveBeenCalled();
});

test("new_connection_only_with_the_form", async () => {
  await mount({ connection: P.org.id, place: "row" });
  const first = await openChooser();
  expect(within(first.dialog).queryByRole("button", { name: /^New connection/ })).toBeNull();
  expect(pageText(first.dialog)).toContain(C.addElsewhere);
  cleanup();

  resetAll();
  const onNewConnection = vi.fn();
  await mount({ connection: P.one.id, place: "form", onNewConnection });
  const { dialog } = await openChooser();
  expect(entry(E.newCodex)).toBeInTheDocument();
  expect(pageText(dialog)).not.toContain(C.addElsewhere);
  await click(entry(E.newKimi));
  await waitFor(() => expect(onNewConnection).toHaveBeenCalledWith("kimi"));
  expect(onNewConnection).toHaveBeenCalledTimes(1);
  expect(account.accountSignInTerminal).not.toHaveBeenCalled();
});

test("a_routed_default_is_described_and_inert", async () => {
  resetAll({
    statuses: { ...WORLD.statuses, inherit: status("signedOut", null, ROUTED_HOST) },
  });
  await mount({ connection: P.org.id, place: "row" });
  await openChooser();
  const routed = await waitFor(() => {
    const el = entry(E.default);
    expect(described(el)).toContain(C.routed(ROUTED_HOST));
    return el;
  });
  expect(routed).toHaveAttribute("aria-disabled", "true");
  expect(routed).not.toBeDisabled();
  act(() => routed.focus());
  expect(focused()).toBe(routed);
  await click(routed);
  await flush();
  expect(account.accountSignInChoices).not.toHaveBeenCalled();
  expect(account.accountSignIn).not.toHaveBeenCalled();
  expect(screen.getAllByRole("dialog")).toHaveLength(1);
  expect(chooser()).toBeInTheDocument();
});

test("every_account_connection_is_listed", async () => {
  await mount({ connection: "inherit", place: "row" });
  const { dialog } = await openChooser();
  for (const name of [E.sub, E.org]) {
    expect(described(entry(name)), name).toContain(C.folder);
  }
  expect(within(dialog).queryByRole("button", { name: /Fake gateway/ })).toBeNull();
  await waitFor(() =>
    expect(account.accountAuthStatus.mock.calls.map((c) => c[0])).toEqual(
      expect.arrayContaining(["inherit", P.sub.id, P.org.id, P.one.id, P.two.id]),
    ),
  );
});

test("windows_offers_codex_acp_as_its_own_sign_in", async () => {
  resetAll({ profiles: [P.inherit], rows: [R.codexOwn, R.copilot] });
  account.agentsOwnSignIn.mockResolvedValue({
    ptyId: "pty-fake-own-codex",
    title: "Sign in: codex-acp",
  });
  await mount({ place: "list", onNewConnection: vi.fn() });
  const { dialog } = await openChooser(document.body, /^Sign in somewhere else/);
  const own = entry("codex-acp");
  expect(described(own)).toContain(C.own);
  expect(within(dialog).queryByRole("button", { name: /^New connection/ })).toBeNull();
  await click(own);
  await waitFor(() => expect(account.agentsOwnSignIn).toHaveBeenCalledWith("codex-acp"));
  expect(account.accountSignInTerminal).not.toHaveBeenCalled();
  await waitFor(() =>
    expect(opener.open).toHaveBeenCalledWith("pty-fake-own-codex", "Sign in: codex-acp"),
  );
});

const CHOOSER_PATH = "../../src/profiles/SignInChooser";

// After a module reset the mocked calls are made again; the world is set once they are.
const mocked = async () => {
  await import("../../src/api");
  await import("../../src/profiles/accountApi");
  await import("../../src/agents/agentsApi");
  resetAll();
};

test("loading_is_busy_and_a_failure_alerts", async () => {
  let release: () => void = () => {};
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  vi.resetModules();
  vi.doMock(CHOOSER_PATH, async () => {
    await gate;
    return await vi.importActual<Record<string, unknown>>(CHOOSER_PATH);
  });
  try {
    await mocked();
    await mount({ connection: "inherit", place: "row" });
    const button = await screen.findByRole("button", { name: /^Sign in/ });
    await click(button);
    await waitFor(() => expect(button).toHaveAttribute("aria-busy", "true"));
    expect(screen.queryByRole("dialog")).toBeNull();
    await act(async () => release());
    await waitFor(() => expect(chooser()).toBeInTheDocument());
    expect(button).not.toHaveAttribute("aria-busy", "true");
    cleanup();

    vi.resetModules();
    vi.doMock(CHOOSER_PATH, () => {
      throw new Error("fake chunk load failure");
    });
    await mocked();
    await mount({ connection: "inherit", place: "row" });
    const again = await screen.findByRole("button", { name: /^Sign in/ });
    act(() => again.focus());
    await click(again);
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(C.failedLoad);
    expect(focused()).toBe(again);
    expect(screen.queryByRole("dialog")).toBeNull();
  } finally {
    vi.doUnmock(CHOOSER_PATH);
    vi.resetModules();
  }
});
