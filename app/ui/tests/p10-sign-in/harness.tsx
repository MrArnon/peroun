import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, type Mock, vi } from "vitest";
import type { AgentDescription, AgentEvent, AuthMethod } from "../../src/agent-types";
import type { AgentInfo, AgentList } from "../../src/api";

type Status = { state: string; account: string | null };
type ExitPayload = { id: string; code: number | null };

interface Shared {
  agents: Record<string, Mock>;
  api: Record<string, Mock>;
  apiExit: Array<(p: ExitPayload) => void>;
  eventExit: Array<(e: { event: string; id: number; payload: ExitPayload }) => void>;
  status: Record<string, Status | Error>;
  descriptions: Record<string, AgentDescription>;
}

const never = () => new Promise<never>(() => {});

// Kept on globalThis so a harness evaluated again after vi.resetModules shares the same mocks.
const g = globalThis as { __p10SignIn?: Shared };
if (!g.__p10SignIn) {
  g.__p10SignIn = {
    agents: {},
    api: {},
    apiExit: [],
    eventExit: [],
    status: {},
    descriptions: {},
  };
}
export const shared: Shared = g.__p10SignIn;

const agentsFn = (name: string): Mock => {
  shared.agents[name] ??= vi.fn(never);
  return shared.agents[name];
};
const apiFn = (name: string): Mock => {
  shared.api[name] ??= vi.fn(never);
  return shared.api[name];
};

