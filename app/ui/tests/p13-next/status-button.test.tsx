import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { StatusBar } from "../../src/StatusBar";
import { installPowerMocks } from "../p13-awake/power";
import { resetApi } from "../workspace/helpers";

const os = vi.hoisted(() => ({ name: "mac" as "mac" | "windows" | "linux" }));

vi.mock("../../src/ui/platform", () => ({ osName: () => os.name }));
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

beforeEach(() => {
  os.name = "mac";
  resetApi();
  installPowerMocks();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const noop = () => {};

test("the_button_calls_the_cycle_and_names_the_key", async () => {
  const onCycleNeedYou = vi.fn();
  const view = render(<StatusBar needYou={0} onCycleNeedYou={onCycleNeedYou} onShowAwake={noop} />);
  expect(screen.queryByRole("button", { name: /need you$/ })).toBeNull();

  view.rerender(<StatusBar needYou={2} onCycleNeedYou={onCycleNeedYou} onShowAwake={noop} />);
  const button = await screen.findByRole("button", { name: "2 need you" });
  expect(button).toHaveAttribute("title", "Show the next session that needs you (⌘⇧J)");
  act(() => {
    fireEvent.click(button);
  });
  expect(onCycleNeedYou).toHaveBeenCalledTimes(1);
  expect(onCycleNeedYou).toHaveBeenCalledWith(1);
  cleanup();

  for (const name of ["windows", "linux"] as const) {
    os.name = name;
    render(<StatusBar needYou={1} onCycleNeedYou={onCycleNeedYou} onShowAwake={noop} />);
    expect(await screen.findByRole("button", { name: "1 need you" }), name).toHaveAttribute(
      "title",
      "Show the next session that needs you (Ctrl+Shift+J)",
    );
    cleanup();
  }
});
