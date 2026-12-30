import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia } from "../theme/harness";
import { resetApi } from "../workspace/helpers";
import { fake, MAIN_SWITCH, notifyPreview, OTHERS_SWITCH, resetFakes } from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/agents/agentsApi", async (original) =>
  (await import("./helpers")).agentsApiMock(original),
);
vi.mock("@tauri-apps/api/event", async () => (await import("./helpers")).eventMock());

const { TerminalNotifySettings } = await import("../../src/workspace/TerminalNotifySettings");

const CONFLICT = "The file changed since it was read; review it again";

const open = async () => {
  render(<TerminalNotifySettings />);
  return screen.findByRole("checkbox", { name: MAIN_SWITCH });
};

beforeEach(() => {
  resetApi();
  resetFakes();
  installMatchMedia(false);
});

afterEach(() => cleanup());

test("the_core_reason_is_shown_and_a_failed_save_asks_again", async () => {
  fake.notifyHooksApply.mockRejectedValueOnce(CONFLICT);
  fireEvent.click(await open());
  fireEvent.click(await screen.findByRole("button", { name: "Add" }));
  expect((await screen.findByRole("alert")).textContent).toBe(CONFLICT);
  const again = await screen.findByRole("button", { name: "Review again" });
  fireEvent.click(again);
  await waitFor(() => expect(fake.notifyHooksPreview).toHaveBeenCalledTimes(2));
  fireEvent.click(await screen.findByRole("button", { name: "Add" }));
  await waitFor(() => expect(fake.notifyHooksApply).toHaveBeenCalledTimes(2));
  await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
});

test("a_refused_preview_says_why_and_falls_back_when_silent", async () => {
  fake.notifyHooksPreview.mockRejectedValueOnce(new Error("The entries are as asked already"));
  fireEvent.click(await open());
  expect((await screen.findByRole("alert")).textContent).toBe("The entries are as asked already");
  fake.notifyHooksPreview.mockRejectedValueOnce("");
  fireEvent.click(screen.getByRole("checkbox", { name: MAIN_SWITCH }));
  await waitFor(() =>
    expect(screen.getByRole("alert").textContent).toBe("Peroun could not prepare the change."),
  );
});

test("focus_moves_to_the_preview_and_back_to_the_switch", async () => {
  const main = await open();
  main.focus();
  fireEvent.click(main);
  const cancel = await screen.findByRole("button", { name: "Cancel" });
  await waitFor(() => expect(document.activeElement).toBe(cancel));
  fireEvent.click(cancel);
  expect(document.activeElement).toBe(main);
  fireEvent.click(main);
  fireEvent.click(await screen.findByRole("button", { name: "Add" }));
  await waitFor(() => expect(main).toBeChecked());
  expect(document.activeElement).toBe(main);
});

test("the_commands_line_says_a_system_dialog_follows", async () => {
  fireEvent.click(await open());
  const list = await screen.findByRole("list", { name: "Code changes" });
  expect(list.textContent).toContain(notifyPreview(true).commands[0]);
  expect(document.body.textContent).toMatch(/confirm it in a system dialog/);
});

test("the_other_switch_waits_for_its_answer", async () => {
  let done: () => void = () => {};
  fake.notifyOthersSet.mockImplementationOnce(() => new Promise<void>((r) => (done = r)));
  await open();
  const others = screen.getByRole("checkbox", { name: OTHERS_SWITCH });
  fireEvent.click(others);
  fireEvent.click(others);
  await waitFor(() => expect(fake.notifyOthersSet).toHaveBeenCalled());
  expect(fake.notifyOthersSet).toHaveBeenCalledTimes(1);
  await act(async () => done());
  await waitFor(() => expect(others).toBeChecked());
});

// A disabled button loses focus in a browser (jsdom keeps it), so a busy one stays enabled.
test("a_failed_save_keeps_focus_on_its_button", async () => {
  let fail: (e: unknown) => void = () => {};
  fake.notifyHooksApply.mockImplementationOnce(() => new Promise<void>((_, r) => (fail = r)));
  fireEvent.click(await open());
  const add = await screen.findByRole("button", { name: "Add" });
  add.focus();
  fireEvent.click(add);
  await waitFor(() => expect(fake.notifyHooksApply).toHaveBeenCalled());
  expect(add).toHaveAttribute("aria-disabled", "true");
  expect(add).toBeEnabled();
  fireEvent.click(add);
  await act(async () => fail(CONFLICT));
  const again = await screen.findByRole("button", { name: "Review again" });
  expect(again).toBe(add);
  expect(document.activeElement).toBe(again);
  expect(fake.notifyHooksApply).toHaveBeenCalledTimes(1);
});
