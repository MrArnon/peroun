import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia } from "../theme/harness";
import { live, mocks, resetApi } from "../workspace/helpers";

const notify = vi.hoisted(() => ({ start: vi.fn(), stop: vi.fn() }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/workspace/terminalNotify", () => ({ start: notify.start }));

await import("../../src/api");

const idle = () =>
  act(async () => {
    await new Promise((r) => setTimeout(r, 80));
  });

beforeEach(() => {
  resetApi();
  localStorage.clear();
  installMatchMedia(false);
  notify.start.mockReset();
  notify.stop.mockReset();
  notify.start.mockReturnValue(notify.stop);
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
});

afterEach(cleanup);

test("the_listener_starts_once_and_stops_on_unmount", async () => {
  const App = (await import("../../src/App")).default;
  const view = render(<App />);
  await screen.findByRole("tab", { name: /alpha/ });
  await idle();
  expect(notify.start).toHaveBeenCalledTimes(1);
  view.unmount();
  await idle();
  expect(notify.stop).toHaveBeenCalledTimes(1);
});

test("a_workspace_gone_before_idle_never_starts_the_listener", async () => {
  const App = (await import("../../src/App")).default;
  const view = render(<App />);
  view.unmount();
  await idle();
  expect(notify.start).not.toHaveBeenCalled();
});
