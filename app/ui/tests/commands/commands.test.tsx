import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import * as api from "../../src/api";
import { ChatView } from "../../src/chat/ChatView";

vi.mock("../../src/api", () => ({
  agentStart: vi.fn(),
  agentPrompt: vi.fn(),
  agentInterrupt: vi.fn(),
  agentSetMode: vi.fn(),
  agentRespond: vi.fn(),
  agentClose: vi.fn(),
  agentList: vi.fn(),
  onAgentEvent: vi.fn(),
}));

type Listener = (p: { sessionKey: string; event: AgentEvent }) => void;

let listener: Listener | null = null;

const push = (event: AgentEvent) => {
  act(() => {
    listener?.({ sessionKey: "k1", event });
  });
};

const commands = (
  list: { name: string; description: string; argumentHint: string }[],
): AgentEvent => ({ kind: "commands", commands: list }) as AgentEvent;

const mount = () => {
  render(<ChatView sessionKey="k1" title="My chat" profileName="Work" cwd="/tmp/project" />);
};

const type = (value: string) => {
  fireEvent.change(screen.getByRole("textbox", { name: "Message" }), { target: { value } });
};

beforeEach(() => {
  listener = null;
  vi.mocked(api.agentPrompt).mockReset().mockResolvedValue(undefined);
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

test("suggestions_before_first_prompt", () => {
  mount();
  push(
    commands([
      { name: "compact", description: "Summarize the conversation", argumentHint: "[focus]" },
      { name: "review", description: "Review a change", argumentHint: "" },
    ]),
  );
  expect(api.agentPrompt).not.toHaveBeenCalled();

  type("/");
  const list = screen.getByRole("listbox", { name: "Slash commands" });
  expect(within(list).getByRole("option", { name: /compact/ })).toBeInTheDocument();
  expect(within(list).getByRole("option", { name: /review/ })).toBeInTheDocument();
});

test("suggestions_show_description_and_hint", () => {
  mount();
  push(
    commands([
      { name: "compact", description: "Summarize the conversation", argumentHint: "[focus]" },
      { name: "review", description: "Review a change", argumentHint: "" },
    ]),
  );
  type("/");
  const list = screen.getByRole("listbox", { name: "Slash commands" });
  const compact = within(list).getByRole("option", { name: /compact/ });
  expect(compact).toHaveAccessibleName(/Summarize the conversation/);
  expect(compact).toHaveAccessibleName(/\[focus\]/);
  const review = within(list).getByRole("option", { name: /review/ });
  expect(review).toHaveAccessibleName(/Review a change/);
});

test("pushed_list_replaces", () => {
  mount();
  push(
    commands([{ name: "compact", description: "Summarize the conversation", argumentHint: "" }]),
  );
  type("/");
  expect(screen.getByRole("option", { name: /compact/ })).toBeInTheDocument();

  push(
    commands([
      { name: "deploy-check", description: "Check a deployment", argumentHint: "<env>" },
    ]),
  );
  type("/d");
  const list = screen.getByRole("listbox", { name: "Slash commands" });
  expect(within(list).getByRole("option", { name: /deploy-check/ })).toBeInTheDocument();
  type("/");
  const all = screen.getByRole("listbox", { name: "Slash commands" });
  expect(within(all).queryByRole("option", { name: /compact/ })).not.toBeInTheDocument();
  expect(within(all).getAllByRole("option")).toHaveLength(1);
});
