import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia } from "../theme/harness";
import { listeners, live, mocks, resetApi } from "../workspace/helpers";

const notify = vi.hoisted(() => ({ notifyAttention: vi.fn(), setBadge: vi.fn() }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("@tauri-apps/api/core", async (original) => ({
  ...(await original<object>()),
  invoke: vi.fn().mockResolvedValue(undefined),
}));
vi.mock("../../src/notify", async (original) => ({
  ...(await original<object>()),
  ...notify,
}));

await import("../../src/api");

const LAYOUT_KEY = "peroun.workspace.layout";

const push = (sessionKey: string, event: Record<string, unknown>) =>
  act(() => {
    listeners.agentEvent?.({ sessionKey, event: event as { kind: string } });
  });

beforeEach(() => {
  resetApi();
  localStorage.clear();
  notify.notifyAttention.mockReset().mockResolvedValue(undefined);
  notify.setBadge.mockReset().mockResolvedValue(undefined);
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("notify_gets_the_session_key", async () => {
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({ panes: [{ tabs: ["chat:k1", "chat:k2"], active: "chat:k1" }], focus: 0 }),
  );
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "ready"),
    live("k2", "/work/beta", "ready"),
  ]);
  const App = ((await import("../../src/App")) as { default: ComponentType }).default;
  render(<App />);
  await screen.findByRole("tab", { name: /alpha/ });
  await screen.findByRole("tab", { name: /beta/ });

  push("k2", {
    kind: "permissionRequest",
    requestId: "r-fake-1",
    toolName: "Bash",
    input: { command: "ls" },
    canAllowAlways: false,
  });
  await waitFor(() =>
    expect(notify.notifyAttention).toHaveBeenCalledWith(
      expect.stringContaining("beta"),
      "needsYou",
      false,
      "k2",
    ),
  );

  push("k2", { kind: "answered", requestId: "r-fake-1", summary: "Allowed once" });
  push("k2", { kind: "turnEnd", isError: false, durationMs: 5 });
  await waitFor(() =>
    expect(notify.notifyAttention).toHaveBeenCalledWith(
      expect.stringContaining("beta"),
      "finished",
      false,
      "k2",
    ),
  );
  for (const call of notify.notifyAttention.mock.calls) {
    expect(call, "every call carries the session's key").toHaveLength(4);
    expect(call[3]).toBe("k2");
  }
});
