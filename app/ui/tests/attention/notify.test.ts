import { beforeEach, expect, test, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  notifySend: vi.fn(),
  isFocused: vi.fn(),
  setBadgeCount: vi.fn(),
}));

vi.mock("../../src/api", () => ({ notifySend: mocks.notifySend }));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (command: string, args: { value?: number }) =>
    command === "plugin:window|is_focused"
      ? mocks.isFocused()
      : command === "plugin:window|set_badge_count"
        ? mocks.setBadgeCount(args.value)
        : Promise.resolve(undefined),
}));

const SETTING = "peroun.notifications";

const load = () => import("../../src/notify");

beforeEach(() => {
  vi.resetModules();
  localStorage.clear();
  // Every sound tick on, so each kind asks for its sound.
  localStorage.setItem("peroun.notifySounds", '{"finished":true}');
  for (const fn of Object.values(mocks)) fn.mockReset();
  mocks.notifySend.mockResolvedValue({ outcome: "sent" });
  mocks.isFocused.mockResolvedValue(false);
  mocks.setBadgeCount.mockResolvedValue(undefined);
});

test("sends_when_unfocused_or_hidden", async () => {
  const { notifyAttention } = await load();

  mocks.isFocused.mockResolvedValue(true);
  await notifyAttention("alpha", "needsYou", false, "k-fake");
  expect(mocks.notifySend).not.toHaveBeenCalled();

  mocks.isFocused.mockResolvedValue(false);
  await notifyAttention("alpha", "finished", true, "k-fake");
  expect(mocks.notifySend).toHaveBeenCalledTimes(1);
  expect(mocks.notifySend).toHaveBeenLastCalledWith("finished", "alpha", true);

  await notifyAttention("alpha", "failed", false, "k-fake");
  expect(mocks.notifySend).toHaveBeenCalledTimes(2);
  expect(mocks.notifySend).toHaveBeenLastCalledWith("failed", "alpha", true);

  mocks.isFocused.mockResolvedValue(true);
  await notifyAttention("alpha", "finished", true, "k-fake");
  expect(mocks.notifySend).toHaveBeenCalledTimes(2);
});

test("setting_off_sends_nothing", async () => {
  const { notifyAttention } = await load();
  localStorage.setItem(SETTING, "false");
  for (const focused of [true, false]) {
    mocks.isFocused.mockResolvedValue(focused);
    for (const visible of [true, false]) {
      await notifyAttention("alpha", "needsYou", visible, "k-fake");
      await notifyAttention("alpha", "finished", visible, "k-fake");
      await notifyAttention("alpha", "failed", visible, "k-fake");
    }
  }
  expect(mocks.notifySend).not.toHaveBeenCalled();
});

test("focus_check_failure_counts_as_not_focused", async () => {
  const { notifyAttention } = await load();
  mocks.isFocused.mockRejectedValue(new Error("no window"));
  await expect(notifyAttention("alpha", "failed", true, "k-fake")).resolves.toBeUndefined();
  expect(mocks.notifySend).toHaveBeenCalledTimes(1);
  expect(mocks.notifySend).toHaveBeenLastCalledWith("failed", "alpha", true);
});

test("failure_is_recorded_not_thrown", async () => {
  const { notifyAttention, lastNotifyProblem, onNotifyProblem } = await load();
  expect(lastNotifyProblem()).toBeNull();
  const listener = vi.fn();
  const stop = onNotifyProblem(listener);

  mocks.notifySend.mockResolvedValue({ outcome: "failed", reason: "noService" });
  await expect(notifyAttention("alpha", "needsYou", false, "k-fake")).resolves.toBeUndefined();
  const first = lastNotifyProblem();
  expect(first).toEqual({ outcome: "failed", reason: "noService", at: expect.any(Number) });
  expect(Number.isFinite(first?.at)).toBe(true);
  expect(listener).toHaveBeenLastCalledWith(
    expect.objectContaining({ outcome: "failed", reason: "noService", at: expect.any(Number) }),
  );

  mocks.notifySend.mockRejectedValue(new Error("ipc down"));
  await expect(notifyAttention("alpha", "finished", false, "k-fake")).resolves.toBeUndefined();
  expect(lastNotifyProblem()).toEqual({
    outcome: "failed",
    reason: "unavailable",
    at: expect.any(Number),
  });
  expect(listener).toHaveBeenLastCalledWith(
    expect.objectContaining({ outcome: "failed", reason: "unavailable" }),
  );
  expect(JSON.stringify(lastNotifyProblem())).not.toContain("ipc down");

  mocks.notifySend.mockResolvedValue({ outcome: "sent" });
  await notifyAttention("alpha", "finished", false, "k-fake");
  expect(lastNotifyProblem()).toBeNull();
  expect(listener).toHaveBeenLastCalledWith(null);

  stop();
  const calls = listener.mock.calls.length;
  mocks.notifySend.mockResolvedValue({ outcome: "blocked" });
  await notifyAttention("alpha", "failed", false, "k-fake");
  expect(listener).toHaveBeenCalledTimes(calls);
});

test("blocked_is_recorded", async () => {
  const { notifyAttention, lastNotifyProblem } = await load();
  mocks.notifySend.mockResolvedValue({ outcome: "blocked" });
  await expect(notifyAttention("alpha", "needsYou", false, "k-fake")).resolves.toBeUndefined();
  expect(lastNotifyProblem()).toMatchObject({ outcome: "blocked", at: expect.any(Number) });
});

test("test_notification_ignores_setting_and_focus", async () => {
  const { notifyAttention, sendTestNotification, lastNotifyProblem, onNotifyProblem } =
    await load();

  mocks.notifySend.mockResolvedValue({ outcome: "blocked" });
  await notifyAttention("alpha", "needsYou", false, "k-fake");
  const problem = lastNotifyProblem();
  expect(problem).toMatchObject({ outcome: "blocked" });

  localStorage.setItem(SETTING, "false");
  mocks.isFocused.mockResolvedValue(true);
  mocks.notifySend.mockReset();
  const listener = vi.fn();
  onNotifyProblem(listener);
  const before = listener.mock.calls.length;

  mocks.notifySend.mockResolvedValue({ outcome: "sent" });
  await expect(sendTestNotification({ delayS: 0 })).resolves.toEqual({
    outcome: "sent",
    inFront: true,
  });
  expect(mocks.notifySend).toHaveBeenCalledTimes(1);
  expect(mocks.notifySend).toHaveBeenLastCalledWith("test", "", true);
  expect(lastNotifyProblem()).toEqual(problem);

  mocks.notifySend.mockResolvedValue({ outcome: "failed", reason: "refused" });
  await expect(sendTestNotification({ delayS: 0 })).resolves.toEqual({
    outcome: "failed",
    reason: "refused",
    inFront: true,
  });
  expect(lastNotifyProblem()).toEqual(problem);

  mocks.notifySend.mockRejectedValue(new Error("ipc down"));
  await expect(sendTestNotification({ delayS: 0 })).resolves.toEqual({
    outcome: "failed",
    reason: "unavailable",
    inFront: true,
  });
  expect(mocks.notifySend).toHaveBeenCalledTimes(3);
  expect(lastNotifyProblem()).toEqual(problem);
  expect(listener).toHaveBeenCalledTimes(before);
});

test("set_badge_passes_count_and_clears_with_undefined", async () => {
  const { setBadge } = await import("../../src/notify");
  await setBadge(3);
  expect(mocks.setBadgeCount).toHaveBeenLastCalledWith(3);
  await setBadge(0);
  expect(mocks.setBadgeCount).toHaveBeenLastCalledWith(undefined);
});
