import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { listeners, mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

type Event = Record<string, unknown>;

let seq = 0;
const push = (sessionKey: string, event: Event) =>
  act(() => {
    seq += 1;
    listeners.agentEvent?.({ sessionKey, event: event as never, ...{ seq } });
  });

const flush = () => act(async () => {});

const ALL = [
  "images",
  "agentModes",
  "options",
  "rewind",
  "fork",
  "mcp",
  "plugins",
  "tasks",
  "effort",
];

const ready = (over: Event = {}): Event => ({
  kind: "ready",
  agentSessionId: "fake-agent-session-1",
  model: "",
  permissionMode: "default",
  cwd: "/fake/work",
  mcpServers: [],
  slashCommands: [],
  ...over,
});

beforeEach(() => {
  resetApi();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
});
afterEach(cleanup);

test("another_agents_replay_offers_no_rewind_before_ready", async () => {
  render(<ChatView sessionKey="k-replay" title="Fake chat" cwd="/fake/work" agentId="fake-one" />);
  push("k-replay", { kind: "userPrompt", text: "fake replayed question", uuid: "uuid-fake-0002" });
  push("k-replay", { kind: "turnEnd", isError: false, durationMs: 1 });
  expect(await screen.findByText("fake replayed question")).toBeInTheDocument();
  await flush();
  expect(screen.queryByRole("button", { name: "Message actions" })).toBeNull();
});

test("the_default_agent_listing_features_keeps_its_mode_menu", async () => {
  render(<ChatView sessionKey="k-all-modes" title="Fake chat" cwd="/fake/work" />);
  push("k-all-modes", ready({ features: ALL }));
  expect(await screen.findByRole("button", { name: /^Mode: / })).toBeInTheDocument();
});

test("the_options_menu_follows_the_composer_when_closed", async () => {
  render(<ChatView sessionKey="k-opts-closed" title="Fake chat" cwd="/fake/work" />);
  push("k-opts-closed", ready({ features: ["options"], agent: { name: "fake", version: "0" } }));
  push("k-opts-closed", {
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
  const options = await screen.findByRole("button", { name: "Options" });
  expect(options).toBeEnabled();
  push("k-opts-closed", { kind: "closed", reason: "fake end" });
  await flush();
  expect(screen.getByRole("button", { name: "Options" })).toBeDisabled();
  fireEvent.click(screen.getByRole("button", { name: "Options" }));
  expect(screen.queryByRole("menu")).toBeNull();
});
