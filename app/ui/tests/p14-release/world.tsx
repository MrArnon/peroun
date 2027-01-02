import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { expect, vi } from "vitest";
import {
  agentSelect,
  CUSTOM,
  connectionSelect,
  type FakeAgentInfo,
  installAgentMocks,
  openNewSession,
} from "../agents-choice/fixtures";
import { CHOICES } from "../p10-account/helpers";
import { p13Api } from "../p13-quit/helpers";
import { account, opener, resetAll, type World } from "../p14-sign-in/harness";
import { installMatchMedia, tauri } from "../theme/harness";
import { listeners, mocks } from "../workspace/helpers";

type Stored = { id: string; name: string; kind: Record<string, unknown> };

const rowAgent = (id: string): FakeAgentInfo => ({
  id,
  name: id,
  command: id,
  found: `/fake/bin/${id}`,
  chosen: null,
  hint: "npm",
  licence: "Fake-1.0",
  custom: false,
  consented: true,
});

export const AGENTS = ["codex-acp", "gemini", "copilot", "kimi"].map(rowAgent).concat(CUSTOM);

// One profile store the form writes and every later list reads.
export const store: Stored[] = [];

export const setUp = (world: World) => {
  resetAll(world);
  p13Api();
  installAgentMocks(AGENTS);
  mocks.knownRepos.mockResolvedValue(["/work/alpha"]);
  account.accountSignInChoices = vi.fn().mockResolvedValue(CHOICES);
  store.splice(0, store.length, ...((world.profiles ?? []) as Stored[]));
  mocks.profilesList = vi.fn(async () =>
    store.map((p) => ({ models: null, hasSecret: false, ...p })),
  );
  mocks.profileSave = vi.fn(async (p: Stored) => {
    const at = store.findIndex((s) => s.id === p.id);
    if (at >= 0) store[at] = p;
    else store.push(p);
  });
  let n = 0;
  mocks.agentStart = vi.fn(async () => {
    n += 1;
    return `key-fake-${n}`;
  });
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  Element.prototype.scrollIntoView = vi.fn();
};

export const renderPanel = async () => {
  const { ProfilesPanel } = await import("../../src/profiles/ProfilesPanel");
  const { TerminalOpener } = await import("../../src/workspace/terminalOpener");
  return render(
    <TerminalOpener.Provider value={opener}>
      <ProfilesPanel />
    </TerminalOpener.Provider>,
  );
};

export const renderApp = async () => {
  const App = ((await import("../../src/App")) as { default: ComponentType }).default;
  return render(<App />);
};

export const newSession = () => openNewSession(CUSTOM.name);

export const chooseAgentIn = async (dialog: HTMLElement, id: string) => {
  await act(async () => {
    fireEvent.change(agentSelect(dialog), { target: { value: id } });
  });
  await waitFor(() => expect(agentSelect(dialog)).toHaveValue(id));
};

export const profileNames = (dialog: HTMLElement) =>
  within(connectionSelect(dialog))
    .queryAllByRole("option")
    .map((o) => (o.textContent ?? "").trim());

export const setProfileIn = async (dialog: HTMLElement, id: string) => {
  await act(async () => {
    fireEvent.change(connectionSelect(dialog), { target: { value: id } });
  });
  await waitFor(() => expect(connectionSelect(dialog)).toHaveValue(id));
};

export const start = async (dialog: HTMLElement, calls: number) => {
  await act(async () => {
    fireEvent.click(within(dialog).getByRole("button", { name: "Start" }));
  });
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(calls));
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "New session" })).toBeNull());
};

export const starts = () => mocks.agentStart.mock.calls.map((c) => c[0] as Record<string, unknown>);

let seq = 0;
export const push = (sessionKey: string, event: Record<string, unknown>) =>
  act(() => {
    seq += 1;
    listeners.agentEvent?.({ sessionKey, event: event as never, ...{ seq } });
  });

export const ready = (agentSessionId: string, cwd = "/work/alpha") => ({
  kind: "ready",
  agentSessionId,
  model: "fake-model",
  permissionMode: "default",
  cwd,
  mcpServers: [],
  slashCommands: [],
});

export const liveRows = () =>
  within(screen.getByRole("region", { name: "Live sessions" }))
    .queryAllByRole("button")
    .filter((b) => b.classList.contains("live-row"));
