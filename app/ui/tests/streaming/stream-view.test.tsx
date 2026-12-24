import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import { ChatView } from "../../src/chat/ChatView";
import { listeners, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

beforeEach(() => {
  resetApi();
});

afterEach(cleanup);

function mount(sessionKey: string) {
  render(<ChatView sessionKey={sessionKey} title="Stream chat" cwd="/tmp/project" />);
}

function push(sessionKey: string, event: AgentEvent) {
  act(() => {
    listeners.agentEvent?.({ sessionKey, event });
  });
}

const shown = () => document.body.textContent ?? "";

const thinking = { type: "thinking" as const, text: "Planning the answer" };
const alpha = { type: "text" as const, text: "Alpha" };
const tool = {
  type: "toolUse" as const,
  id: "t1",
  name: "Bash",
  input: { command: "ls -la" },
};
const omega = { type: "text" as const, text: "Omega" };

test("four_block_reply_keeps_every_block_in_order", () => {
  const key = "k-four";
  mount(key);
  const steps: { event: AgentEvent; visible?: string }[] = [
    {
      event: {
        kind: "textDelta",
        messageId: "m1",
        text: "Planning the answer",
        index: 0,
        thinking: true,
      },
    },
    { event: { kind: "assistantMessage", messageId: "m1", blocks: [thinking], nextIndex: 1 } },
    { event: { kind: "textDelta", messageId: "m1", text: "Alp", index: 1 }, visible: "Alp" },
    { event: { kind: "textDelta", messageId: "m1", text: "ha", index: 1 }, visible: "Alpha" },
    {
      event: { kind: "assistantMessage", messageId: "m1", blocks: [thinking, alpha], nextIndex: 2 },
    },
    {
      event: {
        kind: "assistantMessage",
        messageId: "m1",
        blocks: [thinking, alpha, tool],
        nextIndex: 3,
      },
    },
    { event: { kind: "textDelta", messageId: "m1", text: "Ome", index: 3 }, visible: "Ome" },
    { event: { kind: "textDelta", messageId: "m1", text: "ga", index: 3 }, visible: "Omega" },
    {
      event: {
        kind: "assistantMessage",
        messageId: "m1",
        blocks: [thinking, alpha, tool, omega],
        nextIndex: 4,
      },
    },
  ];

  const seen: string[] = [];
  for (const [i, step] of steps.entries()) {
    push(key, step.event);
    if (step.visible) seen.push(step.visible);
    for (const text of seen) expect(shown(), `step ${i}: "${text}"`).toContain(text);
  }

  expect(screen.getByText(/Alpha/)).toBeInTheDocument();
  const end = screen.getByText(/Omega/);
  const cards = screen.getAllByText(/ls -la/);
  expect(cards).toHaveLength(1);
  expect(end.compareDocumentPosition(cards[0] as Node) & Node.DOCUMENT_POSITION_FOLLOWING).toBe(
    Node.DOCUMENT_POSITION_FOLLOWING,
  );
  expect(screen.getAllByRole("button", { name: "Thinking" })).toHaveLength(1);
});

test("thinking_preview_while_streaming", () => {
  const key = "k-preview";
  mount(key);
  push(key, { kind: "textDelta", messageId: "m1", text: "Weighing the", index: 0, thinking: true });
  push(key, {
    kind: "textDelta",
    messageId: "m1",
    text: "\n\n  two options",
    index: 0,
    thinking: true,
  });

  const toggle = screen.getByRole("button", { name: "Thinking" });
  expect(toggle).toHaveAttribute("aria-expanded", "false");
  const preview = screen.getByText("Weighing the two options");
  expect(preview).toHaveClass("thinking-preview");
  expect(preview).toHaveAttribute("aria-hidden", "true");
  expect(preview.parentElement).toBe(toggle.parentElement);
  expect(toggle.compareDocumentPosition(preview) & Node.DOCUMENT_POSITION_FOLLOWING).toBe(
    Node.DOCUMENT_POSITION_FOLLOWING,
  );
  const dot = document.querySelector(".thinking-live");
  expect(dot).not.toBeNull();
  expect(dot).toHaveAttribute("aria-hidden", "true");

  fireEvent.click(toggle);
  expect(screen.getByRole("button", { name: "Thinking" })).toHaveAttribute("aria-expanded", "true");
  expect(document.querySelector(".thinking-preview")).toBeNull();
  expect(document.querySelector(".thinking-live")).toBeNull();
  expect(screen.getByText(/Weighing the/)).toBeInTheDocument();
  expect(shown()).toContain("two options");

  fireEvent.click(screen.getByRole("button", { name: "Thinking" }));
  expect(screen.getByRole("button", { name: "Thinking" })).toHaveAttribute(
    "aria-expanded",
    "false",
  );
  expect(document.querySelector(".thinking-preview")).not.toBeNull();

  push(key, {
    kind: "assistantMessage",
    messageId: "m1",
    blocks: [{ type: "thinking", text: "Weighing the\n\n  two options" }],
    nextIndex: 1,
  });
  expect(screen.getByRole("button", { name: "Thinking" })).toBeInTheDocument();
  expect(document.querySelector(".thinking-preview")).toBeNull();
  expect(document.querySelector(".thinking-live")).toBeNull();
  expect(screen.queryByText("Weighing the two options")).toBeNull();
});
