import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { TaskInfo } from "../../src/agent-types";
import { TasksBar } from "../../src/chat/tasks/TasksBar";
import { chips, stubWindow, task } from "./fake-tasks";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const START = 1_800_000_000_000;
let clock = START;
const now = () => clock;

function bar(tasks: TaskInfo[], onOpenAt: (id: string) => void = () => {}) {
  return (
    <TasksBar
      sessionKey="fake-bar"
      tasks={tasks}
      expanded={false}
      onToggle={() => {}}
      onOpenAt={onOpenAt}
      now={now}
    />
  );
}

beforeEach(() => {
  clock = START;
  stubWindow();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

test("unknown_types_keep_their_word", () => {
  render(
    bar([task({ taskId: "tfuture", kind: "other", typeWord: "future_kind", description: "Fake" })]),
  );
  expect(screen.getByRole("button", { name: /^Task: future_kind/ })).toBeInTheDocument();
});

test("bar_shows_running_chips_newest_first", () => {
  const a = task({ taskId: "ta", description: "Fake alpha" });
  const b = task({ taskId: "tb", kind: "subagent", subagentType: "fake-reviewer" });
  const c = task({ taskId: "tc", kind: "workflow", workflowName: "fake-flow" });
  const view = render(bar([a]));
  clock += 1000;
  view.rerender(bar([a, b]));
  clock += 1000;
  view.rerender(bar([a, b, c]));

  const shown = chips();
  expect(shown).toHaveLength(3);
  expect(shown[0]).toHaveAccessibleName(/^Workflow: fake-flow/);
  expect(shown[1]).toHaveAccessibleName(/^Subagent: fake-reviewer/);
  expect(shown[2]).toHaveAccessibleName(/^Shell: Fake alpha/);
});

test("chips_are_capped", () => {
  const four = [1, 2, 3, 4].map((i) => task({ taskId: `t${i}`, description: `Fake job ${i}` }));
  const opened = vi.fn();
  const view = render(bar(four.slice(0, 1), opened));
  for (let n = 2; n <= 3; n++) {
    clock += 1000;
    view.rerender(bar(four.slice(0, n), opened));
  }
  expect(chips()).toHaveLength(3);
  expect(screen.queryByText(/^\+\d+ more$/)).not.toBeInTheDocument();

  clock += 1000;
  view.rerender(bar(four, opened));
  expect(chips()).toHaveLength(3);
  expect(screen.getByText("+1 more")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /Fake job 1\b/ })).not.toBeInTheDocument();

  fireEvent.click(chips()[0] as HTMLElement);
  expect(opened).toHaveBeenCalledWith("t4");
});

test("times_tick_from_the_reported_duration", () => {
  vi.useFakeTimers();
  vi.setSystemTime(START);
  const tick = () => {
    clock += 1000;
    act(() => {
      vi.advanceTimersByTime(1000);
    });
  };

  const reported = task({ taskId: "treported", description: "Fake reported", durationMs: 30_000 });
  const view = render(bar([reported]));
  const chip = () => screen.getByRole("button", { name: /^Shell: Fake reported/ });
  expect(chip()).toHaveTextContent(/\b30 s\b/);
  tick();
  expect(chip()).toHaveTextContent(/\b31 s\b/);
  expect(chip()).not.toHaveTextContent(/\b30 s\b/);

  const fresh = task({ taskId: "tfresh", description: "Fake fresh" });
  view.rerender(bar([reported, fresh]));
  const second = () => screen.getByRole("button", { name: /^Shell: Fake fresh/ });
  tick();
  tick();
  expect(second()).toHaveTextContent(/\b2 s\b/);
  expect(chip()).toHaveTextContent(/\b33 s\b/);
});
