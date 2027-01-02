import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentProps } from "react";
import { expect, type Mock, vi } from "vitest";
import type { PtyExit } from "../../src/api";
import type AccountSignInType from "../../src/profiles/AccountSignIn";
import { account, accountListeners, resetAccount, status } from "../p10-account/helpers";
import { mocks, resetApi } from "../workspace/helpers";
// Loads the mocked api now, so its factory's reset runs before a case sets the world.
import "../../src/api";

export type Props = ComponentProps<typeof AccountSignInType>;
type OwnAnswer = { state: string; account: string | null };

interface Shared {
  agents: Record<string, Mock>;
  own: Record<string, OwnAnswer | Error | "pending">;
  exits: Set<(p: PtyExit) => void>;
  ready: string[];
}

const never = () => new Promise<never>(() => {});

// Kept on globalThis so a suite that resets its modules still reads the same mocks.
const g = globalThis as { __p14SignIn?: Shared };
g.__p14SignIn ??= { agents: {}, own: {}, exits: new Set(), ready: [] };
const shared: Shared = g.__p14SignIn;

const agentsFn = (name: string): Mock => {
  shared.agents[name] ??= vi.fn(never);
  return shared.agents[name];
};

export const agents = new Proxy({} as Record<string, Mock>, {
  get: (_t, name: string) => agentsFn(name),
});

const skipped = (name: string | symbol) =>
  typeof name !== "string" || name === "then" || name === "__esModule" || name === "default";

export const agentsApiMock = () =>
  new Proxy(
    {},
    {
      get: (_t, name) => (skipped(name) ? undefined : agentsFn(name as string)),
      has: (_t, name) => !skipped(name),
    },
  );

// Every account call the page makes reaches the shared mocks, the new row calls included.
export const accountApiMock = () => {
  resetAccount();
  return new Proxy(
    {},
    {
      get: (_t, name) =>
        skipped(name) ? undefined : (...args: unknown[]) => account[name as string]?.(...args),
      has: (_t, name) => !skipped(name),
    },
  );
};

export const CHOOSER = "Where do you want to sign in?";

export const C = {
  under:
    "Each agent signs in on its own. Sessions of different agents run side by side, each with its own sign-in.",
  notOffered: "Not offered here",
  folder: "A folder of its own",
  own: "Its own sign-in, one account, in your own setup",
  addElsewhere: "Add a connection under Settings, Connections.",
  somewhereElse: "Sign in somewhere else…",
  failedLoad: "The sign-in choices could not load.",
  signedInAlready: "This connection is signed in already",
  notFound: "The agent program was not found",
  unknownOwn: "The agent shows its sign-in in its own screen.",
  noSignOut: "This agent signs out in its own way; see its help.",
  copilotSignOut: "Run copilot, then type /logout.",
  routed: (host: string) => `Sends every run to ${host}; a sign-in here would not be used`,
} as const;

export const ROUTED_HOST = "gateway.example.invalid";
export const PERSON = "fake.person@example.invalid";

const profile = (id: string, name: string, kind: Record<string, unknown>) => ({
  id,
  name,
  kind,
  models: null,
  hasSecret: false,
});

export const P = {
  inherit: profile("inherit", "Use my settings", { type: "inherit" }),
  gateway: profile("gw-fake", "Fake gateway", {
    type: "gateway",
    baseUrl: "https://gateway.example.invalid",
  }),
  sub: profile("acct-fake-sub", "Fake subscription", { type: "account", signIn: "subscription" }),
  org: profile("acct-fake-org", "Fake organization", { type: "account", signIn: "organization" }),
  one: profile("agent-fake-one", "Fake folder one", { type: "agentAccount", agent: "codex-acp" }),
  two: profile("agent-fake-two", "Fake folder two", { type: "agentAccount", agent: "codex-acp" }),
};

export const FOLDER_WHY =
  "It keeps its sign-in in a folder Peroun gives it, so it can have more than one account.";
export const GEMINI_STEP =
  "Choose the sign-in with your account. If it starts without asking, type /auth.";

type Row = {
  id: string;
  command: string;
  kind: "folder" | "own" | null;
  ready: boolean;
  missing: string | null;
  unavailable: string | null;
  why: string | null;
  step: string | null;
  signOut: string | null;
};

const row = (over: Partial<Row> & { id: string }): Row => ({
  command: over.id,
  kind: "own",
  ready: true,
  missing: null,
  unavailable: null,
  why: null,
  step: null,
  signOut: null,
  ...over,
});

