import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { PlanLimit } from "../../src/agent-types";
import { ChatView } from "../../src/chat/ChatView";
import { forgetPlan, notePlan } from "../../src/chat/planSeen";
import { continues } from "../../src/workspace/continuesList";
import { clock, limit, secs } from "../p10-plan-limits/helpers";
import { listeners, mocks, resetApi } from "../workspace/helpers";

const spy = vi.hoisted(() => ({
  setContinues: vi.fn(),
  sent: vi.fn(),
  registered: [] as string[],
}));

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/workspace/continuesList", async (importOriginal) => {
  const real = await importOriginal<typeof import("../../src/workspace/continuesList")>();
  spy.setContinues.mockImplementation(real.setContinues);
  return { ...real, setContinues: spy.setContinues };
});
// The sender ChatView registers is wrapped, so each call it gets is recorded.
vi.mock("../../src/chat/limitContinue", async (importOriginal) => {
  const real = await importOriginal<typeof import("../../src/chat/limitContinue")>();
  return {
    ...real,
    registerSender: (key: string, send: (text: string) => void) => {
      spy.registered.push(key);
      return real.registerSender(key, (text: string) => {
        spy.sent(text);
        send(text);
      });
    },
  };
});

await import("../../src/api");
await import("../../src/chat/limitContinue");
await import("../../src/chat/planLimits/PlanLimits");

const START = new Date(2027, 0, 5, 13, 0, 0);
const at = (h: number, m: number, s = 0) => new Date(2027, 0, 5, h, m, s).getTime();
const RESET_1405 = secs(new Date(2027, 0, 5, 14, 5));
const CONTINUE = "Continue.";

let seq = 0;
const used: string[] = [];

const push = (sessionKey: string, event: Record<string, unknown>) =>
  act(() => {
    seq += 1;
    listeners.agentEvent?.({ sessionKey, event: event as never, ...{ seq } });
  });

const box = () => screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;

const reached = (resetsAt: number | null, over: Partial<PlanLimit> = {}): PlanLimit =>
  limit({ window: "fiveHour", usedPercent: 100, status: "reached", resetsAt, ...over });

const report = (sessionKey: string, limits: PlanLimit[]) =>
  act(() => {
    notePlan(sessionKey, { kind: "planLimits", limits } as never);
  });

const advance = (ms: number) =>
  act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });

const advanceTo = (time: number) => advance(Math.max(0, time - Date.now()));

// A chat whose turn ends on the given limits.
async function endOnLimit(sessionKey: string, limits: PlanLimit[]) {
  used.push(sessionKey);
  const view = render(<ChatView sessionKey={sessionKey} title="Fake chat" cwd="/work/alpha" />);
  push(sessionKey, {
    kind: "ready",
    agentSessionId: `fake-agent-${sessionKey}`,
    model: "fake-model",
    permissionMode: "default",
    cwd: "/work/alpha",
    mcpServers: [],
    slashCommands: [],
  });
  act(() => {
    fireEvent.change(box(), { target: { value: "the first fake prompt" } });
  });
  await act(async () => {
    fireEvent.keyDown(box(), { key: "Enter" });
  });
  report(sessionKey, limits);
  push(sessionKey, { kind: "turnEnd", isError: true, durationMs: 5 });
  await waitFor(() => expect(document.body).toHaveTextContent(/5-hour/));
  return view;
}

const continueButton = (h: number, m: number) =>
  screen.findByRole("button", { name: new RegExp(`^Continue at ${clock(h, m)}$`) });

const pending = (h: number, m: number) =>
  waitFor(() => expect(document.body).toHaveTextContent(new RegExp(`Continues at ${clock(h, m)}`)));

const lastContinues = () => spy.setContinues.mock.calls.at(-1)?.[0] as unknown[] | undefined;

async function press(text: string, h = 14, m = 6) {
  act(() => {
    fireEvent.change(box(), { target: { value: text } });
  });
  const button = await continueButton(h, m);
  act(() => {
    fireEvent.click(button);
  });
  await pending(h, m);
}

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
  spy.setContinues.mockClear();
  spy.sent.mockClear();
  spy.registered.length = 0;
});

afterEach(() => {
  cleanup();
  for (const key of used.splice(0)) forgetPlan(key);
  vi.useRealTimers();
  localStorage.clear();
  sessionStorage.clear();
});

test("a_reached_limit_offers_continue", async () => {
  await endOnLimit("k-fake-offer", [reached(RESET_1405)]);
  expect(await continueButton(14, 6)).toBeInTheDocument();
  expect(screen.queryByText(/Continues at/)).toBeNull();
  cleanup();

  await endOnLimit("k-fake-no-reset", [reached(null)]);
  await advance(50);
  expect(screen.queryByRole("button", { name: /^Continue at/ })).toBeNull();
  cleanup();

  await endOnLimit("k-fake-allowed", [
    limit({ window: "fiveHour", usedPercent: 40, status: "allowed", resetsAt: RESET_1405 }),
  ]);
  await advance(50);
  expect(screen.queryByRole("button", { name: /^Continue at/ })).toBeNull();
  expect(spy.setContinues.mock.calls.every(([list]) => (list as unknown[]).length === 0)).toBe(
    true,
  );
});

