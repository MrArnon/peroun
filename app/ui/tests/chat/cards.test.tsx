import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { AgentEvent, AgentResponse, Question } from "../../src/agent-types";
import { BlockedPrompt } from "../../src/chat/BlockedPrompt";
import { PermissionCard } from "../../src/chat/PermissionCard";
import { PlanCard } from "../../src/chat/PlanCard";
import { QuestionCard } from "../../src/chat/QuestionCard";

afterEach(cleanup);

type Status = "pending" | "answered" | "cancelled";

const permissionEvent = (
  canAllowAlways: boolean,
  input: unknown = { command: "ls -la" },
): AgentEvent => ({
  kind: "permissionRequest",
  requestId: "r1",
  toolName: "Bash",
  input,
  canAllowAlways,
});

const planEvent: AgentEvent = {
  kind: "planRequest",
  requestId: "r3",
  plan: "# Plan\n\n- step one",
};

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
  {
    question: "Which fruits?",
    header: "Fruit",
    multiSelect: true,
    options: [
      { label: "Apple", description: "round" },
      { label: "Banana", description: "long" },
      { label: "Cherry", description: "small" },
    ],
  },
  {
    question: "Which size?",
    header: "Size",
    multiSelect: false,
    options: [
      { label: "Small", description: "s" },
      { label: "Large", description: "l" },
    ],
  },
];

const questionEvent: AgentEvent = { kind: "questionRequest", requestId: "r2", questions };

function lastResponse(fn: ReturnType<typeof vi.fn>): AgentResponse {
  const call = fn.mock.calls.at(-1);
  if (!call) throw new Error("onRespond was not called");
  return call[0] as AgentResponse;
}

function renderPermission(
  canAllowAlways: boolean,
  status: Status = "pending",
  summary: string | null = null,
) {
  const onRespond = vi.fn();
  render(
    <PermissionCard
      event={permissionEvent(canAllowAlways)}
      status={status}
      summary={summary}
      onRespond={onRespond}
    />,
  );
  return onRespond;
}

