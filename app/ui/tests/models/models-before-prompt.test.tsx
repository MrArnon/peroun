import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import * as api from "../../src/api";
import { ChatView } from "../../src/chat/ChatView";

vi.mock("../../src/api", () => ({
  agentStart: vi.fn(),
  agentPrompt: vi.fn(),
  agentInterrupt: vi.fn(),
  agentSetMode: vi.fn(),
  agentSetModel: vi.fn(),
  agentSetEffort: vi.fn(),
  agentRespond: vi.fn(),
  agentClose: vi.fn(),
  agentList: vi.fn(),
  onAgentEvent: vi.fn(),
}));

type Listener = (p: { sessionKey: string; event: AgentEvent }) => void;

let listener: Listener | null = null;

const push = (event: unknown) =>
  act(() => {
    listener?.({ sessionKey: "k1", event: event as AgentEvent });
  });

beforeEach(() => {
  listener = null;
  vi.mocked(api.agentSetModel).mockReset().mockResolvedValue(undefined);
  vi.mocked(api.onAgentEvent)
    .mockReset()
    .mockImplementation((cb: Listener) => {
      listener = cb;
      return () => {
        listener = null;
      };
    });
});

afterEach(cleanup);

test("model_can_be_chosen_before_the_first_prompt", () => {
  render(<ChatView sessionKey="k1" title="My chat" cwd="/tmp/project" />);
  push({
    kind: "models",
    models: [
      { value: "big", displayName: "Big", description: "", effortLevels: [] },
      { value: "small", displayName: "Small", description: "", effortLevels: [] },
    ],
    current: null,
    effort: null,
  });

  expect(screen.getByRole("button", { name: "Mode: Default" })).toBeEnabled();
  const picker = screen.getByRole("button", { name: "Model: not reported" });
  expect(picker).toBeEnabled();
  fireEvent.click(picker);
  fireEvent.click(screen.getByRole("menuitemradio", { name: "Small" }));
  expect(api.agentSetModel).toHaveBeenCalledWith("k1", "small");
});
