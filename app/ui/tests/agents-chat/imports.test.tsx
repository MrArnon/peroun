import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { listeners, mocks, resetApi } from "../workspace/helpers";

const loads = vi.hoisted(() => ({ agentsApi: 0 }));

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/agents/agentsApi", () => {
  loads.agentsApi += 1;
  return {
    agentsPickProgram: vi.fn(),
    agentsClearProgram: vi.fn(),
    agentsAddCustom: vi.fn(),
    agentsUpdateCustom: vi.fn(),
    agentsRemoveCustom: vi.fn(),
    agentsForget: vi.fn(),
    agentsDescribe: vi.fn(),
  };
});

await import("../../src/api");

type Event = Record<string, unknown>;

let seq = 0;
const push = (sessionKey: string, event: Event) =>
  act(() => {
    seq += 1;
    listeners.agentEvent?.({ sessionKey, event: event as never, ...{ seq } });
  });

const KEY = "k-imports";

const authRequired: Event = {
  kind: "authRequired",
  methods: [
    { id: "fake-browser", name: "Fake browser sign-in", description: null, terminal: false },
  ],
};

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

const configOptions: Event = {
  kind: "configOptions",
  options: [
    {
      type: "select",
      id: "fake-speed",
      name: "Fake speed",
      description: null,
      category: null,
      current: "slow",
      values: [
        { value: "slow", name: "Slow fake", description: null },
        { value: "quick", name: "Quick fake", description: null },
      ],
    },
  ],
};

beforeEach(() => {
  resetApi();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  mocks.agentAuthenticate = vi.fn().mockResolvedValue(undefined);
  mocks.agentSetConfig = vi.fn().mockResolvedValue(undefined);
});

afterEach(cleanup);

test("chat_imports_no_lazy_wrappers", async () => {
  render(<ChatView sessionKey={KEY} title="Fake chat" cwd="/fake/work" />);
  push(KEY, authRequired);
  await screen.findByRole("heading", { name: "Sign in to the agent" });
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: /^Sign in\b/ }));
  });
  expect(mocks.agentAuthenticate).toHaveBeenLastCalledWith(KEY, "fake-browser");

  push(KEY, authRequired);
  const retry = await screen.findByRole("button", { name: "Try again" });
  await act(async () => {
    fireEvent.click(retry);
  });
  expect(mocks.agentAuthenticate).toHaveBeenLastCalledWith(KEY, "");

  push(KEY, ready);
  push(KEY, configOptions);
  fireEvent.click(await screen.findByRole("button", { name: "Options" }));
  const menu = screen.getByRole("menu");
  fireEvent.click(within(menu).getByRole("menuitemradio", { name: /Quick fake/ }));
  expect(mocks.agentSetConfig).toHaveBeenCalledWith(KEY, "fake-speed", "quick");

  await act(() => new Promise<void>((resolve) => setTimeout(resolve, 20)));
  expect(loads.agentsApi).toBe(0);
});
