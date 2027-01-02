import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { renderSettings, toggle } from "../p12-settings/helpers";
import { installPowerMocks } from "../p13-awake/power";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import { deferred, has, MISSING, OK, type Status, TOO_OLD } from "./helpers";

vi.mock("../../src/ui/platform", () => ({ osName: () => "mac" }));
vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

beforeEach(() => {
  localStorage.clear();
  resetApi();
  installPowerMocks();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  Object.defineProperty(Element.prototype, "scrollIntoView", {
    configurable: true,
    writable: true,
    value: vi.fn(),
  });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

// The first answer is the page's own read; "Check again" gets the second.
function answers(first: Status) {
  const second = deferred<Status>();
  mocks.nodeStatus = vi.fn((recheck: boolean) =>
    recheck ? second.promise : Promise.resolve(first),
  );
  return second;
}

const smallest = (from: HTMLElement, ok: (el: HTMLElement) => boolean): HTMLElement => {
  let el: HTMLElement | null = from;
  while (el && !ok(el)) el = el.parentElement;
  if (!el) throw new Error("no such ancestor");
  return el;
};

test("check_again_ok_closes_and_moves_focus", async () => {
  const second = answers(MISSING);
  render(<App />);
  const check = await screen.findByRole("button", { name: "Check again" }, { timeout: 3000 });
  const title = screen.getByText(has("Node.js is needed"));
  const panel = smallest(check, (el) => el.contains(title));
  const area = smallest(panel, (el) =>
    within(el)
      .queryAllByRole("button")
      .some((b) => !panel.contains(b)),
  );

  act(() => {
    fireEvent.click(check);
  });
  expect(mocks.nodeStatus).toHaveBeenCalledWith(true);
  await act(async () => {
    second.resolve(OK);
    await second.promise;
  });
  await waitFor(() => expect(screen.queryByText(has("Node.js is needed"))).toBeNull());
  expect(screen.queryByRole("button", { name: "Check again" })).toBeNull();
  const first = within(area).getAllByRole("button")[0];
  await waitFor(() => expect(first).toHaveFocus());
});

test("check_again_ok_closes_and_moves_focus: in Settings", async () => {
  const second = answers(TOO_OLD);
  await renderSettings();
  const check = await screen.findByRole("button", { name: "Check again" }, { timeout: 3000 });
  expect(screen.getByText(has("Node.js 22 or later is needed"))).toBeInTheDocument();

  act(() => {
    fireEvent.click(check);
  });
  await act(async () => {
    second.resolve(OK);
    await second.promise;
  });
  await waitFor(() => expect(screen.queryByText(has("Node.js 22 or later is needed"))).toBeNull());
  await waitFor(() => expect(toggle("Agents")).toHaveFocus());
});
