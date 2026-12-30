import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetApi } from "../workspace/helpers";
import { fake, MAIN_SWITCH, OTHERS_SWITCH, resetFakes, SETTINGS_PATH } from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/agents/agentsApi", async (original) =>
  (await import("./helpers")).agentsApiMock(original),
);
vi.mock("@tauri-apps/api/event", async () => (await import("./helpers")).eventMock());
vi.mock("@tauri-apps/api/core", async (original) => ({
  ...(await original<object>()),
  invoke: vi.fn().mockResolvedValue(undefined),
}));
await import("../../src/api");

vi.setConfig({ testTimeout: 20_000 });

const renderSettings = async () => {
  const mod = (await import("../../src/workspace/SettingsView")) as unknown as Record<
    string,
    ComponentType | undefined
  >;
  const SettingsView = mod.SettingsView ?? mod.default;
  if (!SettingsView) throw new Error("SettingsView is not exported");
  return render(<SettingsView />);
};

const control = (name: string): HTMLElement | null =>
  screen.queryByRole("checkbox", { name }) ?? screen.queryByRole("switch", { name });

const findControl = async (name: string): Promise<HTMLElement> => {
  let found: HTMLElement | null = null;
  await waitFor(() => {
    found = control(name);
    expect(found, `${name} is shown`).not.toBeNull();
  });
  return found as unknown as HTMLElement;
};

// Buttons the preview adds, told apart from any already in the view.
const added = (before: Set<HTMLElement>, name: string | RegExp) =>
  screen.queryAllByRole("button", { name }).filter((b) => !before.has(b));

const findAdded = async (before: Set<HTMLElement>, name: string | RegExp) => {
  let found: HTMLElement[] = [];
  await waitFor(() => {
    found = added(before, name);
    expect(found, `a ${String(name)} button`).toHaveLength(1);
  });
  return found[0];
};

const buttons = () => new Set(screen.queryAllByRole("button"));

// "The same way" as turning on: the confirm reads Add, or Remove for a removal.
const CONFIRM_OFF = /^(Remove|Add)$/;

const pageText = () => (document.body.textContent ?? "").replace(/\s+/g, " ");

const settle = () =>
  act(async () => {
    await new Promise((r) => setTimeout(r, 50));
  });

const ENTRY_WAITING = /peroun-notify\\?"?\s+waiting/;
const ENTRY_FINISHED = /peroun-notify\\?"?\s+finished/;

// The smallest block around the confirm button that holds the entries: the preview.
const previewAround = (confirm: HTMLElement): string => {
  let el: HTMLElement | null = confirm;
  while (el && !ENTRY_WAITING.test((el.textContent ?? "").replace(/\s+/g, " "))) {
    el = el.parentElement;
  }
  expect(el, "the entries are shown with the confirm button").not.toBeNull();
  return ((el as HTMLElement).textContent ?? "").replace(/\s+/g, " ");
};

const showsEntries = (confirm: HTMLElement) => {
  const text = previewAround(confirm);
  expect(text).toMatch(ENTRY_WAITING);
  expect(text).toMatch(ENTRY_FINISHED);
  expect(text).toContain("settings.json");
  expect(text).toMatch(/backup/i);
};

