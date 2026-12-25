import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetApi } from "../workspace/helpers";

const notify = vi.hoisted(() => ({ sendTestNotification: vi.fn() }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/notify", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  sendTestNotification: notify.sendTestNotification,
  lastNotifyProblem: () => null,
  onNotifyProblem: () => () => {},
}));
await import("../../src/api");
const { SettingsView } = await import("../../src/workspace/SettingsView");

const BUTTON = "Send a test notification";

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

test("button_has_no_busy_attribute_at_rest_and_uses_the_dialog_style", () => {
  render(<SettingsView />);
  const button = screen.getByRole("button", { name: BUTTON });
  expect(button).not.toHaveAttribute("aria-busy");
  expect(button).toHaveClass("dialog-button");
});

test("focus_returns_to_the_button_after_the_answer", async () => {
  let resolve: (v: unknown) => void = () => {};
  notify.sendTestNotification.mockReturnValue(new Promise((r) => (resolve = r)));
  render(<SettingsView />);
  const button = screen.getByRole("button", { name: BUTTON });
  button.focus();
  fireEvent.click(button);
  expect(button).toBeDisabled();
  // Browsers drop focus to the body when the focused button is disabled; jsdom does not, and
  // will not blur a disabled element, so drop it the way a removed element does.
  const stand = document.body.appendChild(document.createElement("input"));
  stand.focus();
  stand.remove();
  expect(document.activeElement).toBe(document.body);
  await act(async () => resolve({ outcome: "sent" }));
  expect(button).toBeEnabled();
  expect(document.activeElement).toBe(button);
});

test("focus_is_left_alone_when_the_user_moved_it", async () => {
  let resolve: (v: unknown) => void = () => {};
  notify.sendTestNotification.mockReturnValue(new Promise((r) => (resolve = r)));
  render(<SettingsView />);
  const button = screen.getByRole("button", { name: BUTTON });
  const checkbox = screen.getByRole("checkbox", {
    name: "Notify me when a session needs me or finishes",
  });
  button.focus();
  fireEvent.click(button);
  checkbox.focus();
  await act(async () => resolve({ outcome: "sent" }));
  expect(document.activeElement).toBe(checkbox);
});
