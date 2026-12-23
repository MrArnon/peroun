import { beforeEach, expect, test, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  isPermissionGranted: vi.fn(),
  requestPermission: vi.fn(),
  sendNotification: vi.fn(),
  isFocused: vi.fn(),
  setBadgeCount: vi.fn(),
}));

vi.mock("@tauri-apps/plugin-notification", () => ({
  isPermissionGranted: mocks.isPermissionGranted,
  requestPermission: mocks.requestPermission,
  sendNotification: mocks.sendNotification,
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    isFocused: mocks.isFocused,
    setBadgeCount: mocks.setBadgeCount,
    setTheme: vi.fn(),
  }),
}));

const SETTING = "peroun.notifications";

beforeEach(() => {
  localStorage.clear();
  for (const fn of Object.values(mocks)) fn.mockReset();
  mocks.isPermissionGranted.mockResolvedValue(true);
  mocks.requestPermission.mockResolvedValue("granted");
  mocks.sendNotification.mockReturnValue(undefined);
  mocks.isFocused.mockResolvedValue(false);
  mocks.setBadgeCount.mockResolvedValue(undefined);
});

test("notification_only_when_unfocused_and_enabled", async () => {
  const { notifyAttention } = await import("../../src/notify");

  await notifyAttention("alpha", "needsYou");
  expect(mocks.sendNotification).toHaveBeenCalledTimes(1);
  expect(mocks.sendNotification).toHaveBeenLastCalledWith({
    title: "alpha",
    body: "needs your input",
  });

  await notifyAttention("alpha", "finished");
  expect(mocks.sendNotification).toHaveBeenLastCalledWith({ title: "alpha", body: "finished" });
  await notifyAttention("alpha", "failed");
  expect(mocks.sendNotification).toHaveBeenLastCalledWith({ title: "alpha", body: "failed" });
  expect(mocks.sendNotification).toHaveBeenCalledTimes(3);

  mocks.sendNotification.mockClear();
  mocks.isFocused.mockResolvedValue(true);
  await notifyAttention("alpha", "finished");
  expect(mocks.sendNotification).not.toHaveBeenCalled();

  mocks.isFocused.mockResolvedValue(false);
  localStorage.setItem(SETTING, "false");
  await notifyAttention("alpha", "finished");
  expect(mocks.sendNotification).not.toHaveBeenCalled();
});

test("notification_requests_permission_when_not_granted", async () => {
  const { notifyAttention } = await import("../../src/notify");
  mocks.isPermissionGranted.mockResolvedValue(false);
  await notifyAttention("alpha", "finished");
  expect(mocks.requestPermission).toHaveBeenCalled();
  expect(mocks.sendNotification).toHaveBeenCalledTimes(1);

  mocks.sendNotification.mockClear();
  mocks.requestPermission.mockResolvedValue("denied");
  await notifyAttention("alpha", "finished");
  expect(mocks.sendNotification).not.toHaveBeenCalled();
});

test("notify_swallows_platform_errors", async () => {
  const { notifyAttention, setBadge } = await import("../../src/notify");
  mocks.isFocused.mockRejectedValue(new Error("no window"));
  await expect(notifyAttention("alpha", "failed")).resolves.toBeUndefined();

  mocks.isFocused.mockResolvedValue(false);
  mocks.sendNotification.mockImplementation(() => {
    throw new Error("denied by os");
  });
  await expect(notifyAttention("alpha", "failed")).resolves.toBeUndefined();

  mocks.setBadgeCount.mockRejectedValue(new Error("unsupported"));
  await expect(setBadge(2)).resolves.toBeUndefined();
});

test("set_badge_passes_count_and_clears_with_undefined", async () => {
  const { setBadge } = await import("../../src/notify");
  await setBadge(3);
  expect(mocks.setBadgeCount).toHaveBeenLastCalledWith(3);
  await setBadge(0);
  expect(mocks.setBadgeCount).toHaveBeenLastCalledWith(undefined);
});
