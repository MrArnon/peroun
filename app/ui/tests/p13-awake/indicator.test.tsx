import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { StatusBar } from "../../src/StatusBar";
import { resetApi } from "../workspace/helpers";
import { installPowerMocks, power } from "./power";

vi.mock("../../src/ui/platform", () => ({ osName: () => "mac" }));
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const TWO = "Keeping the computer awake: 2 sessions working";
const ONE = "Keeping the computer awake: 1 session working";

const noop = () => {};

beforeEach(() => {
  resetApi();
  installPowerMocks({ held: true, working: 2, note: null });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const mount = (onShowAwake: () => void = noop) =>
  render(<StatusBar needYou={0} onCycleNeedYou={noop} onShowAwake={onShowAwake} />);

test("the_indicator_follows_the_state", async () => {
  mount();
  const button = await screen.findByRole("button", { name: TWO });
  expect(button.tagName).toBe("BUTTON");
  expect(button).toHaveClass("status-awake");
  expect(button).toHaveAttribute("title", TWO);
  await waitFor(() => expect(power.push).not.toBeNull());

  act(() => power.push?.({ held: false, working: 0, note: null }));
  await waitFor(() => expect(screen.queryByRole("button", { name: TWO })).toBeNull());
  expect(document.querySelector(".status-awake")).toBeNull();

  act(() => power.push?.({ held: true, working: 1, note: null }));
  const one = await screen.findByRole("button", { name: ONE });
  expect(one).toHaveAttribute("title", ONE);
  expect(screen.queryByRole("button", { name: TWO })).toBeNull();
});

test("the_indicator_calls_show_awake", async () => {
  const onShowAwake = vi.fn();
  mount(onShowAwake);
  const button = await screen.findByRole("button", { name: TWO });
  act(() => {
    fireEvent.click(button);
  });
  expect(onShowAwake).toHaveBeenCalledTimes(1);
});