export const R = {
  codex: row({ id: "codex-acp", kind: "folder", why: FOLDER_WHY }),
  kimi: row({ id: "kimi", kind: "folder", why: FOLDER_WHY }),
  copilot: row({
    id: "copilot",
    why: "It keeps its sign-in outside any folder Peroun can give it and has no sign-in status command.",
    signOut: "Run `copilot`, then type /logout.",
  }),
  gemini: row({
    id: "gemini",
    why: "It has no sign-in status command and signs in only in its own screen.",
    step: GEMINI_STEP,
  }),
  opencode: row({ id: "opencode", ready: false, unavailable: "Not installed" }),
  vibe: row({
    id: "vibe-acp",
    ready: false,
    missing: "vibe",
    step: "Choose the sign-in with your account.",
  }),
  qwen: row({
    id: "qwen",
    kind: null,
    ready: false,
    unavailable: "Connections for this agent are not available on this system",
  }),
  // A folder row off its systems signs in its own way.
  codexOwn: row({
    id: "codex-acp",
    kind: "own",
    why: "Its folder of its own was not checked on this system, so it signs in in your own setup.",
    step: "Open the address and enter the code it shows.",
    signOut: "Run `codex logout`.",
  }),
};

export const E = {
  default: "The default agent (claude)",
  sub: "Fake subscription (claude)",
  org: "Fake organization (claude)",
  one: "Fake folder one (codex-acp)",
  two: "Fake folder two (codex-acp)",
  newCodex: "New connection for codex-acp…",
  newKimi: "New connection for kimi…",
  copilot: "copilot",
  gemini: "gemini",
} as const;

export type World = {
  profiles?: unknown[];
  rows?: Row[];
  statuses?: Record<string, ReturnType<typeof status> | "pending">;
  own?: Record<string, OwnAnswer | "pending">;
};

export const WORLD: Required<World> = {
  profiles: [P.inherit, P.gateway, P.sub, P.org, P.one, P.two],
  rows: [R.codex, R.copilot, R.gemini, R.opencode, R.vibe, R.qwen, R.kimi],
  statuses: {
    inherit: status("signedOut"),
    [P.gateway.id]: status("signedOut"),
    [P.sub.id]: status("signedIn", "subscription"),
    [P.org.id]: status("signedOut"),
    [P.one.id]: status("signedOut"),
    [P.two.id]: status("signedIn"),
  },
  own: {
    copilot: { state: "unauthenticated", account: null },
    gemini: { state: "unknown", account: null },
  },
};

export const PTY = "pty-fake-p14-1";
export const opener = { open: vi.fn(), focus: vi.fn() };

// A world of connections and rows; each part of it can be replaced by a case.
export const setWorld = (over: World = {}) => {
  const world = { ...WORLD, ...over };
  mocks.profilesList = vi.fn().mockResolvedValue(world.profiles);
  account.agentsAccountRows = vi.fn().mockResolvedValue(world.rows);
  account.accountAuthStatus = vi.fn((connection: string) => {
    const answer = world.statuses[connection] ?? status("signedOut");
    return answer === "pending" ? never() : Promise.resolve(answer);
  });
  shared.own = { ...world.own };
  // The entries every chooser of this world shows once its rows are in.
  shared.ready = [
    "The default agent (claude)",
    ...world.rows.filter((r) => r.ready && r.kind === "own").map((r) => r.command),
    ...(world.profiles as { name: string; kind: { type: string; agent?: string } }[])
      .filter((p) => p.kind.type === "agentAccount")
      .map((p) => `${p.name} (${world.rows.find((r) => r.id === p.kind.agent)?.command})`),
  ];
  agents.agentsAuthStatus.mockImplementation((id: string) => {
    const answer = shared.own[id] ?? { state: "unknown", account: null };
    if (answer === "pending") return never();
    return answer instanceof Error ? Promise.reject(answer) : Promise.resolve(answer);
  });
};

export const setOwn = (id: string, state: string, who: string | null = null) => {
  shared.own[id] = { state, account: who };
};

