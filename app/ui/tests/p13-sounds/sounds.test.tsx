import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
await import("../../src/api");

const GROUP = "Play a sound";
const TICKS = ["Needs you", "Finished", "Failed"] as const;
const NOTE = /^Where the system supports it\.?$/;
const MASTER_KEY = "peroun.notifications";
const SOUNDS_KEY = "peroun.notifySounds";
const MASTER = "Notify me when a session needs me or finishes";

const renderSettings = async () => {
  const mod = (await import("../../src/workspace/SettingsView")) as unknown as Record<
    string,
    ComponentType | undefined
  >;
  const SettingsView = mod.SettingsView ?? mod.default;
  if (!SettingsView) throw new Error("SettingsView is not exported");
  return render(<SettingsView />);
};

const group = () => screen.getByRole("group", { name: GROUP });
const tick = (name: (typeof TICKS)[number]) =>
  within(group()).getByRole("checkbox", { name }) as HTMLInputElement;

beforeEach(() => {
  resetApi();
  localStorage.clear();
  localStorage.setItem("peroun.settingsFolded", "[]");
  mocks.notifySend = vi.fn().mockResolvedValue({ outcome: "sent" });
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

test("the_ticks_are_a_named_group", async () => {
  await renderSettings();
  const box = group();
  expect(box.tagName).toBe("FIELDSET");
  expect(within(box).getAllByRole("checkbox")).toHaveLength(3);
  for (const name of TICKS) expect(within(box).getByRole("checkbox", { name })).toBeInTheDocument();
  const heading = screen.getByRole("heading", { name: "Notifications", level: 3 });
  const body = document.getElementById(
    within(heading).getByRole("button").getAttribute("aria-controls") ?? "",
  );
  expect(body?.contains(box), "the group sits in Notifications").toBe(true);
});

test("defaults", async () => {
  await renderSettings();
  expect(tick("Needs you").checked).toBe(true);
  expect(tick("Finished").checked).toBe(false);
  expect(tick("Failed").checked).toBe(true);
});

test("a_tick_writes_its_key", async () => {
  await renderSettings();
  const before = localStorage.getItem(SOUNDS_KEY);
  act(() => {
    fireEvent.click(tick("Finished"));
  });
  expect(tick("Finished").checked).toBe(true);
  const after = localStorage.getItem(SOUNDS_KEY);
  expect(after).not.toBeNull();
  expect(after).not.toBe(before);

  act(() => {
    fireEvent.click(tick("Needs you"));
  });
  expect(localStorage.getItem(SOUNDS_KEY)).not.toBe(after);
  cleanup();

  await renderSettings();
  expect(tick("Needs you").checked).toBe(false);
  expect(tick("Finished").checked).toBe(true);
  expect(tick("Failed").checked).toBe(true);
});

test("disabled_while_notifications_are_off", async () => {
  localStorage.setItem(MASTER_KEY, "false");
  await renderSettings();
  for (const name of TICKS) expect(tick(name), name).toBeDisabled();

  act(() => {
    fireEvent.click(screen.getByRole("checkbox", { name: MASTER }));
  });
  for (const name of TICKS) expect(tick(name), name).toBeEnabled();

  act(() => {
    fireEvent.click(screen.getByRole("checkbox", { name: MASTER }));
  });
  for (const name of TICKS) expect(tick(name), name).toBeDisabled();
});

test("the_sound_follows_the_tick", async () => {
  const { notifyAttention } = await import("../../src/notify");
  await renderSettings();
  const sent = mocks.notifySend;

  await notifyAttention("Fake alpha", "finished", false, "fake-sound-1");
  expect(sent).toHaveBeenCalledTimes(1);
  expect(sent.mock.calls[0]?.slice(0, 3)).toEqual(["finished", "Fake alpha", false]);

  await notifyAttention("Fake bravo", "needsYou", false, "fake-sound-2");
  await notifyAttention("Fake gamma", "failed", false, "fake-sound-3");
  expect(sent.mock.calls[1]?.slice(0, 3)).toEqual(["needsYou", "Fake bravo", true]);
  expect(sent.mock.calls[2]?.slice(0, 3)).toEqual(["failed", "Fake gamma", true]);

  act(() => {
    fireEvent.click(tick("Finished"));
  });
  sent.mockClear();
  await notifyAttention("Fake delta", "finished", false, "fake-sound-4");
  expect(sent).toHaveBeenCalledTimes(1);
  expect(sent.mock.calls[0]?.slice(0, 3)).toEqual(["finished", "Fake delta", true]);

  act(() => {
    fireEvent.click(tick("Failed"));
  });
  sent.mockClear();
  await notifyAttention("Fake echo", "failed", false, "fake-sound-5");
  expect(sent.mock.calls[0]?.slice(0, 3)).toEqual(["failed", "Fake echo", false]);
});

test("the_note_is_shown", async () => {
  await renderSettings();
  const note = screen.getByText(NOTE);
  expect(note).toBeVisible();
  const heading = screen.getByRole("heading", { name: "Notifications", level: 3 });
  const body = document.getElementById(
    within(heading).getByRole("button").getAttribute("aria-controls") ?? "",
  );
  expect(body?.contains(note), "the note sits in Notifications").toBe(true);
});
