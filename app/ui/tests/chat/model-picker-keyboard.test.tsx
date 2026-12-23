import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import * as api from "../../src/api";
import { ChatView } from "../../src/chat/ChatView";

vi.mock("../../src/api", () => ({
  agentPrompt: vi.fn(),
  agentInterrupt: vi.fn(),
  agentSetMode: vi.fn(),
  agentSetModel: vi.fn(),
  agentSetEffort: vi.fn(),
  agentRespond: vi.fn(),
  onAgentEvent: vi.fn(),
}));

type Listener = (p: { sessionKey: string; event: AgentEvent }) => void;
let listener: Listener | null = null;

const push = (event: unknown) =>
  act(() => {
    listener?.({ sessionKey: "k1", event: event as AgentEvent });
  });

beforeEach(() => {
  vi.mocked(api.agentSetModel).mockReset().mockResolvedValue(undefined);
  vi.mocked(api.onAgentEvent)
    .mockReset()
    .mockImplementation((cb: Listener) => {
      listener = cb;
      return () => {
        listener = null;
      };
    });
  render(<ChatView sessionKey="k1" title="Chat" cwd="/tmp/project" />);
  push({
    kind: "ready",
    agentSessionId: "s1",
    model: "beta-test",
    permissionMode: "default",
    cwd: "/tmp/project",
    mcpServers: [],
    slashCommands: [],
  });
  push({
    kind: "models",
    models: ["alpha", "beta", "gamma"].map((n) => ({
      value: `${n}-test`,
      displayName: `${n[0]?.toUpperCase()}${n.slice(1)} Test`,
      description: `Synthetic ${n}`,
      effortLevels: [],
    })),
    current: "beta-test",
    effort: null,
  });
});

afterEach(cleanup);

test("model_picker_keyboard_matches_the_mode_menu", () => {
  const pill = screen.getByRole("button", { name: "Model: Beta Test" });
  pill.focus();
  fireEvent.keyDown(pill, { key: "ArrowDown" });
  const menu = screen.getByRole("menu", { name: "Model" });
  expect(document.activeElement).toBe(screen.getByRole("menuitemradio", { name: "Beta Test" }));

  fireEvent.keyDown(menu, { key: "ArrowDown" });
  expect(document.activeElement).toBe(screen.getByRole("menuitemradio", { name: "Gamma Test" }));
  fireEvent.keyDown(menu, { key: "ArrowDown" });
  expect(document.activeElement).toBe(screen.getByRole("menuitemradio", { name: "Alpha Test" }));
  fireEvent.keyDown(menu, { key: "End" });
  expect(document.activeElement).toBe(screen.getByRole("menuitemradio", { name: "Gamma Test" }));

  fireEvent.keyDown(menu, { key: "Escape" });
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  expect(document.activeElement).toBe(pill);
  expect(api.agentSetModel).not.toHaveBeenCalled();
});

test("choosing_a_model_returns_focus_to_the_pill", () => {
  const pill = screen.getByRole("button", { name: "Model: Beta Test" });
  fireEvent.click(pill);
  fireEvent.click(screen.getByRole("menuitemradio", { name: "Alpha Test" }));
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  expect(document.activeElement).toBe(pill);
  expect(api.agentSetModel).toHaveBeenCalledWith("k1", "alpha-test");
});

test("an_unlisted_current_model_shows_its_id", () => {
  push({ kind: "models", models: [], current: null, effort: null });
  expect(screen.queryByRole("button", { name: /^Model:/ })).not.toBeInTheDocument();
  push({
    kind: "models",
    models: [{ value: "alpha-test", displayName: "Alpha Test", description: "", effortLevels: [] }],
    current: "custom-test-id",
    effort: null,
  });
  expect(screen.getByRole("button", { name: "Model: custom-test-id" })).toBeInTheDocument();
});
