import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { AgentEvent, AgentResponse } from "../../src/agent-types";
import { PlanCard } from "../../src/chat/PlanCard";

afterEach(cleanup);

const plan: AgentEvent = {
  kind: "planRequest",
  requestId: "r-fake-plan",
  plan: "# Fake plan\n\n- fake step one",
};

const HINT = "Enter sends this to the agent and it keeps planning. Approve does not send it.";

const mount = () => {
  const onRespond = vi.fn();
  render(<PlanCard event={plan} status="pending" summary={null} onRespond={onRespond} />);
  return onRespond;
};

const box = () => screen.getByRole("textbox", { name: "Feedback" });

const type = (text: string) => fireEvent.change(box(), { target: { value: text } });

const answers = (fn: ReturnType<typeof vi.fn>) =>
  fn.mock.calls.map((call) => call[0] as AgentResponse);

test("typed_feedback_sends_and_keeps_planning", () => {
  let onRespond = mount();
  type("fake split step one");
  fireEvent.click(screen.getByRole("button", { name: "Send and keep planning" }));
  expect(answers(onRespond)).toEqual([
    { kind: "plan", approve: false, feedback: "fake split step one" },
  ]);
  cleanup();

  onRespond = mount();
  fireEvent.click(screen.getByRole("button", { name: "Keep planning" }));
  const [empty] = answers(onRespond);
  expect(empty).toEqual({ kind: "plan", approve: false });
  expect("feedback" in (empty as object)).toBe(false);
  cleanup();

  onRespond = mount();
  type("fake text the approve ignores");
  fireEvent.click(screen.getByRole("button", { name: "Approve" }));
  const [approved] = answers(onRespond);
  expect(approved).toEqual({ kind: "plan", approve: true });
  expect("feedback" in (approved as object)).toBe(false);
});

test("the_button_label_follows_the_box", () => {
  mount();
  expect(screen.getByRole("button", { name: "Keep planning" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Send and keep planning" })).toBeNull();
  expect(screen.getByRole("button", { name: "Approve" })).toBeInTheDocument();

  type("fake note");
  expect(screen.getByRole("button", { name: "Send and keep planning" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Keep planning" })).toBeNull();
  expect(screen.getByRole("button", { name: "Approve" })).toBeInTheDocument();

  type("   \n  ");
  expect(screen.getByRole("button", { name: "Keep planning" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Send and keep planning" })).toBeNull();

  type("");
  expect(screen.getByRole("button", { name: "Keep planning" })).toBeInTheDocument();
});

test("enter_sends_shift_enter_breaks", () => {
  let onRespond = mount();
  type("fake first line");
  const shifted = fireEvent.keyDown(box(), { key: "Enter", code: "Enter", shiftKey: true });
  expect(shifted).toBe(true);
  expect(onRespond).not.toHaveBeenCalled();

  fireEvent.keyDown(box(), { key: "Enter", code: "Enter" });
  expect(answers(onRespond)).toEqual([
    { kind: "plan", approve: false, feedback: "fake first line" },
  ]);
  cleanup();

  onRespond = mount();
  fireEvent.keyDown(box(), { key: "Enter", code: "Enter" });
  expect(onRespond).not.toHaveBeenCalled();
  expect(screen.getByRole("button", { name: "Keep planning" })).toBeInTheDocument();
});

test("composing_enter_does_not_send", () => {
  const onRespond = mount();
  type("fake composed word");
  fireEvent.compositionStart(box());
  fireEvent.keyDown(box(), { key: "Enter", code: "Enter", isComposing: true, keyCode: 229 });
  expect(onRespond).not.toHaveBeenCalled();
  fireEvent.compositionEnd(box());

  fireEvent.keyDown(box(), { key: "Enter", code: "Enter" });
  expect(answers(onRespond)).toEqual([
    { kind: "plan", approve: false, feedback: "fake composed word" },
  ]);
});

test("the_hint_names_where_text_goes", () => {
  mount();
  expect(box()).toHaveAccessibleDescription(HINT);
  expect(screen.getByText(HINT)).toBeInTheDocument();
  type("fake note");
  expect(box()).toHaveAccessibleDescription(HINT);
});
