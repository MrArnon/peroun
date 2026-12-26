import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { listeners, mocks, resetApi } from "../workspace/helpers";

const loads = vi.hoisted(() => ({ plan: 0, signIn: 0, options: 0 }));

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/agents/AgentPlan", () => {
  loads.plan += 1;
  return { default: () => <p>Fake plan view</p> };
});
vi.mock("../../src/agents/SignInCard", () => {
  loads.signIn += 1;
  return { default: () => <p>Fake sign-in view</p> };
});
vi.mock("../../src/agents/AgentOptions", () => {
  loads.options += 1;
  return { default: () => <p>Fake options view</p> };
});

await import("../../src/api");

type Event = Record<string, unknown>;

let seq = 0;
const push = (sessionKey: string, event: Event) =>
  act(() => {
    seq += 1;
    listeners.agentEvent?.({ sessionKey, event: event as never, ...{ seq } });
  });

const settle = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 20)));

const KEY = "k-lazy";

const ready: Event = {
  kind: "ready",
  agentSessionId: "fake-agent-session-1",
  model: "",
  permissionMode: "",
  cwd: "/fake/work",
  mcpServers: [],
  slashCommands: [],
  agent: { name: "fake-agent", version: "0.0.1-fake" },
  features: ["images", "options"],
};

beforeEach(() => {
  resetApi();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
});

afterEach(cleanup);

test("agent_plan_sign_in_and_options_are_lazy", async () => {
  render(<ChatView sessionKey={KEY} title="Fake chat" cwd="/fake/work" />);
  push(KEY, ready);
  push(KEY, { kind: "notice", text: "fake notice" });
  await settle();
  expect(loads).toEqual({ plan: 0, signIn: 0, options: 0 });

  push(KEY, {
    kind: "plan",
    entries: [{ content: "Fake step", priority: "low", status: "pending" }],
  });
  expect(await screen.findByText("Fake plan view")).toBeInTheDocument();
  expect(loads).toEqual({ plan: 1, signIn: 0, options: 0 });

  push(KEY, {
    kind: "authRequired",
    methods: [{ id: "fake-key", name: "Fake key", description: null, terminal: false }],
  });
  expect(await screen.findByText("Fake sign-in view")).toBeInTheDocument();
  expect(loads).toEqual({ plan: 1, signIn: 1, options: 0 });

  push(KEY, ready);
  push(KEY, {
    kind: "configOptions",
    options: [
      {
        type: "boolean",
        id: "fake-flag",
        name: "Fake flag",
        description: null,
        category: null,
        current: false,
      },
    ],
  });
  expect(await screen.findByText("Fake options view")).toBeInTheDocument();
  expect(loads).toEqual({ plan: 1, signIn: 1, options: 1 });
});
