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

function push(event: AgentEvent, sessionKey = "k1") {
  act(() => {
    listener?.({ sessionKey, event });
  });
}

function readyEvent(overrides: Partial<Extract<AgentEvent, { kind: "ready" }>> = {}): AgentEvent {
  return {
    kind: "ready",
    agentSessionId: "s1",
    model: "m",
    permissionMode: "default",
    cwd: "/tmp/project",
    mcpServers: [],
    slashCommands: ["compact", "clear", "review"],
    ...overrides,
  };
}

function mount() {
  render(<ChatView sessionKey="k1" title="My chat" profileName="Work" cwd="/tmp/project" />);
}

beforeEach(() => {
  listener = null;
  vi.mocked(api.agentPrompt).mockReset().mockResolvedValue(undefined);
  vi.mocked(api.agentInterrupt).mockReset().mockResolvedValue(undefined);
  vi.mocked(api.agentSetMode).mockReset().mockResolvedValue(undefined);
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

test("enter_sends_shift_enter_newline", () => {
  mount();
  push(readyEvent());
  const box = screen.getByRole("textbox", { name: "Message" });

  fireEvent.change(box, { target: { value: "line one" } });
  fireEvent.keyDown(box, { key: "Enter", shiftKey: true });
  expect(api.agentPrompt).not.toHaveBeenCalled();

  fireEvent.change(box, { target: { value: "line one\nline two" } });
  fireEvent.keyDown(box, { key: "Enter" });
  expect(api.agentPrompt).toHaveBeenCalledTimes(1);
  expect(api.agentPrompt).toHaveBeenCalledWith(
    "k1",
    "line one\nline two",
    expect.objectContaining({ uuid: expect.any(String), attachments: [] }),
  );
  expect((box as HTMLTextAreaElement).value).toBe("");
});

test("interrupt_visible_while_running", () => {
  mount();
  push(readyEvent());
  expect(screen.queryByRole("button", { name: "Interrupt" })).not.toBeInTheDocument();

  const box = screen.getByRole("textbox", { name: "Message" });
  fireEvent.change(box, { target: { value: "work please" } });
  fireEvent.keyDown(box, { key: "Enter" });

  const button = screen.getByRole("button", { name: "Interrupt" });
  fireEvent.click(button);
  expect(api.agentInterrupt).toHaveBeenCalledWith("k1");

  push({ kind: "turnEnd", isError: false, durationMs: 5 });
  expect(screen.queryByRole("button", { name: "Interrupt" })).not.toBeInTheDocument();
});

test("slash_suggestions", () => {
  mount();
  push(readyEvent());
  const box = screen.getByRole("textbox", { name: "Message" });
  expect(screen.queryByRole("listbox", { name: "Slash commands" })).not.toBeInTheDocument();

  fireEvent.change(box, { target: { value: "/" } });
  const list = screen.getByRole("listbox", { name: "Slash commands" });
  expect(within(list).getAllByRole("option")).toHaveLength(3);

  fireEvent.change(box, { target: { value: "/c" } });
  const filtered = screen.getByRole("listbox", { name: "Slash commands" });
  expect(within(filtered).getByRole("option", { name: /compact/ })).toBeInTheDocument();
  expect(within(filtered).getByRole("option", { name: /clear/ })).toBeInTheDocument();
  expect(within(filtered).queryByRole("option", { name: /review/ })).not.toBeInTheDocument();
});

test("edit_tool_shows_diff", async () => {
  mount();
  push(readyEvent());
  push({
    kind: "assistantMessage",
    messageId: "m1",
    blocks: [
      {
        type: "toolUse",
        id: "t1",
        name: "Edit",
        input: {
          file_path: "/tmp/project/a.txt",
          old_string: "keep\nold line",
          new_string: "keep\nnew line",
        },
      },
    ],
  });
  const rows = screen
    .getAllByRole("button", { expanded: false })
    .filter((b) => b.closest(".tool-card") !== null);
  expect(rows).toHaveLength(1);
  fireEvent.click(rows[0]);
  await screen.findByRole("figure", { name: "Diff" });
  const diff = screen.getByRole("figure", { name: "Diff" });
  // Lines may wrap changed words in marks, so match each line's whole text.
  const line = (text: string) => (_: string, el: Element | null) =>
    el?.hasAttribute("data-kind") === true && el.textContent?.replace(/\s+/g, " ").trim() === text;
  expect(within(diff).getByText(line("- old line"))).toBeInTheDocument();
  expect(within(diff).getByText(line("+ new line"))).toBeInTheDocument();
  expect(within(diff).queryByText(line("- keep"))).not.toBeInTheDocument();
  expect(within(diff).queryByText(line("+ keep"))).not.toBeInTheDocument();
});

test("mode_select_calls_set_mode", () => {
  mount();
  push(readyEvent());
  fireEvent.click(screen.getByRole("button", { name: "Mode: Manual" }));
  const menu = screen.getByRole("menu");
  const labels = within(menu)
    .getAllByRole("menuitemradio")
    .map((o) => o.textContent);
  expect(labels).toEqual(expect.arrayContaining(["Manual", "Accept edits", "Plan"]));

  fireEvent.click(within(menu).getByRole("menuitemradio", { name: "Plan" }));
  expect(api.agentSetMode).toHaveBeenCalledWith("k1", "plan");

  expect(screen.getByText("My chat")).toBeInTheDocument();
  expect(screen.getByText("Work")).toBeInTheDocument();
  expect(screen.getByText("/tmp/project")).toBeInTheDocument();
});

test("composer_disabled_when_closed", () => {
  mount();
  push(readyEvent());
  expect(screen.getByRole("textbox", { name: "Message" })).toBeEnabled();

  push({ kind: "closed", reason: "done" });
  expect(screen.getByRole("textbox", { name: "Message" })).toBeDisabled();

  push({ kind: "notice", text: "ignored" }, "other-key");
  expect(screen.queryByText("ignored")).not.toBeInTheDocument();
});
