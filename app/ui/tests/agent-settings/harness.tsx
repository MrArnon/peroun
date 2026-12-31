import { render, waitFor, within } from "@testing-library/react";
import { expect, type Mock, vi } from "vitest";
import type { AgentDescription } from "../../src/agent-types";
import type { AgentInfo, AgentList, HistoryReport } from "../../src/api";

export const AGENTS_API_NAMES = [
  "agentsPickProgram",
  "agentsClearProgram",
  "agentsAddCustom",
  "agentsUpdateCustom",
  "agentsRemoveCustom",
  "agentsForget",
  "agentsDescribe",
] as const;

const never = () => new Promise<never>(() => {});

export const agentsApi: Record<(typeof AGENTS_API_NAMES)[number], Mock> = {
  agentsPickProgram: vi.fn(never),
  agentsClearProgram: vi.fn(never),
  agentsAddCustom: vi.fn(never),
  agentsUpdateCustom: vi.fn(never),
  agentsRemoveCustom: vi.fn(never),
  agentsForget: vi.fn(never),
  agentsDescribe: vi.fn(never),
};

export const api: { agentsList: Mock; agentsRefreshHistory: Mock } = {
  agentsList: vi.fn(never),
  agentsRefreshHistory: vi.fn(never),
};

export const agentsApiMock = () => ({ ...agentsApi });

export const apiMock = async (original: () => Promise<Record<string, unknown>>) => ({
  ...(await original()),
  agentsList: (...args: unknown[]) => api.agentsList(...args),
  agentsRefreshHistory: (...args: unknown[]) => api.agentsRefreshHistory(...args),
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

export const ROW_B: AgentInfo = {
  id: "fake-beta",
  name: "fake-beta acp",
  command: "fake-beta acp",
  found: null,
  chosen: null,
  hint: "uv",
  licence: "Apache-2.0",
  custom: false,
  consented: false,
};

export const CUSTOM: AgentInfo = {
  id: "custom-1",
  name: "Fake custom one",
  command: "/fake/bin/fake-custom --fake-flag --fake-other",
  found: "/fake/bin/fake-custom",
  chosen: null,
  hint: null,
  licence: null,
  custom: true,
  consented: false,
};

export const list = (agents: AgentInfo[], notice: string | null = null): AgentList => ({
  agents,
  notice,
});

export const DESCRIPTION: AgentDescription = {
  protocolVersion: 1,
  name: "Fake Agent Program",
  version: "0.0.1-fake",
  loadSession: true,
  listSessions: false,
  resumeSession: true,
  closeSession: false,
  images: false,
  authMethods: [
    { id: "fake-login", name: "Fake sign-in method", description: null, terminal: false },
    { id: "fake-key", name: "Fake key method", description: "fake", terminal: true },
  ],
  authStatus: false,
  logout: false,
};

export const report = (over: Partial<HistoryReport> = {}): HistoryReport => ({
  supported: true,
  count: 0,
  truncated: false,
  dropped: 0,
  ...over,
});

export function resetMocks(agents: AgentInfo[] = [ROW_A, ROW_B, CUSTOM]): void {
  for (const name of AGENTS_API_NAMES) agentsApi[name].mockReset().mockImplementation(never);
  api.agentsRefreshHistory.mockReset().mockImplementation(never);
  api.agentsList.mockReset().mockResolvedValue(list(agents));
}

export function deferred<T>() {
  let resolve: (value: T) => void = () => {};
  let reject: (reason: unknown) => void = () => {};
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

export async function renderSettings(ready: string | null = ROW_A.name) {
  const AgentSettings = (await import("../../src/agents/AgentSettings")).default;
  const result = render(<AgentSettings />);
  await waitFor(() => expect(document.querySelector(".agent-settings")).not.toBeNull());
  await waitFor(() => innermost("Runs through its own backend, with connection profiles."));
  await waitFor(() => expect(api.agentsList).toHaveBeenCalled());
  if (ready !== null) await waitShown(ready);
  return result;
}

// The innermost elements whose text holds `text`, in document order.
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

// The smallest ancestor of `label` that holds exactly one button named `button`: the row.
export const rowOf = (label: string, button: string | RegExp): HTMLElement => {
  let el: HTMLElement | null = innermost(label);
  while (el && within(el).queryAllByRole("button", { name: button }).length === 0) {
    el = el.parentElement;
  }
  if (!el) throw new Error(`no row of ${label} with ${String(button)}`);
  expect(within(el).getAllByRole("button", { name: button })).toHaveLength(1);
  return el;
};

export const tableRow = (agent: { name: string }) => rowOf(agent.name, "Choose program…");
export const customRow = (agent: { name: string }) => rowOf(agent.name, "Edit");

export const follows = (a: Node, b: Node): boolean =>
  (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;

export const codeTexts = (scope: HTMLElement): string[] =>
  Array.from(scope.querySelectorAll("code")).map((c) => c.textContent ?? "");

// Text nodes outside form fields, so typed values never count as shown lines.
export const textNodes = (scope: HTMLElement): Text[] => {
  const walker = document.createTreeWalker(scope, NodeFilter.SHOW_TEXT);
  const out: Text[] = [];
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    const parent = n.parentElement;
    if (parent?.closest("textarea, input, select, option")) continue;
    if ((n.textContent ?? "").trim() !== "") out.push(n as Text);
  }
  return out;
};

export const waitShown = (text: string) => waitFor(() => innermost(text));
