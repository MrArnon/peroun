import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { PlanLimit } from "../../src/agent-types";
import { ChatView } from "../../src/chat/ChatView";
import { cancelContinue } from "../../src/chat/limitContinue";
import { forgetPlan, notePlan } from "../../src/chat/planSeen";
import { continues } from "../../src/workspace/continuesList";
import { clock, limit, secs } from "../p10-plan-limits/helpers";
import { listeners, mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");
await import("../../src/chat/limitContinue");
await import("../../src/chat/planLimits/PlanLimits");

const KEY = "k-fake-ends";
const START = new Date(2027, 0, 5, 13, 0, 0);
const RESET = secs(new Date(2027, 0, 5, 14, 5));
let seq = 0;

const push = (event: Record<string, unknown>) =>
  act(() => {
    seq += 1;
    listeners.agentEvent?.({ sessionKey: KEY, event: event as never, ...{ seq } });
  });
const box = () => screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;
const reached: PlanLimit = limit({
  window: "fiveHour",
  usedPercent: 100,
  status: "reached",
  resetsAt: RESET,
});

beforeEach(() => {
  vi.useFakeTimers({
    shouldAdvanceTime: true,
    toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "Date"],
  });
  vi.setSystemTime(START);
  resetApi();
  localStorage.clear();
  sessionStorage.clear();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
});

afterEach(() => {
  cleanup();
  forgetPlan(KEY);
  cancelContinue(KEY);
  vi.useRealTimers();
});

async function pressContinue(text: string) {
  render(<ChatView sessionKey={KEY} title="Fake chat" cwd="/work/alpha" />);
  push({
    kind: "ready",
    agentSessionId: "fake-agent-ends",
    model: "fake-model",
    permissionMode: "default",
    cwd: "/work/alpha",
    mcpServers: [],
    slashCommands: [],
  });
  act(() => notePlan(KEY, { kind: "planLimits", limits: [reached] } as never));
  push({ kind: "turnEnd", isError: true, durationMs: 5 });
  act(() => {
    fireEvent.change(box(), { target: { value: text } });
  });
  const button = await screen.findByRole("button", {
    name: new RegExp(`^Continue at ${clock(14, 6)}$`),
  });
  act(() => fireEvent.click(button));
  await waitFor(() => expect(screen.getByRole("button", { name: "Cancel" })).toHaveFocus(), {
    timeout: 5_000,
  });
}

test("the_session_ending_drops_the_continue_and_keeps_its_text", async () => {
  await pressContinue("fake words for later");
  expect(continues()).toHaveLength(1);
  mocks.agentPrompt.mockClear();

  push({ kind: "closed", reason: "fake end" });
  await waitFor(() => expect(continues()).toEqual([]));
  expect(box().value).toBe("fake words for later");
  await act(async () => {
    await vi.advanceTimersByTimeAsync(2 * 60 * 60 * 1000);
  });
  expect(mocks.agentPrompt).not.toHaveBeenCalled();
});

test("cancel_gives_the_focus_back_to_continue", async () => {
  await pressContinue("fake focus words");
  act(() => fireEvent.click(screen.getByRole("button", { name: "Cancel" })));
  await waitFor(() =>
    expect(
      screen.getByRole("button", { name: new RegExp(`^Continue at ${clock(14, 6)}$`) }),
    ).toHaveFocus(),
  );
  expect(box().value).toBe("fake focus words");
});

test("cancel_is_described_by_the_time_it_cancels", async () => {
  await pressContinue("fake described words");
  expect(screen.getByRole("button", { name: "Cancel" })).toHaveAccessibleDescription(
    new RegExp(`^Continues at ${clock(14, 6)}$`),
  );
});

test("a_cancel_with_no_offer_back_keeps_the_focus_for_nobody", async () => {
  await pressContinue("fake stray words");
  const allowed = limit({
    window: "fiveHour",
    usedPercent: 40,
    status: "allowed",
    resetsAt: RESET,
  });
  act(() => notePlan(KEY, { kind: "planLimits", limits: [allowed] } as never));
  act(() => fireEvent.click(screen.getByRole("button", { name: "Cancel" })));
  await waitFor(() => expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull());
  expect(screen.queryByRole("button", { name: /^Continue at/ })).toBeNull();
  act(() => notePlan(KEY, { kind: "planLimits", limits: [reached] } as never));
  const later = await screen.findByRole("button", { name: /^Continue at/ });
  expect(later).not.toHaveFocus();
});

test("an_ended_session_offers_no_continue", async () => {
  await pressContinue("fake ended words");
  push({ kind: "closed", reason: "fake end" });
  await waitFor(() => expect(continues()).toEqual([]));
  expect(screen.queryByRole("button", { name: /^Continue at/ })).toBeNull();
});