export const agents = new Proxy({} as Record<string, Mock>, {
  get: (_t, name: string) => agentsFn(name),
});
export const api = new Proxy({} as Record<string, Mock>, {
  get: (_t, name: string) => apiFn(name),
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

const API_NAMES = ["agentsList", "agentsRefreshHistory", "onPtyExit", "agentSignInTerminal"];

export const apiMock = async (original: () => Promise<Record<string, unknown>>) => {
  const out: Record<string, unknown> = { ...(await original()) };
  for (const name of API_NAMES) out[name] = (...args: unknown[]) => apiFn(name)(...args);
  return out;
};

export const eventMock = async (original: () => Promise<Record<string, unknown>>) => ({
  ...(await original()),
  listen: (name: string, cb: Shared["eventExit"][number]) => {
    if (name === "pty-exit") shared.eventExit.push(cb);
    return Promise.resolve(() => {});
  },
});

export const ROW_A: AgentInfo = {
  id: "fake-alpha",
  name: "fake-alpha --acp",
  command: "fake-alpha --acp",
  found: "/fake/bin/fake-alpha",
  chosen: null,
  hint: "npm",
  licence: "MIT",
  custom: false,
  consented: true,
};

export const ROW_G: AgentInfo = {
  id: "fake-gamma",
  name: "fake-gamma acp",
  command: "fake-gamma acp",
  found: "/fake/bin/fake-gamma",
  chosen: null,
  hint: "uv",
  licence: "Apache-2.0",
  custom: false,
  consented: true,
};

export const list = (rows: AgentInfo[]): AgentList => ({ agents: rows, notice: null });

export const OWN: AuthMethod = {
  id: "fake-browser",
  name: "Fake browser sign-in",
  description: "Opens a fake page",
  terminal: false,
};
export const TERMINAL: AuthMethod = {
  id: "fake-terminal",
  name: "Fake terminal sign-in",
  description: "Runs a fake command in a terminal",
  terminal: true,
};

export const describeAs = (over: { authStatus?: boolean; logout?: boolean } = {}) =>
  ({
    protocolVersion: 1,
    name: "Fake Agent Program",
    version: "0.0.1-fake",
    loadSession: true,
    listSessions: false,
    resumeSession: true,
    closeSession: false,
    images: false,
    authMethods: [OWN, TERMINAL],
    authStatus: false,
    logout: false,
    ...over,
  }) as AgentDescription;

export const ACCOUNT = "fake.person@example.invalid";

export function resetAll(rows: AgentInfo[] = [ROW_A, ROW_G]): void {
  vi.resetModules();
  localStorage.clear();
  // tests/setup.ts writes these keys again on every clear.
  localStorage.removeItem("peroun.collapseGroupsByDefault");
  localStorage.removeItem("peroun.settingsFolded");
  sessionStorage.clear();
  for (const fn of Object.values(shared.agents)) fn.mockReset().mockImplementation(never);
  for (const fn of Object.values(shared.api)) fn.mockReset().mockImplementation(never);
  shared.apiExit.length = 0;
  shared.eventExit.length = 0;
  shared.status = {};
  shared.descriptions = {};
  api.agentsList.mockResolvedValue(list(rows));
  api.onPtyExit.mockImplementation((...args: unknown[]) => {
    const cb = args.find((a) => typeof a === "function") as Shared["apiExit"][number] | undefined;
    if (cb) shared.apiExit.push(cb);
    return Promise.resolve(() => {});
  });
  agents.agentsDescribe.mockImplementation((id: string) =>
    Promise.resolve(shared.descriptions[id] ?? describeAs()),
  );
  agents.agentsAuthStatus.mockImplementation((id: string) => {
    const answer = shared.status[id] ?? { state: "notDeclared", account: null };
    return answer instanceof Error ? Promise.reject(answer) : Promise.resolve(answer);
  });
}

export const setStatus = (id: string, state: string, account: string | null = null) => {
  shared.status[id] = { state, account };
};

export const emitExit = (id: string, code: number | null) =>
  act(async () => {
    for (const cb of [...shared.apiExit]) cb({ id, code });
    for (const cb of [...shared.eventExit]) cb({ event: "pty-exit", id: 0, payload: { id, code } });
  });

export async function seen() {
  return (await import("../../src/agents/authSeen")) as {
    noteAuth(agentId: string, event: AgentEvent): void;
    seenState(agentId: string): "signedIn" | "notSignedIn" | "signedOut" | "notChecked";
  };
}

export const READY = {
  kind: "ready",
  agentSessionId: "fake-session-1",
  model: "fake-model",
  permissionMode: "default",
  cwd: "/tmp/fake-project",
  mcpServers: [],
  slashCommands: [],
} as unknown as AgentEvent;

export const AUTH_REQUIRED = { kind: "authRequired", methods: [OWN] } as unknown as AgentEvent;

export async function renderAgents(open: Mock = vi.fn(), rows: AgentInfo[] = [ROW_A, ROW_G]) {
  const AgentSettings = (await import("../../src/agents/AgentSettings")).default;
  const { TerminalOpener } = await import("../../src/workspace/terminalOpener");
  const result = render(
    <TerminalOpener.Provider value={{ open, focus() {} }}>
      <AgentSettings />
    </TerminalOpener.Provider>,
  );
  await waitFor(() => expect(document.querySelector(".agent-settings")).not.toBeNull());
  await waitFor(() => expect(api.agentsList).toHaveBeenCalled());
  for (const row of rows) await waitFor(() => innermost(row.name));
  return result;
}

export const innermostAll = (text: string, scope: HTMLElement = document.body): HTMLElement[] =>
  Array.from(scope.querySelectorAll<HTMLElement>("*")).filter(
    (el) =>
      (el.textContent ?? "").includes(text) &&
      !Array.from(el.children).some((child) => (child.textContent ?? "").includes(text)),
  );

export const innermost = (text: string, scope?: HTMLElement): HTMLElement => {
  const found = innermostAll(text, scope);
  if (found.length === 0) throw new Error(`no element holds ${JSON.stringify(text)}`);
  return found[0];
};

// The smallest ancestor of the agent's name that holds exactly one "Choose program…" button.
export const rowOf = (agent: { name: string }): HTMLElement => {
  let el: HTMLElement | null = innermost(agent.name);
  while (el && within(el).queryAllByRole("button", { name: "Choose program…" }).length === 0) {
    el = el.parentElement;
  }
  if (!el) throw new Error(`no row of ${agent.name}`);
  return el;
};

const quoted = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
export const naming = (start: string, agent: { command: string }) =>
  new RegExp(`^${quoted(start)}\\b.*${quoted(agent.command)}`);

export const signInOpener = (agent: AgentInfo) =>
  within(rowOf(agent)).getByRole("button", { name: naming("Sign in", agent) });

// The sign-in state's "Check"; the row's description "Check" when the two are one button.
export const stateCheck = (agent: AgentInfo): HTMLElement => {
  const row = rowOf(agent);
  const own = within(row).queryAllByRole("button", {
    name: (name) => /^Check\b/.test(name) && name !== "Check",
  });
  if (own.length > 0) return own[0];
  return within(row).getByRole("button", { name: "Check" });
};

export const describeCheck = (agent: AgentInfo) =>
  within(rowOf(agent)).getByRole("button", { name: "Check" });

export const choice = (name: RegExp): HTMLElement => {
  const found = [
    ...screen.queryAllByRole("button", { name }),
    ...screen.queryAllByRole("menuitem", { name }),
  ];
  if (found.length !== 1)
    throw new Error(`expected one choice ${String(name)}, got ${found.length}`);
  return found[0];
};

export const click = (el: HTMLElement) => act(async () => fireEvent.click(el));

export const rowText = (agent: AgentInfo) => rowOf(agent).textContent ?? "";

export function deferred<T>() {
  let resolve: (value: T) => void = () => {};
  let reject: (reason: unknown) => void = () => {};
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

export const statusRegions = () => screen.queryAllByRole("status");
export const progressShown = () =>
  statusRegions().some((el) => (el.textContent ?? "").includes("Signing in…"));
