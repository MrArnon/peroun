import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import { PermissionCard } from "../../src/chat/PermissionCard";
import { PlanCard } from "../../src/chat/PlanCard";
import { QuestionCard } from "../../src/chat/QuestionCard";

afterEach(cleanup);

const permission: AgentEvent = {
  kind: "permissionRequest",
  requestId: "r1",
  toolName: "Bash",
  input: { command: "ls" },
  canAllowAlways: true,
};
const plan: AgentEvent = { kind: "planRequest", requestId: "r3", plan: "- a" };
const question: AgentEvent = {
  kind: "questionRequest",
  requestId: "r2",
  questions: [
    {
      question: "Which color?",
      header: "Color",
      multiSelect: false,
      options: [{ label: "Red", description: "warm tone" }],
    },
  ],
};

test("escape_then_enter_denies", () => {
  const onRespond = vi.fn();
  render(
    <PermissionCard event={permission} status="pending" summary={null} onRespond={onRespond} />,
  );
  fireEvent.keyDown(screen.getByRole("button", { name: "Allow once" }), { key: "Escape" });
  const deny = screen.getByRole("button", { name: "Deny" });
  expect(deny).toHaveFocus();
  fireEvent.keyDown(deny, { key: "Enter" });
  expect(onRespond).not.toHaveBeenCalled();
  fireEvent.click(deny);
  expect(onRespond).toHaveBeenCalledWith({ kind: "permission", decision: "deny" });
});

test("enter_on_always_allow_is_not_allow_once", () => {
  const onRespond = vi.fn();
  render(
    <PermissionCard event={permission} status="pending" summary={null} onRespond={onRespond} />,
  );
  const always = screen.getByRole("button", { name: "Always allow" });
  fireEvent.keyDown(always, { key: "Enter" });
  expect(onRespond).not.toHaveBeenCalled();
  fireEvent.click(always);
  expect(onRespond).toHaveBeenCalledTimes(1);
  expect(onRespond).toHaveBeenCalledWith({ kind: "permission", decision: "allowAlways" });
});

test("double_click_sends_one_response", () => {
  const p = vi.fn();
  render(<PermissionCard event={permission} status="pending" summary={null} onRespond={p} />);
  const allow = screen.getByRole("button", { name: "Allow once" });
  fireEvent.click(allow);
  fireEvent.click(allow);
  fireEvent.keyDown(allow, { key: "Enter" });
  expect(p).toHaveBeenCalledTimes(1);
  cleanup();

  const q = vi.fn();
  render(<QuestionCard event={question} status="pending" summary={null} onRespond={q} />);
  const submit = screen.getByRole("button", { name: "Submit" });
  fireEvent.click(submit);
  fireEvent.click(submit);
  expect(q).toHaveBeenCalledTimes(1);
  cleanup();

  const pl = vi.fn();
  render(<PlanCard event={plan} status="pending" summary={null} onRespond={pl} />);
  const approve = screen.getByRole("button", { name: "Approve" });
  fireEvent.click(approve);
  fireEvent.click(approve);
  fireEvent.click(screen.getByRole("button", { name: "Keep planning" }));
  expect(pl).toHaveBeenCalledTimes(1);
});

test("option_description_is_described_by", () => {
  render(<QuestionCard event={question} status="pending" summary={null} onRespond={vi.fn()} />);
  expect(screen.getByRole("radio", { name: "Red" })).toHaveAccessibleDescription("warm tone");
});
