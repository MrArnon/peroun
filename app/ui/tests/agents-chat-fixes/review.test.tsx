import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ConfigOption } from "../../src/agent-types";
import AgentOptions from "../../src/agents/AgentOptions";
import SignInCard from "../../src/agents/SignInCard";
import { ChatView } from "../../src/chat/ChatView";
import { type ChatItem, initialChatState, reduce } from "../../src/chat/reducer";
import { listeners, mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

beforeEach(() => {
  resetApi();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
});

afterEach(cleanup);

const method = { id: "fake-key", name: "Fake key", description: null, terminal: false };

test("a_repeated_sign_in_request_gets_a_new_number", () => {
  const steps = [
    { kind: "userPrompt", text: "fake question", uuid: "uuid-fake-0001" },
    { kind: "plan", entries: [{ content: "Fake step", priority: "low", status: "pending" }] },
    { kind: "authRequired", methods: [method] },
    { kind: "plan", entries: [] },
    { kind: "authRequired", methods: [method] },
  ];
  const seen: number[] = [];
  steps.reduce((state, step) => {
    const next = reduce(state, step as never);
    const item = next.items.find(
      (i): i is Extract<ChatItem, { kind: "signIn" }> => i.kind === "signIn",
    );
    if (step.kind === "authRequired" && item) seen.push(item.n);
    return next;
  }, initialChatState());
  expect(seen).toHaveLength(2);
  expect(seen[1]).not.toBe(seen[0]);
});

test("signing_in_keeps_focus_on_the_card", () => {
  render(
    <SignInCard methods={[method]} onSignIn={() => new Promise(() => {})} onRetry={vi.fn()} />,
  );
  const button = screen.getByRole("button", { name: /^Sign in\b/ });
  button.focus();
  fireEvent.click(button);
  expect(document.activeElement).toBe(screen.getByRole("status"));
  expect(screen.getByRole("status")).toHaveTextContent("Signing in…");
});

test("the_options_pill_opens_with_the_arrow_keys", () => {
  const options: ConfigOption[] = [
    {
      type: "boolean",
      id: "fake-flag",
      name: "Fake flag",
      description: null,
      category: null,
      current: false,
    },
  ];
  render(<AgentOptions options={options} onChange={vi.fn()} />);
  fireEvent.keyDown(screen.getByRole("button", { name: "Options" }), { key: "ArrowDown" });
  expect(screen.getByRole("menu", { name: "Options" })).toBeInTheDocument();
  expect(document.activeElement).toBe(screen.getByRole("menuitemcheckbox", { name: "Fake flag" }));
});

test("model_descriptions_show_hidden_characters", async () => {
  const key = "k-detail";
  let seq = 0;
  const push = (event: Record<string, unknown>) =>
    act(() => {
      seq += 1;
      listeners.agentEvent?.({ sessionKey: key, event: event as never, ...{ seq } });
    });
  render(<ChatView sessionKey={key} title="Fake chat" cwd="/fake/work" />);
  push({
    kind: "ready",
    agentSessionId: "fake-agent-session-1",
    model: "",
    permissionMode: "",
    cwd: "/fake/work",
    mcpServers: [],
    slashCommands: [],
    agent: { name: "fake-agent", version: "0.0.1-fake" },
    features: [],
  });
  push({
    kind: "models",
    models: [
      {
        value: "fake-model-a",
        displayName: "Fake model A",
        description: "Fake a\u202Eb",
        effortLevels: [],
      },
    ],
    current: "fake-model-a",
    effort: null,
  });
  fireEvent.click(await screen.findByRole("button", { name: "Model: Fake model A" }));
  const menu = screen.getByRole("menu", { name: "Model" });
  expect(menu.textContent).toContain("<U+202E>");
  expect(menu.textContent).not.toContain("\u202E");
});
