import { afterEach, beforeEach, expect, test, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  notifySend: vi.fn(),
  windowIsFocused: vi.fn(),
  windowSetBadge: vi.fn(),
  windowSetTheme: vi.fn(),
}));

vi.mock("../../src/api", () => ({ notifySend: mocks.notifySend }));
vi.mock("../../src/ui/windowCalls", () => ({
  windowIsFocused: mocks.windowIsFocused,
  windowSetBadge: mocks.windowSetBadge,
  windowSetTheme: mocks.windowSetTheme,
}));

const MASTER = "peroun.notifications";
const STATES = ["needsYou", "finished", "failed"] as const;

const load = async () => {
  const attention = await import("../../src/workspace/attention");
  const signal = await import("../../src/workspace/toast/signal");
  const notify = await import("../../src/notify");
  const asks = vi.fn();
  signal.onNoticeAsked(asks);
  return { ...attention, ...notify, asks };
};

beforeEach(() => {
  vi.resetModules();
  localStorage.clear();
  // Every sound tick on, so each kind asks for its sound.
  localStorage.setItem("peroun.notifySounds", '{"finished":true}');
  for (const fn of Object.values(mocks)) fn.mockReset();
  mocks.notifySend.mockResolvedValue({ outcome: "sent" });
  mocks.windowIsFocused.mockResolvedValue(false);
  mocks.windowSetBadge.mockResolvedValue(undefined);
  mocks.windowSetTheme.mockResolvedValue(undefined);
});

afterEach(() => {
  vi.restoreAllMocks();
  localStorage.clear();
});

type Row = { focused: boolean; visible: boolean; inFront: boolean; sends: boolean };

const ROWS: Row[] = [
  { focused: false, visible: true, inFront: false, sends: true },
  { focused: false, visible: false, inFront: false, sends: true },
  { focused: false, visible: true, inFront: true, sends: true },
  { focused: false, visible: false, inFront: true, sends: true },
  { focused: true, visible: true, inFront: false, sends: false },
  { focused: true, visible: true, inFront: true, sends: false },
  { focused: true, visible: false, inFront: false, sends: false },
  { focused: true, visible: false, inFront: true, sends: true },
];

test("notify_rule_by_focus_visibility_and_setting", async () => {
  const { notifyAttention, setNotifyInFront, asks } = await load();
  for (const row of ROWS) {
    for (const state of STATES) {
      mocks.notifySend.mockClear();
      asks.mockClear();
      mocks.windowIsFocused.mockResolvedValue(row.focused);
      setNotifyInFront(row.inFront);
      await notifyAttention("Fake alpha", state, row.visible, "fake-key-1");
      const label = `${JSON.stringify(row)} ${state}`;
      if (row.sends) {
        expect(mocks.notifySend, label).toHaveBeenCalledTimes(1);
        expect(mocks.notifySend, label).toHaveBeenLastCalledWith(state, "Fake alpha", true);
      } else {
        expect(mocks.notifySend, label).not.toHaveBeenCalled();
      }
      const raises = row.focused && !row.visible && row.inFront;
      expect(asks, label).toHaveBeenCalledTimes(raises ? 1 : 0);
    }
  }

  localStorage.setItem(MASTER, "false");
  mocks.notifySend.mockClear();
  asks.mockClear();
  for (const row of ROWS) {
    mocks.windowIsFocused.mockResolvedValue(row.focused);
    setNotifyInFront(row.inFront);
    for (const state of STATES) {
      await notifyAttention("Fake alpha", state, row.visible, "fake-key-1");
    }
  }
  expect(mocks.notifySend).not.toHaveBeenCalled();
  expect(asks).not.toHaveBeenCalled();
});

test("in_front_setting_is_off_by_default", async () => {
  const first = await load();
  expect(first.NOTIFY_IN_FRONT_KEY).toBe("peroun.notifications.inFront");
  expect(first.notifyInFront()).toBe(false);

  first.setNotifyInFront(true);
  expect(first.notifyInFront()).toBe(true);
  expect(localStorage.getItem(first.NOTIFY_IN_FRONT_KEY)).not.toBeNull();
  vi.resetModules();
  expect((await load()).notifyInFront()).toBe(true);

  localStorage.clear();
  vi.resetModules();
  vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
    throw new Error("fake storage failure");
  });
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new Error("fake storage failure");
  });
  const blocked = await load();
  expect(blocked.notifyInFront()).toBe(false);
  expect(() => blocked.setNotifyInFront(true)).not.toThrow();
  expect(blocked.notifyInFront()).toBe(true);
  expect(() => blocked.setNotifyInFront(false)).not.toThrow();
  expect(blocked.notifyInFront()).toBe(false);
});

test("in_front_raises_a_notice_too", async () => {
  const { notifyAttention, setNotifyInFront, asks } = await load();
  setNotifyInFront(true);
  mocks.windowIsFocused.mockResolvedValue(true);
  for (const [i, state] of STATES.entries()) {
    asks.mockClear();
    mocks.notifySend.mockClear();
    await notifyAttention(`Fake bravo ${i}`, state, false, `fake-key-${i}`);
    expect(mocks.notifySend).toHaveBeenCalledTimes(1);
    expect(mocks.notifySend).toHaveBeenLastCalledWith(state, `Fake bravo ${i}`, true);
    expect(asks).toHaveBeenCalledTimes(1);
    expect(asks).toHaveBeenLastCalledWith({
      sessionKey: `fake-key-${i}`,
      title: `Fake bravo ${i}`,
      state,
    });
  }
});