test("pressing_sends_once_at_the_time", async () => {
  await endOnLimit("k-fake-once", [reached(RESET_1405)]);
  expect(spy.registered.length, "ChatView registers its sender").toBeGreaterThan(0);
  await press("carry on with the fake task");
  expect(box().value).toBe("");
  expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
  mocks.agentPrompt.mockClear();

  await advanceTo(at(14, 5, 59));
  expect(spy.sent).not.toHaveBeenCalled();
  expect(mocks.agentPrompt).not.toHaveBeenCalled();

  await advanceTo(at(14, 6));
  expect(spy.sent).toHaveBeenCalledTimes(1);
  expect(spy.sent).toHaveBeenLastCalledWith("carry on with the fake task");
  expect(mocks.agentPrompt).toHaveBeenCalledTimes(1);
  expect(mocks.agentPrompt).toHaveBeenLastCalledWith(
    "k-fake-once",
    "carry on with the fake task",
    expect.objectContaining({ attachments: [] }),
  );

  await advance(2 * 60 * 60 * 1000);
  expect(spy.sent).toHaveBeenCalledTimes(1);
  expect(mocks.agentPrompt).toHaveBeenCalledTimes(1);
});

test("an_empty_box_sends_continue_dot", async () => {
  await endOnLimit("k-fake-empty", [reached(RESET_1405)]);
  await press("");
  await advanceTo(at(14, 6));
  expect(spy.sent).toHaveBeenCalledTimes(1);
  expect(spy.sent).toHaveBeenLastCalledWith(CONTINUE);
  expect(mocks.agentPrompt).toHaveBeenLastCalledWith(
    "k-fake-empty",
    CONTINUE,
    expect.objectContaining({ attachments: [] }),
  );
});

test("cancel_puts_the_text_back", async () => {
  await endOnLimit("k-fake-cancel", [reached(RESET_1405)]);
  await press("words to keep");
  expect(box().value).toBe("");

  act(() => {
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  });
  await waitFor(() => expect(box().value).toBe("words to keep"));
  expect(screen.queryByText(/Continues at/)).toBeNull();
  expect(lastContinues()).toEqual([]);

  mocks.agentPrompt.mockClear();
  await advanceTo(at(14, 10));
  expect(spy.sent).not.toHaveBeenCalled();
  expect(mocks.agentPrompt).not.toHaveBeenCalled();
});

test("a_new_reset_moves_it_once", async () => {
  await endOnLimit("k-fake-move", [reached(RESET_1405)]);
  await press("moved fake words");

  report("k-fake-move", [reached(secs(new Date(2027, 0, 5, 14, 35)))]);
  await pending(14, 36);
  expect(lastContinues()).toEqual([expect.objectContaining({ at: at(14, 36) })]);

  report("k-fake-move", [reached(secs(new Date(2027, 0, 5, 15, 5)))]);
  await advance(50);
  await pending(14, 36);
  expect(document.body).not.toHaveTextContent(new RegExp(`Continues at ${clock(15, 6)}`));

  mocks.agentPrompt.mockClear();
  await advanceTo(at(14, 30));
  expect(spy.sent).not.toHaveBeenCalled();
  await advanceTo(at(14, 36));
  expect(spy.sent).toHaveBeenCalledTimes(1);
  expect(spy.sent).toHaveBeenLastCalledWith("moved fake words");
  await advanceTo(at(15, 30));
  expect(spy.sent).toHaveBeenCalledTimes(1);
  expect(mocks.agentPrompt).toHaveBeenCalledTimes(1);
});

test("closing_the_tab_drops_it", async () => {
  const view = await endOnLimit("k-fake-close", [reached(RESET_1405)]);
  await press("never sent, the tab closed");
  mocks.agentPrompt.mockClear();
  view.unmount();

  await advanceTo(at(14, 7));
  expect(spy.sent).not.toHaveBeenCalled();
  expect(mocks.agentPrompt).not.toHaveBeenCalled();
  expect(lastContinues()).toEqual([]);
  expect(continues()).toEqual([]);
});

test("continues_are_listed_then_cleared", async () => {
  await endOnLimit("k-fake-listed", [reached(RESET_1405)]);
  await press("listed fake words");

  const list = lastContinues();
  expect(list).toHaveLength(1);
  const entry = list?.[0] as Record<string, unknown>;
  expect(entry).toMatchObject({ kind: "chat", state: "continue", at: at(14, 6) });
  expect(["k-fake-listed", "fake-agent-k-fake-listed"]).toContain(entry.key);
  expect(continues()).toHaveLength(1);

  await advanceTo(at(14, 6));
  expect(spy.sent).toHaveBeenCalledTimes(1);
  expect(lastContinues()).toEqual([]);
  expect(continues()).toEqual([]);
});