beforeEach(() => {
  resetApi();
  resetFakes();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

test("the_switch_shows_the_entries_and_asks", async () => {
  await renderSettings();
  const main = await findControl(MAIN_SWITCH);
  await waitFor(() => expect(fake.notifyHooksState).toHaveBeenCalled());
  expect(main).not.toBeChecked();
  expect(fake.notifyHooksPreview).not.toHaveBeenCalled();

  let before = buttons();
  fireEvent.click(main);
  await waitFor(() => expect(fake.notifyHooksPreview).toHaveBeenCalledWith(true));
  expect(fake.notifyHooksPreview).toHaveBeenCalledTimes(1);
  const cancel = await findAdded(before, "Cancel");
  showsEntries(await findAdded(before, "Add"));
  expect(fake.notifyHooksApply).not.toHaveBeenCalled();

  fireEvent.click(cancel);
  await waitFor(() => expect(added(before, "Add")).toHaveLength(0));
  await settle();
  expect(fake.notifyHooksApply).not.toHaveBeenCalled();
  expect(await findControl(MAIN_SWITCH)).not.toBeChecked();
  expect(pageText()).not.toMatch(ENTRY_WAITING);

  before = buttons();
  fireEvent.click(await findControl(MAIN_SWITCH));
  await waitFor(() => expect(fake.notifyHooksPreview).toHaveBeenCalledTimes(2));
  expect(fake.notifyHooksPreview).toHaveBeenLastCalledWith(true);
  fireEvent.click(await findAdded(before, "Add"));
  await waitFor(() => expect(fake.notifyHooksApply).toHaveBeenCalledTimes(1));
  expect(fake.notifyHooksApply).toHaveBeenCalledWith("fake-notify-preview-on");
  await waitFor(() => expect(control(MAIN_SWITCH)).toBeChecked());
  await waitFor(() => expect(added(before, "Add")).toHaveLength(0));
  expect(fake.notifyOthersSet).not.toHaveBeenCalled();

  cleanup();
  fake.notifyHooksState.mockClear().mockResolvedValue({ on: true, others: false });
  await renderSettings();
  await waitFor(() => expect(fake.notifyHooksState).toHaveBeenCalledTimes(1));
  await waitFor(() => expect(control(MAIN_SWITCH)).toBeChecked());

  cleanup();
  fake.notifyHooksState.mockClear().mockResolvedValue({ on: false, others: false });
  await renderSettings();
  await waitFor(() => expect(fake.notifyHooksState).toHaveBeenCalledTimes(1));
  await settle();
  expect(await findControl(MAIN_SWITCH)).not.toBeChecked();
});

test("off_removes_them", async () => {
  fake.notifyHooksState.mockResolvedValue({ on: true, others: false });
  await renderSettings();
  await waitFor(() => expect(control(MAIN_SWITCH)).toBeChecked());

  let before = buttons();
  fireEvent.click(await findControl(MAIN_SWITCH));
  await waitFor(() => expect(fake.notifyHooksPreview).toHaveBeenCalledWith(false));
  const cancel = await findAdded(before, "Cancel");
  showsEntries(await findAdded(before, CONFIRM_OFF));
  expect(fake.notifyHooksApply).not.toHaveBeenCalled();

  fireEvent.click(cancel);
  await waitFor(() => expect(added(before, CONFIRM_OFF)).toHaveLength(0));
  await settle();
  expect(fake.notifyHooksApply).not.toHaveBeenCalled();
  expect(await findControl(MAIN_SWITCH)).toBeChecked();

  before = buttons();
  fireEvent.click(await findControl(MAIN_SWITCH));
  await waitFor(() => expect(fake.notifyHooksPreview).toHaveBeenCalledTimes(2));
  expect(fake.notifyHooksPreview).toHaveBeenLastCalledWith(false);
  fireEvent.click(await findAdded(before, CONFIRM_OFF));
  await waitFor(() => expect(fake.notifyHooksApply).toHaveBeenCalledTimes(1));
  expect(fake.notifyHooksApply).toHaveBeenCalledWith("fake-notify-preview-off");
  await waitFor(() => expect(control(MAIN_SWITCH)).not.toBeChecked());
  expect(fake.notifyHooksPreview.mock.calls.some(([on]) => on === true)).toBe(false);
});

test("the_other_terminals_switch", async () => {
  fake.notifyHooksState.mockResolvedValue({ on: true, others: true });
  await renderSettings();
  const main = await findControl(MAIN_SWITCH);
  const others = await findControl(OTHERS_SWITCH);
  await waitFor(() => expect(others).toBeChecked());
  expect(
    main.compareDocumentPosition(others) & Node.DOCUMENT_POSITION_FOLLOWING,
    "the second switch is under the first",
  ).toBeTruthy();

  fireEvent.click(others);
  await waitFor(() => expect(fake.notifyOthersSet).toHaveBeenCalledWith(false));
  await waitFor(() => expect(control(OTHERS_SWITCH)).not.toBeChecked());
  fireEvent.click(await findControl(OTHERS_SWITCH));
  await waitFor(() => expect(fake.notifyOthersSet).toHaveBeenLastCalledWith(true));
  await waitFor(() => expect(control(OTHERS_SWITCH)).toBeChecked());
  expect(fake.notifyOthersSet).toHaveBeenCalledTimes(2);
  expect(fake.notifyHooksPreview).not.toHaveBeenCalled();
  expect(fake.notifyHooksApply).not.toHaveBeenCalled();
  expect(control(MAIN_SWITCH)).toBeChecked();

  cleanup();
  fake.notifyHooksState.mockClear().mockResolvedValue({ on: true, others: false });
  await renderSettings();
  await waitFor(() => expect(fake.notifyHooksState).toHaveBeenCalledTimes(1));
  await settle();
  expect(await findControl(OTHERS_SWITCH)).not.toBeChecked();
  expect(pageText()).not.toContain(SETTINGS_PATH);
});
