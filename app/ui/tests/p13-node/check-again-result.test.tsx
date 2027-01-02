import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { mocks, resetApi } from "../workspace/helpers";
import { deferred, ENDING_SOON, MISSING, nodePanel, renderPanel, type Status } from "./helpers";

vi.mock("../../src/ui/platform", () => ({ osName: () => "mac" }));
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const UNREADABLE: Status = { ...MISSING, state: "unreadable", path: "/fake/bin/node" };

beforeEach(() => {
  resetApi();
  localStorage.clear();
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

async function check(next: Status) {
  const answer = deferred<Status>();
  mocks.nodeStatus = vi.fn(() => answer.promise);
  const button = screen.getByRole("button", { name: "Check again" });
  button.focus();
  act(() => {
    fireEvent.click(button);
  });
  // A browser drops the focus from a button that turns disabled; jsdom keeps it.
  act(() => button.blur());
  await act(async () => {
    answer.resolve(next);
    await answer.promise;
  });
  return button;
}

test("an_unreadable_node_is_still_not_found", async () => {
  await renderPanel("start", UNREADABLE);
  await check(UNREADABLE);
  await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("Still not found"));
  expect(screen.getByRole("status")).not.toHaveTextContent("Still Node.js");
});

test("the_focus_returns_to_check_again", async () => {
  await renderPanel("settings", MISSING);
  const button = await check(MISSING);
  await waitFor(() => expect(button).toBeEnabled());
  await waitFor(() => expect(button).toHaveFocus());
});

test("a_result_that_closes_the_start_panel_moves_the_focus", async () => {
  const NodePanel = await nodePanel();
  render(
    <div>
      <button type="button">Fake start</button>
      <NodePanel where="start" status={MISSING} />
    </div>,
  );
  await check(ENDING_SOON);
  await waitFor(() => expect(screen.queryByRole("button", { name: "Check again" })).toBeNull());
  await waitFor(() => expect(screen.getByRole("button", { name: "Fake start" })).toHaveFocus());
});
