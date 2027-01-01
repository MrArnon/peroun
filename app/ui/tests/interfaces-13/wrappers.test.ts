import { afterEach, expect, test, vi } from "vitest";

const tauri = vi.hoisted(() => ({ invoke: vi.fn(), listen: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: tauri.listen }));

afterEach(() => vi.clearAllMocks());

type Wrapper = (...args: unknown[]) => Promise<unknown>;

const wrapper = async (name: string): Promise<Wrapper> => {
  const api = (await import("../../src/api")) as unknown as Record<string, unknown>;
  if (typeof api[name] !== "function") throw new Error(`api does not export ${name}`);
  return api[name] as Wrapper;
};

async function invoked(name: string, args: unknown[], answer: unknown = null) {
  const run = await wrapper(name);
  tauri.invoke.mockReset().mockResolvedValue(answer);
  const result = await run(...args);
  expect(tauri.invoke, name).toHaveBeenCalledTimes(1);
  const [command, payload] = tauri.invoke.mock.calls[0] as [string, unknown];
  return { command, payload, result };
}

const sendsNothing = (payload: unknown) =>
  payload === undefined || JSON.stringify(payload) === "{}";

const REPORT = {
  sessions: [
    { key: "fake-agent-1", name: "Fake one", kind: "chat", state: "working", at: null },
    { key: "pty-fake-1", name: "Fake build", kind: "terminal", state: "working", at: null },
    { key: "fake-agent-2", name: "Fake two", kind: "chat", state: "continue", at: 1_800_000_000 },
  ],
  keepAwake: true,
  displaySleep: false,
  quitGuard: true,
};

test("the_wrappers_call_their_commands", async () => {
  let call = await invoked("activityReport", [REPORT]);
  expect(call.command).toBe("activity_report");
  expect(call.payload).toStrictEqual({ report: REPORT });

  const view = { held: true, working: 2, note: null };
  call = await invoked("powerState", [], view);
  expect(call.command).toBe("power_state");
  expect(sendsNothing(call.payload)).toBe(true);
  expect(call.result).toStrictEqual(view);

  const status = {
    state: "tooOld",
    path: "/fake/bin/node",
    version: "20.11.1",
    major: 20,
    endOfLife: "2026-04-30",
    searched: ["/fake/bin"],
  };
  for (const recheck of [false, true]) {
    call = await invoked("nodeStatus", [recheck], status);
    expect(call.command).toBe("node_status");
    expect(call.payload).toStrictEqual({ recheck });
    expect(call.result).toStrictEqual(status);
  }

  call = await invoked("interruptedList", [], []);
  expect(call.command).toBe("interrupted_list");
  expect(sendsNothing(call.payload)).toBe(true);
  expect(call.result).toStrictEqual([]);

  call = await invoked("interruptedDismiss", ["claude-code", "/fake/dir", "fake-session-1"]);
  expect(call.command).toBe("interrupted_dismiss");
  expect(call.payload).toStrictEqual({
    agentId: "claude-code",
    folder: "/fake/dir",
    agentSessionId: "fake-session-1",
  });

  for (const sound of [true, false]) {
    call = await invoked("notifySend", ["finished", "Fake title", sound], { outcome: "sent" });
    expect(call.command).toBe("notify_send");
    expect(call.payload).toStrictEqual({ kind: "finished", title: "Fake title", sound });
  }

  call = await invoked("accountSignInUrl", ["login-fake-1"], "https://example.invalid/fake");
  expect(call.command).toBe("account_sign_in_url");
  expect(call.payload).toStrictEqual({ loginId: "login-fake-1" });
  expect(call.result).toBe("https://example.invalid/fake");
});

test("the_wrappers_call_their_commands: the power event", async () => {
  const api = (await import("../../src/api")) as unknown as Record<string, unknown>;
  const onPowerState = api.onPowerState as (cb: (v: unknown) => void) => () => void;
  expect(typeof onPowerState).toBe("function");
  let handler: ((e: unknown) => void) | null = null;
  const unlisten = vi.fn();
  tauri.listen.mockReset().mockImplementation((_name: string, cb: (e: unknown) => void) => {
    handler = cb;
    return Promise.resolve(unlisten);
  });
  const heard = vi.fn();
  const stop = onPowerState(heard);
  expect(typeof stop).toBe("function");
  expect(tauri.listen).toHaveBeenCalledTimes(1);
  expect(tauri.listen.mock.calls[0]?.[0]).toBe("power://state");
  await Promise.resolve();
  const view = { held: false, working: 0, note: "fake note" };
  (handler as ((e: unknown) => void) | null)?.({ event: "power://state", id: 1, payload: view });
  expect(heard).toHaveBeenCalledWith(view);
  stop();
  await vi.waitFor(() => expect(unlisten).toHaveBeenCalledTimes(1));
});
