import { act, cleanup, fireEvent, render, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  agentSelect,
  CUSTOM,
  connectionSelect,
  dialogText,
  type FakeAgentInfo,
  installAgentMocks,
  lastStart,
  openNewSession,
  startFrom,
} from "../agents-choice/fixtures";
import { resetAccount } from "../p10-account/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import {
  CODEX_ONE,
  CODEX_TWO,
  GATEWAY,
  INHERIT,
  KIMI_ONE,
  resetRows,
  SUBSCRIPTION,
} from "./fixtures";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("./fixtures")).apiMock());
vi.mock("../../src/profiles/accountApi", async () => (await import("./fixtures")).accountMock());

await import("../../src/api");
await import("../../src/profiles/accountApi");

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

const AGENTS = ["codex-acp", "gemini", "copilot", "kimi"].map(rowAgent).concat(CUSTOM);

const WITH_CONNECTIONS = "Use my settings, or a connection of this agent's own.";
const NO_CONNECTION = "Add a connection for this agent under Settings, Connections.";
const OWN = "This agent uses its own sign-in and settings.";
const LINES = [WITH_CONNECTIONS, NO_CONNECTION, OWN];
const TODAYS_LINE = "Only the default agent uses connection profiles";
const AGENT_NAMES = [CODEX_ONE.name, CODEX_TWO.name, KIMI_ONE.name];

beforeEach(() => {
  resetApi();
  resetAccount();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  installAgentMocks(AGENTS);
  mocks.knownRepos.mockResolvedValue(["/work/alpha"]);
  resetRows();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const open = async () => {
  const App = ((await import("../../src/App")) as { default: ComponentType }).default;
  render(<App />);
  return openNewSession(CUSTOM.name);
};

const choose = async (dialog: HTMLElement, id: string) => {
  await act(async () => {
    fireEvent.change(agentSelect(dialog), { target: { value: id } });
  });
  await waitFor(() => expect(agentSelect(dialog)).toHaveValue(id));
};

const profileNames = (dialog: HTMLElement) =>
  within(connectionSelect(dialog))
    .queryAllByRole("option")
    .map((o) => (o.textContent ?? "").trim());

const setProfile = async (dialog: HTMLElement, id: string) => {
  await act(async () => {
    fireEvent.change(connectionSelect(dialog), { target: { value: id } });
  });
  await waitFor(() => expect(connectionSelect(dialog)).toHaveValue(id));
};

const lineIs = async (dialog: HTMLElement, line: string | null) => {
  if (line) await waitFor(() => expect(dialogText(dialog)).toContain(line));
  else await waitFor(() => expect(dialogText(dialog)).toContain("Use my settings"));
  for (const other of LINES) if (other !== line) expect(dialogText(dialog)).not.toContain(other);
  expect(dialogText(dialog)).not.toContain(TODAYS_LINE);
};

test("an_agent_lists_its_connections", async () => {
  const dialog = await open();
  await choose(dialog, "codex-acp");
  await waitFor(() =>
    expect(profileNames(dialog)).toEqual([INHERIT.name, CODEX_ONE.name, CODEX_TWO.name]),
  );
  expect(connectionSelect(dialog)).toBeEnabled();
  expect(connectionSelect(dialog)).toHaveDisplayValue(INHERIT.name);
  await lineIs(dialog, WITH_CONNECTIONS);
});

test("the_default_agent_lists_no_agent_connection", async () => {
  const dialog = await open();
  await waitFor(() => expect(profileNames(dialog)).toContain(SUBSCRIPTION.name));
  expect(profileNames(dialog)).toEqual(
    expect.arrayContaining([INHERIT.name, GATEWAY.name, SUBSCRIPTION.name]),
  );
  for (const name of AGENT_NAMES) expect(profileNames(dialog)).not.toContain(name);

  await choose(dialog, "codex-acp");
  await waitFor(() => expect(profileNames(dialog)).toContain(CODEX_ONE.name));
  await choose(dialog, "");
  await waitFor(() => expect(profileNames(dialog)).toContain(GATEWAY.name));
  for (const name of AGENT_NAMES) expect(profileNames(dialog)).not.toContain(name);
  expect(connectionSelect(dialog)).toBeEnabled();
});

test("the_choice_is_sent_as_profile_id", async () => {
  const dialog = await open();
  await choose(dialog, "codex-acp");
  await waitFor(() => expect(profileNames(dialog)).toContain(CODEX_TWO.name));
  await setProfile(dialog, CODEX_TWO.id);
  await startFrom(dialog, 1);
  expect(lastStart()).toMatchObject({ agentId: "codex-acp", profileId: CODEX_TWO.id });
});

test("an_own_agent_uses_my_settings_only", async () => {
  const dialog = await open();
  await choose(dialog, "copilot");
  await lineIs(dialog, OWN);
  expect(profileNames(dialog)).toEqual([INHERIT.name]);
  expect(connectionSelect(dialog)).toHaveDisplayValue(INHERIT.name);
  await startFrom(dialog, 1);
  const start = lastStart();
  expect(start.agentId).toBe("copilot");
  expect([undefined, null, "inherit"]).toContain(start.profileId);
});

test("each_agent_s_line_is_the_spec_s", async () => {
  let dialog = await open();
  await lineIs(dialog, null);
  await choose(dialog, "codex-acp");
  await lineIs(dialog, WITH_CONNECTIONS);
  for (const [id, line] of [
    ["copilot", OWN],
    ["gemini", OWN],
    ["kimi", OWN],
    [CUSTOM.id, OWN],
    ["", null],
  ] as const) {
    await choose(dialog, id);
    await lineIs(dialog, line);
  }
  await choose(dialog, "kimi");
  await waitFor(() => expect(profileNames(dialog)).toEqual([INHERIT.name]));
  await choose(dialog, CUSTOM.id);
  await waitFor(() => expect(profileNames(dialog)).toEqual([INHERIT.name]));
  cleanup();

  mocks.profilesList.mockResolvedValue([INHERIT, GATEWAY, SUBSCRIPTION, KIMI_ONE]);
  dialog = await open();
  await choose(dialog, "codex-acp");
  await lineIs(dialog, NO_CONNECTION);
  expect(profileNames(dialog)).toEqual([INHERIT.name]);
});

test("changing_the_agent_resets_the_profile", async () => {
  const dialog = await open();
  await waitFor(() => expect(profileNames(dialog)).toContain(GATEWAY.name));
  await setProfile(dialog, GATEWAY.id);
  await choose(dialog, "codex-acp");
  await waitFor(() => expect(connectionSelect(dialog)).toHaveDisplayValue(INHERIT.name));
  await waitFor(() => expect(profileNames(dialog)).toContain(CODEX_ONE.name));
  await setProfile(dialog, CODEX_ONE.id);
  await choose(dialog, "gemini");
  await waitFor(() => expect(connectionSelect(dialog)).toHaveDisplayValue(INHERIT.name));
  await choose(dialog, "codex-acp");
  await waitFor(() => expect(profileNames(dialog)).toContain(CODEX_ONE.name));
  expect(connectionSelect(dialog)).toHaveDisplayValue(INHERIT.name);
  await setProfile(dialog, CODEX_ONE.id);
  await choose(dialog, "");
  await waitFor(() => expect(connectionSelect(dialog)).toHaveDisplayValue(INHERIT.name));
  await startFrom(dialog, 1);
  expect([undefined, null, "inherit"]).toContain(lastStart().profileId);
});
