import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, vi } from "vitest";
import { listeners, live, mocks } from "../workspace/helpers";

export type FakeAgentInfo = {
  id: string;
  name: string;
  command: string;
  found: string | null;
  chosen: string | null;
  hint: string | null;
  licence: string | null;
  custom: boolean;
  consented: boolean;
};

const rowAgent = (id: string, name: string, found: string | null, consented: boolean) => ({
  id,
  name,
  command: name,
  found,
  chosen: null,
  hint: "npm",
  licence: "Fake-1.0",
  custom: false,
  consented,
});

export const FOUND_ONE = rowAgent("fake-one", "fake-one --acp", "/fake/bin/fake-one", true);
export const MISSING = rowAgent("fake-two", "fake-two acp", null, false);
export const FOUND_UNCONSENTED = rowAgent(
  "fake-three",
  "fake-three --acp",
  "/fake/bin/fake-three",
  false,
);
export const CUSTOM: FakeAgentInfo = {
  id: "custom-1",
  name: "My fake agent",
  command: "/fake/bin/my-fake-agent --serve",
  found: "/fake/bin/my-fake-agent",
  chosen: null,
  hint: null,
  licence: null,
  custom: true,
  consented: true,
};

export const AGENTS: FakeAgentInfo[] = [FOUND_ONE, MISSING, FOUND_UNCONSENTED, CUSTOM];

export const AGENT_KEY = "peroun.agent";

export const agentList = (agents: FakeAgentInfo[] = AGENTS) => ({ agents, notice: null });

export const installAgentMocks = (agents: FakeAgentInfo[] = AGENTS) => {
  mocks.agentsList = vi.fn().mockResolvedValue(agentList(agents));
  mocks.agentsRefreshHistory = vi
    .fn()
    .mockResolvedValue({ supported: true, count: 7, truncated: false, dropped: 0 });
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  mocks.agentSetModel = vi.fn().mockResolvedValue(undefined);
  mocks.agentSetEffort = vi.fn().mockResolvedValue(undefined);
  mocks.agentSetAgentMode = vi.fn().mockResolvedValue(undefined);
};

export const acpLive = (
  key: string,
  cwd: string,
  agentId: string | null,
  agentSessionId: string | null = null,
) => ({ ...live(key, cwd, "ready"), agentSessionId, agentId });

export type FakeRow = {
  id: string;
  parentId: string | null;
  title: string;
  cwd: string;
  projectCwd: string;
  gitBranch: string | null;
  updatedMs: number;
  userMessages: number;
  childCount: number;
  agent: string;
  agentSessionId: string;
  listed: boolean;
};

export const defaultRow = (id: string, title: string, cwd: string, updatedMs: number): FakeRow => ({
  id,
  parentId: null,
  title,
  cwd,
  projectCwd: cwd,
  gitBranch: null,
  updatedMs,
  userMessages: 1,
  childCount: 0,
  agent: "claude-code",
  agentSessionId: id,
  listed: false,
});

export const listedRow = (
  agent: string,
  sessionId: string,
  title: string,
  cwd: string,
  updatedMs: number,
): FakeRow => ({
  ...defaultRow(`acp:${agent}:${sessionId}`, title, cwd, updatedMs),
  userMessages: 0,
  agent,
  agentSessionId: sessionId,
  listed: true,
});

let seq = 0;
export const push = (sessionKey: string, event: Record<string, unknown>) =>
  act(() => {
    seq += 1;
    listeners.agentEvent?.({ sessionKey, event: event as never, ...{ seq } });
  });

export const ready = (agentSessionId: string, cwd: string) => ({
  kind: "ready",
  agentSessionId,
  model: "fake-model",
  permissionMode: "default",
  cwd,
  mcpServers: [],
  slashCommands: [],
});

export const lastStart = () =>
  mocks.agentStart.mock.calls[mocks.agentStart.mock.calls.length - 1][0] as Record<string, unknown>;

export const badgeIn = (root: HTMLElement) => within(root).queryByTitle("Agent");

export const expectCodeBadge = (badge: HTMLElement | null, text: string) => {
  expect(badge).not.toBeNull();
  const code = badge?.tagName === "CODE" ? badge : badge?.querySelector("code");
  expect(code).not.toBeNull();
  expect(code?.textContent).toBe(text);
};

// Waits for an option that only the loaded agent list gives.
export const openNewSession = async (loaded: string = CUSTOM.name) => {
  fireEvent.click(await screen.findByRole("button", { name: "New session" }));
  const dialog = await screen.findByRole("dialog", { name: "New session" });
  await within(dialog).findByRole("option", { name: "/work/alpha" });
  await within(dialog).findByRole("option", { name: loaded });
  return dialog;
};

export const agentSelect = (dialog: HTMLElement) =>
  within(dialog).getByRole("combobox", { name: "Agent" }) as HTMLSelectElement;

// The field the design calls "Connection" carries the accessible name "Profile" today.
export const connectionSelect = (dialog: HTMLElement) =>
  within(dialog).getByRole("combobox", { name: /^(Connection|Profile)$/ }) as HTMLSelectElement;

export const modeSelect = (dialog: HTMLElement) =>
  within(dialog).getByRole("combobox", { name: "Permission mode" }) as HTMLSelectElement;

export const dialogText = (dialog: HTMLElement) => (dialog.textContent ?? "").replace(/\s+/g, " ");

export const startFrom = async (dialog: HTMLElement, calls: number) => {
  fireEvent.click(within(dialog).getByRole("button", { name: "Start" }));
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(calls));
};
