import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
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
  onAgentEvent: vi.fn(),
}));

type Listener = (p: { sessionKey: string; event: AgentEvent }) => void;
let listener: Listener | null = null;

function push(event: AgentEvent, sessionKey = "k1") {
  act(() => {
    listener?.({ sessionKey, event });
  });
}

const ready: AgentEvent = {
  kind: "ready",
  agentSessionId: "s",
  model: "m",
  permissionMode: "default",
  cwd: "/tmp/p",
  mcpServers: [],
  slashCommands: ["compact", "clear", "review"],
};

beforeEach(() => {
  listener = null;
  vi.mocked(api.agentPrompt).mockReset().mockResolvedValue(undefined);
  vi.mocked(api.agentInterrupt).mockReset().mockResolvedValue(undefined);
  vi.mocked(api.agentSetMode).mockReset().mockResolvedValue(undefined);
  vi.mocked(api.agentRespond).mockReset().mockResolvedValue(undefined);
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

function box() {
  return screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;
}

test("slash_combobox_keyboard", () => {
  render(<ChatView sessionKey="k1" title="t" />);
  push(ready);
  fireEvent.change(box(), { target: { value: "/c" } });
  expect(box()).toHaveAttribute("aria-expanded", "true");
  const list = screen.getByRole("listbox", { name: "Slash commands" });
  expect(box()).toHaveAttribute("aria-controls", list.id);
  const options = within(list).getAllByRole("option");
  expect(box()).toHaveAttribute("aria-activedescendant", options[0].id);

  fireEvent.keyDown(box(), { key: "ArrowDown" });
  expect(box()).toHaveAttribute("aria-activedescendant", options[1].id);
  expect(options[1]).toHaveAttribute("aria-selected", "true");

  fireEvent.keyDown(box(), { key: "Enter" });
  expect(api.agentPrompt).not.toHaveBeenCalled();
  expect(box().value).toBe("/clear ");
  expect(screen.queryByRole("listbox")).not.toBeInTheDocument();

  fireEvent.change(box(), { target: { value: "/r" } });
  fireEvent.keyDown(box(), { key: "Tab" });
  expect(box().value).toBe("/review ");

  fireEvent.change(box(), { target: { value: "/c" } });
  fireEvent.keyDown(box(), { key: "Escape" });
  expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
  fireEvent.keyDown(box(), { key: "Enter" });
  expect(api.agentPrompt).toHaveBeenCalledWith(
    "k1",
    "/c",
    expect.objectContaining({ uuid: expect.any(String), attachments: [] }),
  );
});

test("ime_keycode_229_does_not_send", () => {
  render(<ChatView sessionKey="k1" title="t" />);
  push(ready);
  fireEvent.change(box(), { target: { value: "hi" } });
  fireEvent.keyDown(box(), { key: "Enter", keyCode: 229 });
  expect(api.agentPrompt).not.toHaveBeenCalled();
});

test("prompt_failure_shows_notice_and_clears_running", async () => {
  vi.mocked(api.agentPrompt).mockRejectedValue(new Error("sidecar gone"));
  render(<ChatView sessionKey="k1" title="t" />);
  push(ready);
  fireEvent.change(box(), { target: { value: "go" } });
  await act(async () => {
    fireEvent.keyDown(box(), { key: "Enter" });
  });
  expect(await screen.findByText(/sidecar gone/)).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Interrupt" })).not.toBeInTheDocument();
});

test("set_mode_and_interrupt_failures_show_notice", async () => {
  vi.mocked(api.agentSetMode).mockRejectedValue(new Error("mode boom"));
  vi.mocked(api.agentInterrupt).mockRejectedValue(new Error("int boom"));
  render(<ChatView sessionKey="k1" title="t" />);
  push(ready);
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: /^Mode: / }));
    fireEvent.click(screen.getByRole("menuitemradio", { name: "Plan" }));
  });
  expect(await screen.findByText(/mode boom/)).toBeInTheDocument();
  fireEvent.change(box(), { target: { value: "go" } });
  fireEvent.keyDown(box(), { key: "Enter" });
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Interrupt" }));
  });
  expect(await screen.findByText(/int boom/)).toBeInTheDocument();
});

test("respond_failure_shows_notice", async () => {
  vi.mocked(api.agentRespond).mockRejectedValue(new Error("resp boom"));
  render(<ChatView sessionKey="k1" title="t" />);
  push(ready);
  push({
    kind: "permissionRequest",
    requestId: "r1",
    toolName: "Bash",
    input: { command: "ls" },
    canAllowAlways: false,
  });
  const allow = await screen.findByRole("button", { name: "Allow once" });
  await act(async () => {
    fireEvent.click(allow);
  });
  expect(await screen.findByText(/resp boom/)).toBeInTheDocument();
});

test("state_resets_when_session_key_changes", () => {
  const { rerender } = render(<ChatView sessionKey="k1" title="t" />);
  push(ready);
  push({ kind: "notice", text: "from first" });
  fireEvent.change(box(), { target: { value: "draft text" } });
  expect(screen.getByText("from first")).toBeInTheDocument();

  rerender(<ChatView sessionKey="k2" title="t" />);
  expect(screen.queryByText("from first")).not.toBeInTheDocument();
  expect(box().value).toBe("");
});

test("only_streaming_item_rerenders_on_delta", () => {
  render(<ChatView sessionKey="k1" title="t" />);
  push(ready);
  push({ kind: "assistantMessage", messageId: "m0", blocks: [{ type: "text", text: "stable" }] });
  const before = screen.getByText("stable");
  push({ kind: "textDelta", messageId: "m1", text: "a" });
  push({ kind: "textDelta", messageId: "m1", text: "b" });
  expect(screen.getByText("stable")).toBe(before);
  expect(screen.getByText("ab")).toBeInTheDocument();
});

function run(actions: Parameters<typeof reduce>[1][], from: ChatState = initialChatState()) {
  return actions.reduce<ChatState>((s, a) => reduce(s, a), from);
}

test("duplicate_assistant_message_replaces_without_duplicate_tools", () => {
  const msg: AgentEvent = {
    kind: "assistantMessage",
    messageId: "m1",
    blocks: [
      { type: "text", text: "x" },
      { type: "toolUse", id: "t1", name: "Read", input: {} },
    ],
  };
  const state = run([
    msg,
    { kind: "toolResult", toolUseId: "t1", text: "body", isError: false },
    msg,
  ]);
  expect(state.items.map((i) => i.kind)).toEqual(["assistant", "tool"]);
  expect(state.items[1]).toMatchObject({ result: { text: "body", isError: false } });
});

test("late_delta_after_final_is_ignored", () => {
  const state = run([
    { kind: "assistantMessage", messageId: "m1", blocks: [{ type: "text", text: "done" }] },
    { kind: "textDelta", messageId: "m1", text: " late" },
  ]);
  expect(state.items[0]).toMatchObject({ text: "done", streaming: false });
});

test("tool_result_before_tool_use_is_attached_later", () => {
  const state = run([
    { kind: "toolResult", toolUseId: "t1", text: "early", isError: false },
    {
      kind: "assistantMessage",
      messageId: "m1",
      blocks: [{ type: "toolUse", id: "t1", name: "Read", input: {} }],
    },
  ]);
  expect(state.items[1]).toMatchObject({ result: { text: "early", isError: false } });
});

test("prompt_failed_clears_running", () => {
  const state = run([{ kind: "userPrompt", text: "a" }, { kind: "promptFailed" }]);
  expect(state.running).toBe(false);
});
