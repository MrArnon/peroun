import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { connectionSelect } from "../agents-choice/fixtures";
import { chooseAgent, newForm, rowOf, saveButton, settle } from "../p14-connections/fixtures";
import { account, flush, P, R } from "../p14-sign-in/harness";
import { mocks } from "../workspace/helpers";
import {
  chooseAgentIn,
  newSession,
  profileNames,
  push,
  renderApp,
  renderPanel,
  setProfileIn,
  setUp,
  start,
  starts,
  store,
} from "./world";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../p14-connections/fixtures")).apiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p14-sign-in/harness")).accountApiMock(),
);
vi.mock("../../src/agents/agentsApi", async () =>
  (await import("../p14-sign-in/harness")).agentsApiMock(),
);

await import("../../src/api");
await import("../../src/profiles/accountApi");

vi.setConfig({ testTimeout: 20_000 });

const ROWS = [R.codex, R.copilot, R.gemini, R.kimi];
const FRESH = "Fake codex from the form";
const AGENT_NAMES = [P.one.name, P.two.name, FRESH];

afterEach(async () => {
  await flush();
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

beforeEach(() => {
  localStorage.clear();
});

test("an_agent_connection_from_form_to_session", async () => {
  setUp({ profiles: [P.inherit, P.sub], rows: ROWS });
  await renderPanel();
  const form = await newForm();
  await chooseAgent(form, "codex-acp");
  fireEvent.change(within(form).getByLabelText(/^Name/), { target: { value: FRESH } });
  await act(async () => {
    fireEvent.click(saveButton(form) as HTMLElement);
  });
  await waitFor(() => expect(mocks.profileSave).toHaveBeenCalledTimes(1));
  const saved = store.find((p) => p.name === FRESH);
  expect(saved?.kind).toEqual({ type: "agentAccount", agent: "codex-acp" });

  const names = [P.inherit.name, P.sub.name, FRESH];
  await waitFor(() => {
    const row = (rowOf(FRESH, names).textContent ?? "").replace(/\s+/g, " ");
    expect(row.indexOf("codex-acp", row.indexOf(FRESH))).toBeGreaterThan(0);
  });
  expect(rowOf(P.sub.name, names).textContent).not.toContain("codex-acp");
  cleanup();

  await renderApp();
  const dialog = await newSession();
  await waitFor(() => expect(profileNames(dialog)).toContain(P.sub.name));
  expect(profileNames(dialog)).not.toContain(FRESH);
  await chooseAgentIn(dialog, "codex-acp");
  await waitFor(() => expect(profileNames(dialog)).toEqual([P.inherit.name, FRESH]));
  for (const other of ["copilot", "gemini", "kimi"]) {
    await chooseAgentIn(dialog, other);
    await waitFor(() => expect(profileNames(dialog)).toEqual([P.inherit.name]));
  }
  await chooseAgentIn(dialog, "codex-acp");
  await waitFor(() => expect(profileNames(dialog)).toContain(FRESH));
  await setProfileIn(dialog, saved?.id as string);
  await start(dialog, 1);
  expect(starts()[0]).toMatchObject({ agentId: "codex-acp", profileId: saved?.id });
});

const makeDefaults = () => screen.queryAllByRole("button", { name: /Make default/ });

test("the_default_agent_never_sees_an_agent_connection", async () => {
  // A stored default naming an agent connection reads as "Use my settings" everywhere.
  setUp({ profiles: [P.inherit, P.sub, P.one, P.two], rows: ROWS });
  account.profilesDefaultGet.mockResolvedValue(P.one.id);
  await renderPanel();
  await screen.findAllByRole("button", { name: P.one.name });
  await settle();
  const names = [P.inherit.name, P.sub.name, P.one.name, P.two.name];
  for (const name of [P.one.name, P.two.name]) {
    const row = rowOf(name, names);
    expect(within(row).queryAllByRole("button", { name: /Make default/ })).toEqual([]);
    expect(within(row).queryAllByText(/^Default$/)).toEqual([]);
  }
  expect(makeDefaults().length).toBeGreaterThan(0);
  cleanup();

  await renderApp();
  const dialog = await newSession();
  await waitFor(() => expect(profileNames(dialog)).toContain(P.sub.name));
  for (const name of AGENT_NAMES) expect(profileNames(dialog)).not.toContain(name);
  expect(connectionSelect(dialog)).toHaveDisplayValue(P.inherit.name);
  await chooseAgentIn(dialog, "codex-acp");
  await waitFor(() => expect(profileNames(dialog)).toContain(P.one.name));
  await chooseAgentIn(dialog, "");
  await waitFor(() => expect(profileNames(dialog)).toContain(P.sub.name));
  for (const name of AGENT_NAMES) expect(profileNames(dialog)).not.toContain(name);
  await start(dialog, 1);
  const first = starts()[0];
  expect(first.agentId).toBeUndefined();
  expect([undefined, "inherit"]).toContain(first.profileId);

  await push("key-fake-1", { kind: "authRequired", methods: [], account: "inherit" });
  const card = await screen.findByRole("region", { name: "Sign in to the agent" });
  await within(card).findByRole("button", { name: "Subscription account" });
  await flush();
  const text = card.textContent ?? "";
  for (const name of AGENT_NAMES) expect(text).not.toContain(name);
  expect(text).not.toContain("codex-acp");
  expect(
    within(card)
      .queryAllByRole("option")
      .map((o) => o.textContent),
  ).not.toEqual(expect.arrayContaining([P.one.name]));
});
