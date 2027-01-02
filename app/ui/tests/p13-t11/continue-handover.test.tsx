import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { PlanLimit } from "../../src/agent-types";
import { ChatView } from "../../src/chat/ChatView";
import { cancelContinue } from "../../src/chat/limitContinue";
import { forgetPlan, notePlan } from "../../src/chat/planSeen";
import { clock, limit, secs } from "../p10-plan-limits/helpers";
import { listeners, mocks, resetApi } from "../workspace/helpers";

const held = vi.hoisted(() => ({ calls: [] as (() => void)[] }));

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/chat/limitContinue", async (orig) => {
  const m = await orig<typeof import("../../src/chat/limitContinue")>();
  return {
    ...m,
    scheduleContinue: (...a: Parameters<typeof m.scheduleContinue>) => {
      held.calls.push(() => m.scheduleContinue(...a));
    },
  };
});

await import("../../src/api");
await import("../../src/chat/planLimits/PlanLimits");

const KEY = "k-fake-handover";
const RESET = secs(new Date(2027, 0, 5, 14, 5));
let seq = 0;

const push = (event: Record<string, unknown>) =>
  act(() => {
    seq += 1;
    listeners.agentEvent?.({ sessionKey: KEY, event: event as never, ...{ seq } });
  });
const reached = (): PlanLimit =>
  limit({ window: "fiveHour", usedPercent: 100, status: "reached", resetsAt: RESET });

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true, toFake: ["Date"] });
  vi.setSystemTime(new Date(2027, 0, 5, 13, 0, 0));
  resetApi();
  localStorage.clear();
  held.calls = [];
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
});

afterEach(() => {
  cleanup();
  forgetPlan(KEY);
  cancelContinue(KEY);
  vi.useRealTimers();
});

test("cancel_takes_the_focus_when_the_continue_shows_renders_after_the_press", async () => {
  render(<ChatView sessionKey={KEY} title="Fake chat" cwd="/work/alpha" />);
  push({
    kind: "ready",
    agentSessionId: "fake-agent-handover",
    model: "fake-model",
    permissionMode: "default",
    cwd: "/work/alpha",
    mcpServers: [],
    slashCommands: [],
  });
  act(() => notePlan(KEY, { kind: "planLimits", limits: [reached()] } as never));
  push({ kind: "turnEnd", isError: true, durationMs: 5 });
  const button = await screen.findByRole("button", {
    name: new RegExp(`^Continue at ${clock(14, 6)}$`),
  });
  act(() => fireEvent.click(button));
  expect(held.calls).toHaveLength(1);
  // A render in between, before the continue store answers.
  act(() => notePlan(KEY, { kind: "planLimits", limits: [reached()] } as never));
  act(() => {
    for (const c of held.calls) c();
  });
  await waitFor(() => expect(screen.getByRole("button", { name: "Cancel" })).toHaveFocus());
});
