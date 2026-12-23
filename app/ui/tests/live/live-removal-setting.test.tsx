import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, resetEnvironment } from "../theme/harness";
import { listeners, live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

const MINUTE = 60_000;

const start = async () => {
  localStorage.setItem(
    "peroun.workspace.layout",
    JSON.stringify({
      panes: [{ tabs: ["chat:k1", "chat:k2"], active: "chat:k1" }],
      focus: 0,
    }),
  );
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "ready"),
    live("k2", "/work/beta", "ready"),
  ]);
  const mod = (await import("../../src/App")) as { default: ComponentType };
  render(<mod.default />);
  const section = await screen.findByRole("region", { name: "Live sessions" });
  await waitFor(() => expect(within(section).getByLabelText(/alpha/)).toBeInTheDocument());
  return section;
};

const closeAlpha = () =>
  act(() => {
    listeners.agentEvent?.({ sessionKey: "k1", event: { kind: "closed", reason: "done" } });
  });

const advance = (ms: number) =>
  act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  resetEnvironment();
  installMatchMedia(false);
  resetApi();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

test("bad_stored_value_means_one_hour", async () => {
  localStorage.setItem("peroun.liveRemoval", "banana");
  const section = await start();
  await closeAlpha();
  await advance(59 * MINUTE);
  expect(within(section).getByLabelText(/alpha/)).toBeInTheDocument();
  await advance(2 * MINUTE);
  await waitFor(() => expect(within(section).queryByLabelText(/alpha/)).not.toBeInTheDocument());
});

test("never_removes_nothing", async () => {
  localStorage.setItem("peroun.liveRemoval", "never");
  const section = await start();
  await closeAlpha();
  await advance(48 * 60 * MINUTE);
  expect(within(section).getByLabelText(/alpha/)).toBeInTheDocument();
});

test("changing_the_setting_reschedules_removal", async () => {
  const section = await start();
  await closeAlpha();
  await advance(10 * MINUTE);

  fireEvent.click(
    within(screen.getByRole("navigation", { name: "Activity" })).getByRole("button", {
      name: "Settings",
    }),
  );
  const select = within(screen.getByRole("complementary", { name: "Settings" })).getByRole(
    "combobox",
    { name: "Remove closed sessions from Live after" },
  );
  fireEvent.change(select, { target: { value: "15" } });
  await advance(6 * MINUTE);
  await waitFor(() => expect(within(section).queryByLabelText(/alpha/)).not.toBeInTheDocument());
});
