import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ComponentType, JSX } from "react";
import { afterEach, beforeEach, expect, type Mock, test, vi } from "vitest";
import type { NoticeAsk, ShownAsk } from "../../src/workspace/toast/signal";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks } from "../workspace/helpers";

const win = vi.hoisted(() => ({
  windowIsFocused: vi.fn(),
  windowSetBadge: vi.fn(),
  windowSetTheme: vi.fn(),
}));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/ui/windowCalls", () => win);

const BUTTON = "Send a test notification";
const MASTER = "Notify me when a session needs me or finishes";
const IN_FRONT = "Also notify while Peroun is in front";
const LIST_LINE =
  "Peroun was in front, so macOS may have put it in the notification list without a banner.";
const COUNTING = /^Sending in (\d)(…|\.\.\.)$/;

const SYSTEMS = {
  windows: ["Win32", "Mozilla/5.0 (Windows NT 10.0; Win64; x64; Fake)"],
  mac: ["MacIntel", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7; Fake)"],
  linux: ["Linux x86_64", "Mozilla/5.0 (X11; Linux x86_64; Fake)"],
} as const;

type Mounted = { asks: Mock<(n: NoticeAsk) => void> };

const mount = async (os: keyof typeof SYSTEMS = "linux"): Promise<Mounted> => {
  const [platform, agent] = SYSTEMS[os];
  vi.spyOn(navigator, "platform", "get").mockReturnValue(platform);
  vi.spyOn(navigator, "userAgent", "get").mockReturnValue(agent);
  vi.resetModules();
  await import("../../src/api");
  mocks.notifySend = vi.fn().mockResolvedValue({ outcome: "sent" });
  const signal = await import("../../src/workspace/toast/signal");
  const asks = vi.fn<(n: NoticeAsk) => void>();
  signal.onNoticeAsked(asks);
  const mod = (await import("../../src/workspace/SettingsView")) as unknown as Record<
    string,
    ComponentType | undefined
  >;
  const SettingsView = mod.SettingsView ?? mod.default;
  if (!SettingsView) throw new Error("SettingsView is not exported");
  render(<SettingsView />);
  return { asks };
};

const advance = (ms: number) =>
  act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });

const press = async (name: string | RegExp) => {
  const button = screen.getByRole("button", { name });
  await act(async () => {
    fireEvent.click(button);
  });
  await advance(0);
};

const counting = () =>
  screen
    .queryAllByRole("button")
    .flatMap((b) => [b.textContent ?? "", b.getAttribute("aria-label") ?? ""])
    .map((t) => COUNTING.exec(t.replace(/\s+/g, " ").trim())?.[1])
    .filter((n): n is string => n !== undefined);

const resultText = () =>
  screen
    .queryAllByRole("status")
    .map((s) => (s.textContent ?? "").replace(/\s+/g, " ").trim())
    .filter((t) => t !== "")
    .join(" | ");

beforeEach(() => {
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  for (const fn of Object.values(win)) fn.mockReset();
  win.windowIsFocused.mockResolvedValue(true);
  win.windowSetBadge.mockResolvedValue(undefined);
  win.windowSetTheme.mockResolvedValue(undefined);
  vi.useFakeTimers();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
  localStorage.clear();
});

test("test_waits_with_a_countdown", async () => {
  await mount();
  await press(BUTTON);
  expect(counting()).toEqual(["5"]);
  for (const left of ["4", "3", "2", "1"]) {
    await advance(1_000);
    expect(counting()).toEqual([left]);
    expect(mocks.notifySend).not.toHaveBeenCalled();
  }
  await advance(999);
  expect(mocks.notifySend).not.toHaveBeenCalled();
  await advance(1);
  await advance(0);
  expect(mocks.notifySend).toHaveBeenCalledTimes(1);
  expect(mocks.notifySend).toHaveBeenLastCalledWith("test", "", true);
  expect(counting()).toEqual([]);
  expect(resultText()).toMatch(/Sent\./);
});

test("test_cancel_sends_nothing", async () => {
  await mount();
  const before = screen.queryAllByRole("button", { name: "Cancel" });
  await press(BUTTON);
  await advance(2_000);
  expect(counting()).toEqual(["3"]);
  const cancel = screen
    .getAllByRole("button", { name: "Cancel" })
    .filter((b) => !before.includes(b));
  expect(cancel).toHaveLength(1);
  await act(async () => {
    fireEvent.click(cancel[0]);
  });
  await advance(10_000);
  expect(mocks.notifySend).not.toHaveBeenCalled();
  expect(counting()).toEqual([]);
  expect(screen.getByRole("button", { name: BUTTON })).toBeEnabled();
  expect(resultText()).not.toMatch(/Sent\.|Handed to the system/);
});

test("test_sends_at_once_with_the_in_front_setting", async () => {
  const { asks } = await mount();
  const master = screen.getByRole("checkbox", { name: MASTER });
  const inFront = screen.getByRole("checkbox", { name: IN_FRONT });
  expect(master).toBeChecked();
  expect(inFront).not.toBeChecked();
  expect(inFront).toBeEnabled();
  await act(async () => {
    fireEvent.click(master);
  });
  expect(inFront).toBeDisabled();
  await act(async () => {
    fireEvent.click(master);
  });
  expect(inFront).toBeEnabled();
  await act(async () => {
    fireEvent.click(inFront);
  });
  expect(inFront).toBeChecked();

  await press(BUTTON);
  expect(counting()).toEqual([]);
  expect(mocks.notifySend).toHaveBeenCalledTimes(1);
  expect(mocks.notifySend).toHaveBeenLastCalledWith("test", "", true);
  expect(asks).toHaveBeenCalledTimes(1);
  const raised = asks.mock.calls[0][0];
  expect(raised.sessionKey).toBe("");

  cleanup();
  const NoticeSlot = (await import("../../src/workspace/toast/NoticeSlot")).default as (props: {
    asks: ShownAsk[];
    onShow: (sessionKey: string) => void;
  }) => JSX.Element | null;
  const onShow = vi.fn();
  render(<NoticeSlot asks={[{ ...raised, seq: 1 }]} onShow={onShow} />);
  expect(screen.getAllByRole("status").length).toBeGreaterThan(0);
  expect((document.body.textContent ?? "").trim()).not.toBe("");
  expect(screen.queryAllByRole("button", { name: /^Show\b/ })).toHaveLength(0);
});

const sendAfterCountdown = async () => {
  await press(BUTTON);
  await advance(5_000);
  await advance(0);
  expect(mocks.notifySend).toHaveBeenCalledTimes(1);
  return resultText();
};

test("macos_result_line_explains_the_list", async () => {
  await mount("mac");
  let text = await sendAfterCountdown();
  expect(text).toContain("Handed to the system");
  expect(text).toContain(LIST_LINE);
  cleanup();
  vi.restoreAllMocks();

  win.windowIsFocused.mockResolvedValue(false);
  await mount("mac");
  text = await sendAfterCountdown();
  expect(text).toContain("Handed to the system");
  expect(text).not.toContain(LIST_LINE);
  cleanup();
  vi.restoreAllMocks();

  for (const os of ["windows", "linux"] as const) {
    win.windowIsFocused.mockResolvedValue(true);
    await mount(os);
    text = await sendAfterCountdown();
    expect(text, os).toMatch(/Sent\./);
    expect(text, os).not.toContain("Handed to the system");
    expect(text, os).not.toContain(LIST_LINE);
    cleanup();
    vi.restoreAllMocks();
  }
});
