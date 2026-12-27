import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import * as api from "../../src/api";
import { ChatView } from "../../src/chat/ChatView";
import { type ChatState, initialChatState, reduce } from "../../src/chat/reducer";

vi.mock("../../src/api", () => ({
  agentStart: vi.fn(),
  agentPrompt: vi.fn(),
  agentInterrupt: vi.fn(),
  agentSetMode: vi.fn(),
  agentRespond: vi.fn(),
  agentClose: vi.fn(),
  agentList: vi.fn(),
  agentHistory: vi.fn(),
  onAgentEvent: vi.fn(),
}));

type Listener = (p: { sessionKey: string; event: AgentEvent }) => void;
type HookEvent = Extract<AgentEvent, { kind: "hook" }>;

let listener: Listener | null = null;

function push(event: AgentEvent) {
  act(() => {
    listener?.({ sessionKey: "s-1", event });
  });
}

const hook = (over: Partial<HookEvent> = {}): HookEvent => ({
  kind: "hook",
  event: "SessionStart",
  name: "SessionStart:startup",
  outcome: "success",
  ...over,
});

const run = (events: AgentEvent[]): ChatState =>
  events.reduce<ChatState>((state, e) => reduce(state, e), initialChatState());

beforeEach(() => {
  listener = null;
  vi.mocked(api.agentHistory).mockReset().mockResolvedValue([]);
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

function mount() {
  render(<ChatView sessionKey="s-1" title="t" />);
}

test("consecutive_hooks_merge_into_one_item", () => {
  const state = run([
    hook({ name: "SessionStart:a", context: "Use the probe skill." }),
    hook({ name: "SessionStart:b", output: "second" }),
  ]);
  const items = state.items.filter((item) => item.kind === "hooks");
  expect(items).toHaveLength(1);
  const [item] = items;
  expect(item && "entries" in item ? item.entries : []).toHaveLength(2);
  expect(state.items.filter((item) => item.kind !== "hooks")).toHaveLength(state.items.length - 1);

  const apart = run([
    hook(),
    { kind: "textDelta", messageId: "m1", text: "Hi" },
    hook({ event: "Stop", name: "Stop:x" }),
  ]);
  expect(apart.items.filter((item) => item.kind === "hooks")).toHaveLength(2);
});

test("success_hooks_collapsed_with_summary", async () => {
  mount();
  push(hook({ context: "Use the probe skill." }));
  const one = await screen.findByRole("button", { name: "1 hook ran: SessionStart" });
  expect(one).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByText(/Use the probe skill\./)).not.toBeInTheDocument();

  cleanup();
  mount();
  push(hook({ name: "SessionStart:a" }));
  push(hook({ name: "SessionStart:b" }));
  const two = screen.getByRole("button", { name: "2 hooks ran: SessionStart" });
  expect(two).toHaveAttribute("aria-expanded", "false");
});

test("expand_shows_context_as_plain_text", async () => {
  mount();
  push(hook({ context: "Use the probe skill. **bold** [link](https://example.test)" }));
  const button = await screen.findByRole("button", { name: "1 hook ran: SessionStart" });
  fireEvent.click(button);
  expect(button).toHaveAttribute("aria-expanded", "true");
  expect(screen.getByText(/Context for the agent/)).toBeInTheDocument();
  expect(
    screen.getByText(/Use the probe skill\. \*\*bold\*\* \[link\]\(https:\/\/example\.test\)/),
  ).toBeInTheDocument();
  expect(document.querySelector("a")).toBeNull();
  expect(document.querySelector("strong")).toBeNull();
});

test("system_message_visible", async () => {
  mount();
  push(hook({ message: "Probe ready." }));
  expect(await screen.findByText(/Probe ready\./)).toBeVisible();
});

test("failed_hook_shows_warning", async () => {
  mount();
  push(hook({ outcome: "error", output: "boom: probe failed", exitCode: 2 }));
  expect(await screen.findByText(/SessionStart:startup \(SessionStart\) failed/)).toBeVisible();
});

test("no_raw_json_rendered", () => {
  mount();
  push(
    hook({
      context: "Use the probe skill.",
      message: "Probe ready.",
    }),
  );
  push(hook({ name: "SessionStart:b", outcome: "error", output: "boom" }));
  for (const button of screen.queryAllByRole("button")) {
    if (button.getAttribute("aria-expanded") === "false") fireEvent.click(button);
  }
  const text = document.body.textContent ?? "";
  expect(text).not.toContain("hookSpecificOutput");
  expect(text).not.toContain('"hookEventName"');
});
