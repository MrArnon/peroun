import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { PermissionCard } from "../../src/chat/PermissionCard";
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
  mocks.knownRepos.mockResolvedValue(["/work/alpha"]);
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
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

const unavailable = {
  kind: "modeUnavailable",
  requested: "auto",
  actual: "default",
  reason: "Auto is not available for this session",
};

const lastStart = () =>
  mocks.agentStart.mock.calls[mocks.agentStart.mock.calls.length - 1][0] as Record<string, unknown>;

const pill = () => screen.getByRole("button", { name: /^Mode: / });

test("fallback_reason_survives_later_turns", async () => {
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
  await renderApp();
  await screen.findByRole("tab", { name: /alpha/ });
  push("k1", ready("default"));
  push("k1", unavailable);
  push("k1", ready("default"));
  push("k1", ready("default"));
  await screen.findByRole("button", { name: /^Mode: Manual/ });
  expect(pill().getAttribute("title")).toContain("Auto is not available for this session");
});

test("restart_keeps_the_mode_the_session_had", async () => {
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
  mocks.agentStart.mockResolvedValue("k2");
  await renderApp();
  await screen.findByRole("tab", { name: /alpha/ });
  push("k1", ready("plan"));
  push("k1", { kind: "closed", reason: "agent process exited" });
  fireEvent.click(await screen.findByRole("button", { name: "Restart session" }));
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(1));
  expect(lastStart().permissionMode).toBe("plan");
  expect(lastStart().resumeId).toBe("agent-1");
});

test("restart_of_a_session_on_my_settings_sends_no_mode", async () => {
  localStorage.setItem("peroun.defaultMode", "settings");
  await renderApp();
  fireEvent.click(await screen.findByRole("button", { name: "New session" }));
  const dialog = await screen.findByRole("dialog", { name: "New session" });
  await within(dialog).findByRole("option", { name: "/work/alpha" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Start" }));
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(1));
  await screen.findByRole("tab", { name: /alpha/ });
  const key = await mocks.agentStart.mock.results[0].value;
  push(key, ready("default"));
  await screen.findByRole("button", { name: "Mode: Manual (from your settings)" });
  push(key, { kind: "closed", reason: "agent process exited" });

  localStorage.setItem("peroun.defaultMode", "plan");
  fireEvent.click(await screen.findByRole("button", { name: "Restart session" }));
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(2));
  expect("permissionMode" in lastStart()).toBe(false);
});

test("restarted_pill_shows_the_carried_mode_at_once", async () => {
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
  mocks.agentStart.mockResolvedValue("k2");
  await renderApp();
  await screen.findByRole("tab", { name: /alpha/ });
  push("k1", ready("acceptEdits"));
  push("k1", { kind: "closed", reason: "agent process exited" });
  fireEvent.click(await screen.findByRole("button", { name: "Restart session" }));
  expect(await screen.findByText("Session restarted")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Mode: Accept edits" })).toBeInTheDocument();

  push("k2", ready("acceptEdits", "agent-2"));
  expect(await screen.findByRole("button", { name: "Mode: Accept edits" })).toBeInTheDocument();
});

test("unchecked_request_offers_no_always_allow", () => {
  const onRespond = vi.fn();
  render(
    <PermissionCard
      event={{
        kind: "permissionRequest",
        requestId: "r1",
        toolName: "Bash",
        input: { command: "ls" },
        canAllowAlways: true,
        autoModeUnchecked: true,
      }}
      status="pending"
      summary={null}
      onRespond={onRespond}
    />,
  );
  expect(screen.getByRole("button", { name: "Allow once" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Deny" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Always allow" })).toBeNull();
  expect(screen.getByText(/covers this call only/)).toBeInTheDocument();
});
