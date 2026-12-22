import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentEvent, Question } from "../../src/agent-types";
import * as api from "../../src/api";
import { ChatView } from "../../src/chat/ChatView";
import { PermissionCard } from "../../src/chat/PermissionCard";
import { PlanCard } from "../../src/chat/PlanCard";
import { QuestionCard } from "../../src/chat/QuestionCard";
import { groupItems } from "../../src/chat/group";
import type { ChatItem } from "../../src/chat/reducer";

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

function push(event: AgentEvent) {
  act(() => {
    listener?.({ sessionKey: "k1", event });
  });
}

beforeEach(() => {
  listener = null;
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

const tool = (id: string, name: string): Extract<ChatItem, { kind: "tool" }> => ({
  kind: "tool",
  toolUseId: id,
  name,
  input: { file_path: `/tmp/${id}.txt` },
  result: null,
});

const user: ChatItem = { kind: "user", text: "hello" };
const notice: ChatItem = { kind: "notice", text: "note" };

function mount(profileName?: string) {
  render(<ChatView sessionKey="k1" title="My chat" profileName={profileName} cwd="/tmp/project" />);
}

function pushTools(names: string[]) {
  push({
    kind: "assistantMessage",
    messageId: "m1",
    blocks: names.map((name, i) => ({
      type: "toolUse" as const,
      id: `t${i}`,
      name,
      input: { file_path: `/tmp/f${i}.txt`, pattern: "x" },
    })),
  });
}

test("group_items_two_or_more_consecutive_reads", () => {
  const rows = groupItems([user, tool("a", "Read"), tool("b", "Grep"), tool("c", "Glob"), notice]);
  expect(rows.map((r) => r.kind)).toEqual(["item", "readGroup", "item"]);
  const group = rows[1];
  if (group?.kind !== "readGroup") throw new Error("expected readGroup");
  expect(group.items.map((i) => i.toolUseId)).toEqual(["a", "b", "c"]);

  const single = groupItems([tool("a", "Read")]);
  expect(single).toHaveLength(1);
  expect(single[0]?.kind).toBe("item");

  const ls = groupItems([tool("a", "LS"), tool("b", "LS")]);
  expect(ls.map((r) => r.kind)).toEqual(["readGroup"]);
});

test("group_breaks_on_other_items", () => {
  const rows = groupItems([
    tool("a", "Read"),
    tool("b", "Read"),
    user,
    tool("c", "Read"),
    tool("d", "Read"),
    tool("e", "Edit"),
    tool("f", "Read"),
  ]);
  expect(rows.map((r) => r.kind)).toEqual(["readGroup", "item", "readGroup", "item", "item"]);
  const lengths = rows.map((r) => (r.kind === "readGroup" ? r.items.length : 1));
  expect(lengths).toEqual([2, 1, 2, 1, 1]);
});

test("group_is_stable_for_same_input", () => {
  const items: ChatItem[] = [user, tool("a", "Read"), tool("b", "Read"), notice];
  const first = groupItems(items);
  const second = groupItems(items);
  expect(second).toHaveLength(first.length);
  first.forEach((row, i) => {
    expect(second[i]).toBe(row);
  });
});

test("read_group_names", () => {
  mount();
  pushTools(["Read", "Read", "Read"]);
  const reads = screen.getByRole("button", { name: "Read 3 files" });
  expect(reads).toHaveAttribute("aria-expanded", "false");
  fireEvent.click(reads);
  expect(screen.getByRole("button", { name: "Read 3 files" })).toHaveAttribute(
    "aria-expanded",
    "true",
  );
  expect(screen.getAllByText(/Read/).length).toBeGreaterThanOrEqual(4);
  cleanup();

  mount();
  pushTools(["Read", "Grep"]);
  expect(screen.getByRole("button", { name: "2 lookups" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /Read \d+ files/ })).toBeNull();
});

test("tool_row_status_labels", () => {
  mount();
  push({
    kind: "assistantMessage",
    messageId: "m1",
    blocks: [{ type: "toolUse", id: "t1", name: "Bash", input: { command: "ls -la" } }],
  });
  expect(screen.getByText(/Bash/)).toBeInTheDocument();
  expect(screen.getByText(/ls -la/)).toBeInTheDocument();
  expect(screen.getByLabelText("Running")).toBeInTheDocument();

  push({ kind: "toolResult", toolUseId: "t1", text: "ok", isError: false });
  expect(screen.getByLabelText("Done")).toBeInTheDocument();
  expect(screen.queryByLabelText("Running")).toBeNull();

  push({
    kind: "assistantMessage",
    messageId: "m2",
    blocks: [{ type: "toolUse", id: "t2", name: "Bash", input: { command: "false" } }],
  });
  push({ kind: "toolResult", toolUseId: "t2", text: "boom", isError: true });
  expect(screen.getByLabelText("Failed")).toBeInTheDocument();
});

test("user_and_assistant_roles", () => {
  mount();
  push({ kind: "userMessage", text: "question from me" });
  push({
    kind: "assistantMessage",
    messageId: "m1",
    blocks: [{ type: "text", text: "answer from claude" }],
  });
  const userRow = screen.getByText("question from me").closest('[data-role="user"]');
  expect(userRow).not.toBeNull();
  const assistantRow = screen.getByText("answer from claude").closest('[data-role="assistant"]');
  expect(assistantRow).not.toBeNull();
  expect(userRow).not.toBe(assistantRow);
  expect(document.querySelectorAll('[data-role="user"]')).toHaveLength(1);
  expect(document.querySelectorAll('[data-role="assistant"]')).toHaveLength(1);
});

test("thinking_collapsed_by_default", () => {
  mount();
  push({
    kind: "assistantMessage",
    messageId: "m1",
    blocks: [
      { type: "thinking", text: "secret reasoning" },
      { type: "text", text: "visible answer" },
    ],
  });
  const toggle = screen.getByRole("button", { name: "Thinking" });
  expect(toggle).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByText(/secret reasoning/)).toBeNull();
  expect(screen.getByText("visible answer")).toBeInTheDocument();

  fireEvent.click(toggle);
  expect(screen.getByRole("button", { name: "Thinking" })).toHaveAttribute(
    "aria-expanded",
    "true",
  );
  expect(screen.getByText(/secret reasoning/)).toBeInTheDocument();
});

test("primary_button_per_card", () => {
  const noop = vi.fn();
  const questions: Question[] = [
    {
      question: "Which color?",
      header: "Color",
      multiSelect: false,
      options: [
        { label: "Red", description: "warm" },
        { label: "Blue", description: "cool" },
      ],
    },
  ];
  const primaries = (container: HTMLElement) =>
    Array.from(container.querySelectorAll('button[data-variant="primary"]'));

  const permission = render(
    <PermissionCard
      event={{
        kind: "permissionRequest",
        requestId: "r1",
        toolName: "Bash",
        input: { command: "ls" },
        canAllowAlways: true,
      }}
      status="pending"
      summary={null}
      onRespond={noop}
    />,
  );
  const permissionPrimary = primaries(permission.container);
  expect(permissionPrimary).toHaveLength(1);
  expect(permissionPrimary[0]).toBe(screen.getByRole("button", { name: "Allow once" }));
  permission.unmount();

  const question = render(
    <QuestionCard
      event={{ kind: "questionRequest", requestId: "r2", questions }}
      status="pending"
      summary={null}
      onRespond={noop}
    />,
  );
  const questionPrimary = primaries(question.container);
  expect(questionPrimary).toHaveLength(1);
  expect(within(question.container).getByRole("button", { name: "Submit" })).toBe(
    questionPrimary[0],
  );
  question.unmount();

  const plan = render(
    <PlanCard
      event={{ kind: "planRequest", requestId: "r3", plan: "# Plan" }}
      status="pending"
      summary={null}
      onRespond={noop}
    />,
  );
  const planPrimary = primaries(plan.container);
  expect(planPrimary).toHaveLength(1);
  expect(planPrimary[0]).toBe(screen.getByRole("button", { name: "Approve" }));
});

test("header_hides_default_profile", () => {
  mount("Use my settings");
  expect(screen.getByText("My chat")).toBeInTheDocument();
  expect(screen.getByText(/project/)).toBeInTheDocument();
  expect(screen.queryByText("Use my settings")).toBeNull();
  cleanup();

  mount("Work");
  expect(screen.getByText("Work")).toBeInTheDocument();
  cleanup();

  mount();
  expect(screen.getByText("My chat")).toBeInTheDocument();
});