test("permission_buttons_send_responses", () => {
  let onRespond = renderPermission(true);
  expect(screen.getByText(/Bash/)).toBeInTheDocument();
  expect(screen.getByText(/ls -la/)).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Allow once" }));
  expect(lastResponse(onRespond)).toEqual({ kind: "permission", decision: "allowOnce" });
  cleanup();

  onRespond = renderPermission(true);
  fireEvent.click(screen.getByRole("button", { name: "Always allow" }));
  expect(lastResponse(onRespond)).toEqual({ kind: "permission", decision: "allowAlways" });
  cleanup();

  onRespond = renderPermission(true);
  fireEvent.click(screen.getByRole("button", { name: "Deny" }));
  let response = lastResponse(onRespond);
  expect(response).toEqual({ kind: "permission", decision: "deny" });
  expect("message" in response).toBe(false);
  cleanup();

  onRespond = renderPermission(true);
  fireEvent.change(screen.getByRole("textbox", { name: "Deny message" }), {
    target: { value: "not now" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Deny" }));
  response = lastResponse(onRespond);
  expect(response).toEqual({ kind: "permission", decision: "deny", message: "not now" });
  cleanup();

  onRespond = renderPermission(true);
  fireEvent.keyDown(screen.getByRole("button", { name: "Allow once" }), { key: "Enter" });
  expect(lastResponse(onRespond)).toEqual({ kind: "permission", decision: "allowOnce" });
  cleanup();

  onRespond = renderPermission(true);
  fireEvent.keyDown(screen.getByRole("button", { name: "Allow once" }), { key: "Escape" });
  expect(screen.getByRole("button", { name: "Deny" })).toHaveFocus();
  expect(onRespond).not.toHaveBeenCalled();
});

test("always_allow_hidden_without_suggestions", () => {
  renderPermission(false);
  expect(screen.getByRole("button", { name: "Allow once" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Deny" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Always allow" })).toBeNull();
});

test("question_single_multi_and_other", () => {
  const onRespond = vi.fn();
  render(
    <QuestionCard event={questionEvent} status="pending" summary={null} onRespond={onRespond} />,
  );

  const color = screen.getByRole("group", { name: "Color" });
  const fruit = screen.getByRole("group", { name: "Fruit" });
  const size = screen.getByRole("group", { name: "Size" });
  expect(color).toHaveTextContent("Which color?");

  const red = within(color).getByRole("radio", { name: "Red" });
  fireEvent.click(red);
  expect(red).toBeChecked();

  const apple = screen.getByRole("checkbox", { name: "Apple" });
  const cherry = screen.getByRole("checkbox", { name: "Cherry" });
  fireEvent.click(cherry);
  fireEvent.click(apple);
  expect(apple).toBeChecked();
  expect(fruit).toContainElement(apple);

  const other = within(size).getByRole("radio", { name: "Other" });
  fireEvent.click(other);
  fireEvent.change(screen.getByRole("textbox", { name: "Other answer" }), {
    target: { value: "Medium" },
  });

  fireEvent.click(screen.getByRole("button", { name: "Submit" }));
  expect(lastResponse(onRespond)).toEqual({
    kind: "question",
    answers: {
      "Which color?": "Red",
      "Which fruits?": "Apple, Cherry",
      "Which size?": "Medium",
    },
  });
});

test("plan_approve_and_reject_with_feedback", () => {
  let onRespond = vi.fn();
  render(<PlanCard event={planEvent} status="pending" summary={null} onRespond={onRespond} />);
  expect(screen.getByText("step one")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Approve" }));
  expect(lastResponse(onRespond)).toEqual({ kind: "plan", approve: true });
  cleanup();

  onRespond = vi.fn();
  render(<PlanCard event={planEvent} status="pending" summary={null} onRespond={onRespond} />);
  fireEvent.click(screen.getByRole("button", { name: "Keep planning" }));
  let response = lastResponse(onRespond);
  expect(response).toEqual({ kind: "plan", approve: false });
  expect("feedback" in response).toBe(false);
  cleanup();

  onRespond = vi.fn();
  render(<PlanCard event={planEvent} status="pending" summary={null} onRespond={onRespond} />);
  fireEvent.change(screen.getByRole("textbox", { name: "Feedback" }), {
    target: { value: "split step one" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Send and keep planning" }));
  response = lastResponse(onRespond);
  expect(response).toEqual({ kind: "plan", approve: false, feedback: "split step one" });
});

test("answered_card_collapses", () => {
  const cards: [string, ReturnType<typeof render>][] = [];
  const noop = vi.fn();
  cards.push([
    "Allowed once",
    render(
      <PermissionCard
        event={permissionEvent(true)}
        status="answered"
        summary="Allowed once"
        onRespond={noop}
      />,
    ),
  ]);
  cards.push([
    "Red and Apple",
    render(
      <QuestionCard
        event={questionEvent}
        status="answered"
        summary="Red and Apple"
        onRespond={noop}
      />,
    ),
  ]);
  cards.push([
    "Plan approved",
    render(
      <PlanCard event={planEvent} status="answered" summary="Plan approved" onRespond={noop} />,
    ),
  ]);
  for (const [text] of cards) expect(screen.getByText(text)).toBeInTheDocument();
  expect(screen.queryAllByRole("button")).toHaveLength(0);
  expect(screen.queryAllByRole("textbox")).toHaveLength(0);
  expect(screen.queryAllByRole("radio")).toHaveLength(0);
  expect(screen.queryAllByRole("checkbox")).toHaveLength(0);
});

test("cancelled_card_shows_cancelled", () => {
  const noop = vi.fn();
  const { container: a } = render(
    <PermissionCard
      event={permissionEvent(true)}
      status="cancelled"
      summary={null}
      onRespond={noop}
    />,
  );
  expect(a).toHaveTextContent("Cancelled");
  cleanup();
  const { container: b } = render(
    <QuestionCard event={questionEvent} status="cancelled" summary={null} onRespond={noop} />,
  );
  expect(b).toHaveTextContent("Cancelled");
  expect(screen.queryAllByRole("button")).toHaveLength(0);
  cleanup();
  const { container: c } = render(
    <PlanCard event={planEvent} status="cancelled" summary={null} onRespond={noop} />,
  );
  expect(c).toHaveTextContent("Cancelled");
  expect(screen.queryAllByRole("button")).toHaveLength(0);
});

test("blocked_prompt_edit_and_resend", () => {
  const onEdit = vi.fn();
  render(<BlockedPrompt prompt="delete everything" reason="policy says no" onEdit={onEdit} />);
  expect(screen.getByText(/delete everything/)).toBeInTheDocument();
  expect(screen.getByText(/policy says no/)).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Edit and resend" }));
  expect(onEdit).toHaveBeenCalledWith("delete everything");
});
