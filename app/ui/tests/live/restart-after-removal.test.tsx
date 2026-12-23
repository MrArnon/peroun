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

const renderApp = async () => {
  const mod = (await import("../../src/App")) as { default: ComponentType };
  const App = mod.default;
  return render(<App />);
};

const seedClosedLater = async () => {
  mocks.agentList.mockResolvedValue([
    {
      ...live("k1", "/work/alpha", "ready"),
      agentSessionId: "agent-1",
      profileId: "p1",
      permissionMode: "plan",
    },
  ]);
  mocks.agentStart.mockResolvedValue("k2");
  await renderApp();
  const section = await screen.findByRole("region", { name: "Live sessions" });
  await screen.findByRole("tab", { name: /alpha/ });
  act(() => {
    listeners.agentEvent?.({
      sessionKey: "k1",
      event: { kind: "closed", reason: "agent process exited" },
    });
  });
  await waitFor(() => expect(within(section).getByLabelText(/alpha — /)).toBeInTheDocument());
  // Seen in its own tab, so the close is not kept as an unseen failure.
  fireEvent.click(screen.getByRole("tab", { name: /alpha/ }));
  return section;
};

const expectRestartWorks = async () => {
  fireEvent.click(await screen.findByRole("button", { name: "Restart session" }));
  await waitFor(() =>
    expect(mocks.agentStart).toHaveBeenCalledWith(
      expect.objectContaining({
        cwd: "/work/alpha",
        resumeId: "agent-1",
        profileId: "p1",
        permissionMode: "plan",
      }),
    ),
  );
  expect(await screen.findByText("Session restarted")).toBeInTheDocument();
};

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

test("timed_removal_keeps_restart_for_an_open_tab", async () => {
  const section = await seedClosedLater();
  await act(async () => {
    await vi.advanceTimersByTimeAsync(61 * MINUTE);
  });
  await waitFor(() => expect(within(section).queryByLabelText(/alpha/)).not.toBeInTheDocument());
  expect(screen.getByRole("tab", { name: /alpha/ })).toBeInTheDocument();
  await expectRestartWorks();
});

test("clear_closed_keeps_restart_for_an_open_tab", async () => {
  const section = await seedClosedLater();
  fireEvent.click(within(section).getByRole("button", { name: "Clear closed" }));
  await waitFor(() => expect(within(section).queryByLabelText(/alpha/)).not.toBeInTheDocument());
  await expectRestartWorks();
});
