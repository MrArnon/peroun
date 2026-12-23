import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { listeners, live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

const renderApp = async () => {
  const mod = await import("../../src/App");
  const App = mod.default;
  return render(<App />);
};

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  mocks.agentSetModel = vi.fn().mockResolvedValue(undefined);
  mocks.agentSetEffort = vi.fn().mockResolvedValue(undefined);
  mocks.listSessions.mockResolvedValue([
    {
      id: "past-1",
      parentId: null,
      title: "Past work",
      cwd: "/work/alpha",
      projectCwd: "/work/alpha",
      gitBranch: null,
      updatedMs: 100,
      userMessages: 1,
      childCount: 0,
    },
  ]);
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

let seq = 0;
const push = (sessionKey: string, event: Record<string, unknown>) =>
  act(() => {
    seq += 1;
    listeners.agentEvent?.({ sessionKey, event: event as never, ...{ seq } });
  });

const ready = (permissionMode: string, agentSessionId = "agent-1") => ({
  kind: "ready",
  agentSessionId,
  model: "m",
  permissionMode,
  cwd: "/work/alpha",
  mcpServers: [],
  slashCommands: [],
});

const closed = { kind: "closed", reason: "agent process exited" };

const lastStart = () =>
  mocks.agentStart.mock.calls[mocks.agentStart.mock.calls.length - 1][0] as Record<string, unknown>;

const restart = async (calls: number) => {
  fireEvent.click(await screen.findByRole("button", { name: "Restart session" }));
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(calls));
};

const continuePast = async () => {
  fireEvent.click(await screen.findByRole("option", { name: "Past work" }));
  fireEvent.click(await screen.findByRole("button", { name: "Continue in chat" }));
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(1));
  await screen.findByRole("tab", { name: /alpha/ });
};

test("restart_before_any_ready_keeps_the_started_mode", async () => {
  localStorage.setItem("peroun.defaultMode", "plan");
  mocks.agentStart.mockResolvedValueOnce("k1").mockResolvedValueOnce("k2");
  await renderApp();
  await continuePast();
  expect(lastStart().permissionMode).toBe("plan");
  push("k1", closed);

  localStorage.setItem("peroun.defaultMode", "auto");
  await restart(2);
  expect(lastStart().permissionMode).toBe("plan");
  expect(lastStart().resumeId).toBe("past-1");
});

test("a_second_restart_before_ready_keeps_the_mode", async () => {
  mocks.agentList.mockResolvedValue([
    { ...live("k1", "/work/alpha", "ready"), agentSessionId: "agent-1" },
  ]);
  mocks.agentStart.mockResolvedValueOnce("k2").mockResolvedValueOnce("k3");
  await renderApp();
  await screen.findByRole("tab", { name: /alpha/ });
  push("k1", ready("plan"));
  push("k1", closed);
  await restart(1);
  expect(lastStart().permissionMode).toBe("plan");

  await screen.findByText("Session restarted");
  push("k2", closed);
  await restart(2);
  expect(lastStart().permissionMode).toBe("plan");
});

test("restart_after_a_history_rebuild_keeps_the_mode", async () => {
  mocks.agentList.mockResolvedValue([
    {
      ...live("k1", "/work/alpha", "ready"),
      agentSessionId: "agent-1",
      permissionMode: "plan",
    },
  ]);
  mocks.agentHistory.mockResolvedValue([
    { seq: 1, event: { kind: "notice", text: "from before the reload" } },
  ]);
  mocks.agentStart.mockResolvedValue("k2");
  await renderApp();
  await screen.findByText("from before the reload");
  push("k1", closed);
  await restart(1);
  expect(lastStart().permissionMode).toBe("plan");
});

test("my_settings_after_a_history_rebuild_restarts_with_no_mode", async () => {
  localStorage.setItem("peroun.defaultMode", "plan");
  mocks.agentList.mockResolvedValue([
    {
      ...live("k1", "/work/alpha", "ready"),
      agentSessionId: "agent-1",
      permissionMode: null,
    },
  ]);
  mocks.agentHistory.mockResolvedValue([{ seq: 1, event: ready("default") }]);
  mocks.agentStart.mockResolvedValue("k2");
  await renderApp();
  await screen.findByRole("button", { name: "Mode: Manual (from your settings)" });
  push("k1", closed);
  await restart(1);
  expect("permissionMode" in lastStart()).toBe(false);
});

test("my_settings_restarts_with_no_mode_before_any_ready", async () => {
  localStorage.setItem("peroun.defaultMode", "settings");
  mocks.agentStart.mockResolvedValueOnce("k1").mockResolvedValueOnce("k2");
  await renderApp();
  await continuePast();
  expect("permissionMode" in lastStart()).toBe(false);
  push("k1", closed);

  localStorage.setItem("peroun.defaultMode", "plan");
  await restart(2);
  expect("permissionMode" in lastStart()).toBe(false);
});

test("restart_carries_the_chosen_model_and_effort", async () => {
  mocks.agentList.mockResolvedValue([
    { ...live("k1", "/work/alpha", "ready"), agentSessionId: "agent-1" },
  ]);
  mocks.agentStart.mockResolvedValue("k2");
  await renderApp();
  await screen.findByRole("tab", { name: /alpha/ });
  push("k1", ready("default"));
  push("k1", {
    kind: "models",
    models: [
      { value: "big", displayName: "Big", description: "", effortLevels: ["low", "high"] },
      { value: "small", displayName: "Small", description: "", effortLevels: [] },
    ],
    current: "big",
    effort: "high",
  });
  push("k1", closed);
  await restart(1);
  await waitFor(() => expect(mocks.agentSetEffort).toHaveBeenCalledWith("k2", "high"));
  expect(mocks.agentSetModel).toHaveBeenCalledWith("k2", "big");
  expect(mocks.agentSetModel.mock.invocationCallOrder[0]).toBeLessThan(
    mocks.agentSetEffort.mock.invocationCallOrder[0],
  );
});

test("a_mode_narrowed_after_an_auto_start_wins_over_the_start_mode", async () => {
  localStorage.setItem("peroun.defaultMode", "auto");
  mocks.agentStart.mockResolvedValueOnce("k1").mockResolvedValueOnce("k2");
  await renderApp();
  await continuePast();
  expect(lastStart().permissionMode).toBe("auto");
  push("k1", { kind: "modeChanged", mode: "plan" });
  push("k1", closed);

  await restart(2);
  expect(lastStart().permissionMode).toBe("plan");
});
