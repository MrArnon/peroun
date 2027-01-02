import "@testing-library/jest-dom/vitest";
import { cleanup, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { connectionSelect } from "../agents-choice/fixtures";
import { flush, P, R } from "../p14-sign-in/harness";
import { mocks } from "../workspace/helpers";
import {
  chooseAgentIn,
  liveRows,
  newSession,
  push,
  ready,
  renderApp,
  setProfileIn,
  setUp,
  start,
  starts,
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

vi.setConfig({ testTimeout: 30_000 });

afterEach(async () => {
  await flush();
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

// The default agent on a subscription, codex-acp on a folder, copilot and gemini on their own.
const PLAN = [
  { agent: "", profile: P.sub.id },
  { agent: "codex-acp", profile: P.one.id },
  { agent: "copilot", profile: "inherit" },
  { agent: "gemini", profile: "inherit" },
] as const;

const AGENT_KEYS = ["env", "unset", "unsetPrefixes", "connection", "configDir"];

test("four_agents_side_by_side", async () => {
  localStorage.clear();
  setUp({
    profiles: [P.inherit, P.gateway, P.sub, P.one, P.two],
    rows: [R.codex, R.copilot, R.gemini, R.kimi],
  });
  await renderApp();

  for (const [n, step] of PLAN.entries()) {
    const dialog = await newSession();
    await chooseAgentIn(dialog, step.agent);
    await waitFor(() =>
      expect(within(connectionSelect(dialog)).queryAllByRole("option").length).toBeGreaterThan(
        step.profile === "inherit" ? 0 : 1,
      ),
    );
    if (step.profile !== "inherit") await setProfileIn(dialog, step.profile);
    else expect(connectionSelect(dialog)).toHaveValue("inherit");
    await start(dialog, n + 1);
    await push(`key-fake-${n + 1}`, ready(`sid-fake-${n + 1}`));
    await waitFor(() => expect(liveRows()).toHaveLength(n + 1));
    // The sessions started before this one are still running.
    for (const row of liveRows()) expect(row).not.toHaveAccessibleName(/Closed$/);
  }

  const sent = starts();
  expect(sent).toHaveLength(4);
  expect(sent[0].agentId).toBeUndefined();
  expect(sent[0].profileId).toBe(P.sub.id);
  expect(sent[1]).toMatchObject({ agentId: "codex-acp", profileId: P.one.id });
  for (const [i, agent] of [
    [2, "copilot"],
    [3, "gemini"],
  ] as const) {
    expect(sent[i].agentId).toBe(agent);
    expect(sent[i].profileId).toBeUndefined();
  }
  // A start names its connection only by id; the core builds each session's environment.
  for (const req of sent) for (const k of AGENT_KEYS) expect(req).not.toHaveProperty(k);

  const rows = liveRows();
  expect(rows).toHaveLength(4);
  const badges = rows.map((r) => within(r).queryByTitle("Agent")?.textContent ?? null);
  expect(badges.filter(Boolean).sort()).toEqual(["codex-acp", "copilot", "gemini"]);
  expect(mocks.agentClose).not.toHaveBeenCalled();
  expect(screen.getAllByRole("button", { name: /Ready$/ }).length).toBeGreaterThanOrEqual(4);
});