export const resetAll = (over: World = {}) => {
  const kept = [...accountListeners];
  resetApi();
  resetAccount();
  for (const cb of kept) accountListeners.add(cb);
  for (const fn of Object.values(shared.agents)) fn.mockReset().mockImplementation(never);
  shared.exits.clear();
  account.accountSignInChoices = vi.fn().mockResolvedValue([]);
  account.accountSignInTerminal = vi
    .fn()
    .mockResolvedValue({ ptyId: PTY, title: "Sign in: codex-acp", login: false });
  account.accountSignInTabState = vi.fn().mockResolvedValue(tab());
  account.agentsOwnSignIn = vi.fn().mockResolvedValue({ ptyId: PTY, title: "Sign in: copilot" });
  account.accountSignInUrl = vi.fn().mockResolvedValue(null);
  mocks.ptyList = vi.fn().mockResolvedValue([{ id: PTY, sessionId: "", exited: null }]);
  mocks.onPtyExit = vi.fn((cb: (p: PtyExit) => void) => {
    shared.exits.add(cb);
    return Promise.resolve(() => {
      shared.exits.delete(cb);
    });
  });
  opener.open.mockReset();
  opener.focus.mockReset();
  mocks.profilesDefaultGet = account.profilesDefaultGet;
  mocks.profilesDefaultSet = account.profilesDefaultSet;
  localStorage.clear();
  sessionStorage.clear();
  setWorld(over);
};

export const tab = (address: string | null = null) => ({
  address,
  atPrompt: false,
  refused: false,
  ended: false,
  code: null,
});

export const ptyExited = (id: string, code: number | null) =>
  act(async () => {
    for (const cb of [...shared.exits]) cb({ id, code });
    await new Promise((r) => setTimeout(r, 20));
  });

export async function mount(props: Props) {
  const { TerminalOpener } = await import("../../src/workspace/terminalOpener");
  const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;
  return render(
    <TerminalOpener.Provider value={opener}>
      <AccountSignIn {...props} />
    </TerminalOpener.Provider>,
  );
}

export const click = (el: Element) =>
  act(async () => {
    fireEvent.click(el);
  });

export const key = (name: string, el: Element = document.activeElement ?? document.body) =>
  act(async () => {
    fireEvent.keyDown(el, { key: name, code: name });
  });

export const flush = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 20)));

export const pageText = (root: Element = document.body) =>
  (root.textContent ?? "").replace(/\s+/g, " ");

export const waitText = (text: string, root?: Element) =>
  waitFor(() => expect(pageText(root)).toContain(text));

const escapeRe = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
export const starting = (text: string) => new RegExp(`^${escapeRe(text)}`);

export const chooser = () => screen.getByRole("dialog", { name: CHOOSER });
export const chooserShown = () => screen.findByRole("dialog", { name: CHOOSER });
export const chooserGone = () =>
  waitFor(() => expect(screen.queryByRole("dialog", { name: CHOOSER })).toBeNull());

export const entry = (name: string, root: HTMLElement = chooser()) =>
  within(root).getByRole("button", { name: starting(name) });
export const maybeEntry = (name: string, root: HTMLElement = chooser()) =>
  within(root).queryByRole("button", { name: starting(name) });
export const findEntry = (name: string) => waitFor(() => entry(name), { timeout: 3000 });

// The text of every element an element's aria-describedby names.
export const described = (el: Element) =>
  (el.getAttribute("aria-describedby") ?? "")
    .split(/\s+/)
    .filter(Boolean)
    .map((id) => document.getElementById(id)?.textContent ?? "")
    .join(" ")
    .replace(/\s+/g, " ");

export const signInButton = (root: HTMLElement = document.body) =>
  within(root).queryByRole("button", { name: /^Sign in/ });

// Presses the mount's own "Sign in…" and waits for the chooser with its entries asked.
export async function openChooser(root: HTMLElement = document.body, name: RegExp = /^Sign in/) {
  const button = await waitFor(() => within(root).getByRole("button", { name }));
  await click(button);
  const dialog = await chooserShown();
  await waitFor(() => {
    for (const name of shared.ready) entry(name, dialog);
  });
  await flush();
  return { button, dialog };
}

export const focused = () => document.activeElement as HTMLElement | null;

export const inOrder = (els: HTMLElement[]) =>
  [...els].sort((a, b) =>
    a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : 1,
  );

export const statusLine = (root: HTMLElement = chooser()) => within(root).getByRole("status");

export const codeSpans = (root: Element = document.body) =>
  Array.from(root.querySelectorAll("code")).map((c) => (c.textContent ?? "").trim());

export const clipboard = (api: Record<string, unknown> | undefined) =>
  Object.defineProperty(navigator, "clipboard", { value: api, configurable: true });

export { account, status };
